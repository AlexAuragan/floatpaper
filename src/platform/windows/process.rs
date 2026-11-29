//! Execute explicitly authorized native programs in a kill-on-close Job Object.
//! Create suspended and assign to the job before any user code can run.
use anyhow::{bail, Context, Result};
use std::{os::windows::ffi::OsStrExt, path::Path, ptr::{null, null_mut}, thread, time::{Duration, Instant}};
use windows_sys::Win32::{
    Foundation::{CloseHandle, HANDLE, INVALID_HANDLE_VALUE, HANDLE_FLAG_INHERIT, SetHandleInformation,
        ERROR_BROKEN_PIPE, ERROR_NO_DATA, WAIT_OBJECT_0, WAIT_TIMEOUT},
    Security::SECURITY_ATTRIBUTES,
    Storage::FileSystem::{CreateFileW, ReadFile, OPEN_EXISTING, FILE_SHARE_READ, FILE_SHARE_WRITE},
    System::{
        JobObjects::{CreateJobObjectW, SetInformationJobObject, AssignProcessToJobObject,
            JobObjectExtendedLimitInformation, JOBOBJECT_EXTENDED_LIMIT_INFORMATION, JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE},
        Pipes::{CreatePipe, PeekNamedPipe},
        Threading::{CreateProcessW, ResumeThread, TerminateProcess, GetExitCodeProcess, WaitForSingleObject,
            STARTUPINFOW, PROCESS_INFORMATION, STARTF_USESTDHANDLES, CREATE_SUSPENDED, CREATE_NO_WINDOW,
            EXTENDED_STARTUPINFO_PRESENT, STARTUPINFOEXW, InitializeProcThreadAttributeList,
            UpdateProcThreadAttribute, DeleteProcThreadAttributeList, PROC_THREAD_ATTRIBUTE_HANDLE_LIST},
    },
};

const MAX_OUTPUT: usize = 16384;
const POLL: Duration = Duration::from_millis(25);

struct Handle(HANDLE);
impl Drop for Handle {
    fn drop(&mut self) {
        if !self.0.is_null() && self.0 != INVALID_HANDLE_VALUE {
            unsafe { CloseHandle(self.0); }
        }
    }
}

fn wide(s: &str) -> Vec<u16> { s.encode_utf16().chain(std::iter::once(0)).collect() }

// Standard Windows CRT quoting: double backslashes before quotes and the
// closing quote. Do not use cmd.exe or a shell implicitly.
fn quote(arg: &str) -> String {
    let mut out = String::from("\"");
    let mut slash = 0;
    for c in arg.chars() {
        if c == '\\' { slash += 1; continue; }
        if c == '"' {
            out.extend(std::iter::repeat('\\').take(slash * 2 + 1));
        } else {
            out.extend(std::iter::repeat('\\').take(slash));
        }
        slash = 0;
        out.push(c);
    }
    out.extend(std::iter::repeat('\\').take(slash * 2));
    out.push('"');
    out
}

struct Attributes {
    storage: Vec<usize>,
}
impl Attributes {
    fn new(handles: &mut [HANDLE]) -> Result<Self> {
        unsafe {
            let mut size = 0usize;
            InitializeProcThreadAttributeList(null_mut(), 1, 0, &mut size);
            if size == 0 { return Err(std::io::Error::last_os_error()).context("Size process attributes"); }
            let mut storage = vec![0usize; (size + std::mem::size_of::<usize>() - 1) / std::mem::size_of::<usize>()];
            if InitializeProcThreadAttributeList(storage.as_mut_ptr().cast(), 1, 0, &mut size) == 0 {
                return Err(std::io::Error::last_os_error()).context("Initialize process attributes");
            }
            let mut result = Self { storage };
            if UpdateProcThreadAttribute(result.ptr(), 0, PROC_THREAD_ATTRIBUTE_HANDLE_LIST as usize,
                handles.as_mut_ptr().cast(), std::mem::size_of_val(handles), null_mut(), null_mut()) == 0 {
                return Err(std::io::Error::last_os_error()).context("Restrict inherited process handles");
            }
            Ok(result)
        }
    }
    fn ptr(&mut self) -> *mut std::ffi::c_void { self.storage.as_mut_ptr().cast() }
}
impl Drop for Attributes {
    fn drop(&mut self) { unsafe { DeleteProcThreadAttributeList(self.ptr()); } }
}

pub(crate) fn execute(command: &[String], base: &Path, timeout: Duration, cancelled: impl Fn() -> bool) -> Result<String> {
    if cancelled() { bail!("cancelled"); }
    if command.is_empty() || command.iter().any(|arg| arg.contains('\0')) { bail!("Invalid command arguments"); }
    let start = Instant::now();
    // Resolve an explicit relative executable against the scene directory.
    // A bare executable name is resolved by Windows' native search rules.
    // Batch files are not automatically interpreted.
    let program = Path::new(&command[0]);
    if program.extension().is_some_and(|ext| ext.eq_ignore_ascii_case("bat") || ext.eq_ignore_ascii_case("cmd")) {
        bail!("Batch scripts require an explicitly trusted interpreter");
    }
    let executable = if program.is_absolute() || program.components().count() > 1 {
        let path = if program.is_absolute() { program.to_path_buf() } else { base.join(program) };
        path.canonicalize().context("Resolve command executable")?
    } else { program.to_path_buf() };
    let executable = executable.to_str().context("Command executable must be UTF-8")?;
    let mut line = wide(&std::iter::once(quote(executable)).chain(command[1..].iter().map(|s| quote(s))).collect::<Vec<_>>().join(" "));
    let base: Vec<u16> = base.as_os_str().encode_wide().chain(std::iter::once(0)).collect();

    let job = Handle(unsafe { CreateJobObjectW(null(), null()) });
    if job.0.is_null() { return Err(std::io::Error::last_os_error()).context("Create command job"); }
    let mut limits: JOBOBJECT_EXTENDED_LIMIT_INFORMATION = unsafe { std::mem::zeroed() };
    limits.BasicLimitInformation.LimitFlags = JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE;
    if unsafe { SetInformationJobObject(job.0, JobObjectExtendedLimitInformation,
        (&limits as *const JOBOBJECT_EXTENDED_LIMIT_INFORMATION).cast(),
        std::mem::size_of_val(&limits) as u32) } == 0 {
        return Err(std::io::Error::last_os_error()).context("Configure command job");
    }

    let sa = SECURITY_ATTRIBUTES { nLength: std::mem::size_of::<SECURITY_ATTRIBUTES>() as u32,
        lpSecurityDescriptor: null_mut(), bInheritHandle: 1 };
    let (mut read, mut write) = (null_mut(), null_mut());
    if unsafe { CreatePipe(&mut read, &mut write, &sa, 0) } == 0 {
        return Err(std::io::Error::last_os_error()).context("Create command stdout pipe");
    }
    let read = Handle(read);
    let write = Handle(write);
    if unsafe { SetHandleInformation(read.0, HANDLE_FLAG_INHERIT, 0) } == 0 {
        return Err(std::io::Error::last_os_error()).context("Make stdout reader private");
    }
    let nul_name = wide("NUL");
    let nul = Handle(unsafe { CreateFileW(nul_name.as_ptr(), 0x80000000 | 0x40000000,
        FILE_SHARE_READ | FILE_SHARE_WRITE, &sa, OPEN_EXISTING, 0, null_mut()) });
    if nul.0 == INVALID_HANDLE_VALUE { return Err(std::io::Error::last_os_error()).context("Open NUL for command"); }
    let mut inherited = [write.0, nul.0];
    let mut attributes = Attributes::new(&mut inherited)?;
    let mut startup: STARTUPINFOEXW = unsafe { std::mem::zeroed() };
    startup.StartupInfo.cb = std::mem::size_of::<STARTUPINFOEXW>() as u32;
    startup.StartupInfo.dwFlags = STARTF_USESTDHANDLES;
    startup.StartupInfo.hStdInput = nul.0;
    startup.StartupInfo.hStdOutput = write.0;
    startup.StartupInfo.hStdError = nul.0;
    startup.lpAttributeList = attributes.ptr();
    let mut info: PROCESS_INFORMATION = unsafe { std::mem::zeroed() };
    if unsafe { CreateProcessW(null(), line.as_mut_ptr(), null(), null(), 1,
        CREATE_SUSPENDED | CREATE_NO_WINDOW | EXTENDED_STARTUPINFO_PRESENT,
        null(), base.as_ptr(), &startup.StartupInfo as *const STARTUPINFOW, &mut info) } == 0 {
        return Err(std::io::Error::last_os_error()).context("Create suspended command");
    }
    let process = Handle(info.hProcess);
    let primary_thread = Handle(info.hThread);
    if unsafe { AssignProcessToJobObject(job.0, process.0) } == 0 {
        let error = std::io::Error::last_os_error();
        // The suspended process has never executed and is not yet in our job.
        if unsafe { TerminateProcess(process.0, 1) } == 0 {
            eprintln!("Terminate unassigned suspended command: {}", std::io::Error::last_os_error());
        }
        return Err(error).context("Assign suspended command to job");
    }
    if cancelled() { bail!("cancelled"); }
    if unsafe { ResumeThread(primary_thread.0) } == u32::MAX {
        return Err(std::io::Error::last_os_error()).context("Resume command");
    }
    drop(write);
    drop(nul);
    let mut output = Vec::new();
    let mut buffer = [0u8; 4096];
    let mut eof = false;
    loop {
        if cancelled() { bail!("cancelled"); }
        if start.elapsed() >= timeout { bail!("timed out after {:.2}s", timeout.as_secs_f64()); }
        let mut available = 0;
        if !eof && unsafe { PeekNamedPipe(read.0, null_mut(), 0, null_mut(), &mut available, null_mut()) } == 0 {
            let e = std::io::Error::last_os_error();
            if matches!(e.raw_os_error(), Some(code) if code == ERROR_BROKEN_PIPE as i32 || code == ERROR_NO_DATA as i32) {
                eof = true;
            } else { return Err(e).context("Inspect command stdout"); }
        }
        if available > 0 && !eof {
            let mut count = 0;
            let requested = available.min(buffer.len() as u32);
            if unsafe { ReadFile(read.0, buffer.as_mut_ptr(), requested, &mut count, null_mut()) } == 0 {
                return Err(std::io::Error::last_os_error()).context("Read command stdout");
            }
            if output.len() + count as usize > MAX_OUTPUT { bail!("stdout exceeds {MAX_OUTPUT} bytes"); }
            output.extend_from_slice(&buffer[..count as usize]);
            continue;
        }
        match unsafe { WaitForSingleObject(process.0, 0) } {
            WAIT_OBJECT_0 if eof => {
                let mut code = 0;
                if unsafe { GetExitCodeProcess(process.0, &mut code) } == 0 {
                    return Err(std::io::Error::last_os_error()).context("Get command exit status");
                }
                if code != 0 { bail!("command exited unsuccessfully ({code})"); }
                break;
            }
            WAIT_OBJECT_0 | WAIT_TIMEOUT => thread::sleep(POLL),
            _ => return Err(std::io::Error::last_os_error()).context("Wait for command"),
        }
    }
    // Job handle closes on every exit, terminating descendants that remain.
    let text = String::from_utf8(output).context("Command output is not UTF-8")?;
    Ok(text.trim_end_matches(['\r', '\n']).to_owned())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn quotes_arguments_without_shell_interpretation() {
        assert_eq!(quote("a b"), "\"a b\"");
        assert_eq!(quote("a\"b"), "\"a\\\"b\"");
        assert_eq!(quote("C:\\dir\\"), "\"C:\\dir\\\\\"");
    }
}
