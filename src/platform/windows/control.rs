//! Current-user, current-session local control channel. One live server per session.
//! Nonblocking message-mode pipe: no IPC worker, no indefinite client read on the render thread.
use crate::control::Command;
use anyhow::{bail, Context, Result};
use std::{ptr::{null, null_mut}, time::{Duration, Instant}, thread};
use windows_sys::Win32::{
    Foundation::{CloseHandle, GetLastError, LocalFree, HANDLE, INVALID_HANDLE_VALUE,
        ERROR_PIPE_CONNECTED, ERROR_PIPE_LISTENING, ERROR_NO_DATA, ERROR_BROKEN_PIPE,
        ERROR_MORE_DATA, ERROR_PIPE_BUSY, ERROR_FILE_NOT_FOUND},
    Security::{GetTokenInformation, TokenUser, TOKEN_USER, TOKEN_QUERY, SECURITY_ATTRIBUTES,
        Authorization::{ConvertSidToStringSidW, ConvertStringSecurityDescriptorToSecurityDescriptorW}},
    Storage::FileSystem::{CreateFileW, ReadFile, WriteFile, OPEN_EXISTING,
        FILE_FLAG_FIRST_PIPE_INSTANCE, PIPE_ACCESS_DUPLEX, SECURITY_SQOS_PRESENT,
        SECURITY_IDENTIFICATION},
    System::{
        Pipes::{CreateNamedPipeW, ConnectNamedPipe, DisconnectNamedPipe, SetNamedPipeHandleState,
            PIPE_TYPE_MESSAGE, PIPE_READMODE_MESSAGE, PIPE_NOWAIT, PIPE_REJECT_REMOTE_CLIENTS},
        Threading::{GetCurrentProcess, GetCurrentProcessId, OpenProcessToken},
        RemoteDesktop::ProcessIdToSessionId,
    },
};

fn wide(s: &str) -> Vec<u16> { s.encode_utf16().chain(std::iter::once(0)).collect() }

struct Handle(HANDLE);
impl Drop for Handle {
    fn drop(&mut self) { unsafe { CloseHandle(self.0); } }
}

struct Local(*mut std::ffi::c_void);
impl Drop for Local {
    fn drop(&mut self) { unsafe { LocalFree(self.0); } }
}

fn identity() -> Result<(String, Vec<u16>)> {
    unsafe {
        let mut token = null_mut();
        if OpenProcessToken(GetCurrentProcess(), TOKEN_QUERY, &mut token) == 0 {
            return Err(std::io::Error::last_os_error()).context("Open current user token");
        }
        let token = Handle(token);
        let mut size = 0;
        GetTokenInformation(token.0, TokenUser, null_mut(), 0, &mut size);
        if size == 0 { bail!("Cannot determine current user token size"); }
        // usize storage guarantees alignment for TOKEN_USER and its SID pointer.
        let mut storage = vec![0usize; (size as usize + std::mem::size_of::<usize>() - 1) / std::mem::size_of::<usize>()];
        if GetTokenInformation(token.0, TokenUser, storage.as_mut_ptr().cast(), size, &mut size) == 0 {
            return Err(std::io::Error::last_os_error()).context("Read current user SID");
        }
        let user = &*(storage.as_ptr().cast::<TOKEN_USER>());
        let mut sid = null_mut();
        if ConvertSidToStringSidW(user.User.Sid, &mut sid) == 0 {
            return Err(std::io::Error::last_os_error()).context("Convert current user SID");
        }
        let _sid_guard = Local(sid.cast());
        let mut len = 0;
        while *sid.add(len) != 0 { len += 1; }
        let sid = String::from_utf16(std::slice::from_raw_parts(sid, len))?;
        let mut session = 0;
        if ProcessIdToSessionId(GetCurrentProcessId(), &mut session) == 0 {
            return Err(std::io::Error::last_os_error()).context("Read Windows session ID");
        }
        let name = wide(&format!(r"\\.\pipe\floatpaper-{sid}-{session}"));
        Ok((sid, name))
    }
}

pub struct Server {
    pipe: Handle,
    connected: Option<Instant>,
    replied: bool,
    stopping: bool,
}

impl Server {
    pub fn bind() -> Result<Self> {
        let (sid, name) = identity()?;
        // Explicit protected DACL: grant only the current user access.
        let sddl = wide(&format!("D:P(A;;GA;;;{sid})"));
        let mut descriptor = null_mut();
        unsafe {
            if ConvertStringSecurityDescriptorToSecurityDescriptorW(sddl.as_ptr(), 1, &mut descriptor, null_mut()) == 0 {
                return Err(std::io::Error::last_os_error()).context("Create private control pipe ACL");
            }
        }
        let _descriptor = Local(descriptor);
        let attributes = SECURITY_ATTRIBUTES {
            nLength: std::mem::size_of::<SECURITY_ATTRIBUTES>() as u32,
            lpSecurityDescriptor: descriptor,
            bInheritHandle: 0,
        };
        let pipe = unsafe {
            CreateNamedPipeW(name.as_ptr(), PIPE_ACCESS_DUPLEX | FILE_FLAG_FIRST_PIPE_INSTANCE,
                PIPE_TYPE_MESSAGE | PIPE_READMODE_MESSAGE | PIPE_NOWAIT | PIPE_REJECT_REMOTE_CLIENTS,
                1, 64, 64, 1000, &attributes)
        };
        if pipe == INVALID_HANDLE_VALUE {
            return Err(std::io::Error::last_os_error()).context("Bind private control pipe (another live instance may be running)");
        }
        eprintln!("Runtime control: {}", String::from_utf16_lossy(&name[..name.len()-1]));
        Ok(Self { pipe: Handle(pipe), connected: None, replied: false, stopping: false })
    }

    fn disconnect(&mut self) -> Result<()> {
        if unsafe { DisconnectNamedPipe(self.pipe.0) } == 0 {
            let error = unsafe { GetLastError() };
            if error != ERROR_NO_DATA && error != ERROR_BROKEN_PIPE && error != 233 {
                return Err(std::io::Error::from_raw_os_error(error as i32)).context("Disconnect control client");
            }
        }
        self.connected = None;
        self.replied = false;
        Ok(())
    }

    pub fn stopped(&self) -> bool { self.stopping && self.connected.is_none() }

    pub fn poll(&mut self, apply: impl FnOnce(Command) -> &'static str) -> Result<()> {
        if self.connected.is_none() {
            if unsafe { ConnectNamedPipe(self.pipe.0, null_mut()) } == 0 {
                match unsafe { GetLastError() } {
                    ERROR_PIPE_LISTENING => return Ok(()),
                    ERROR_PIPE_CONNECTED => {},
                    ERROR_NO_DATA => { self.disconnect()?; return Ok(()); }
                    error => return Err(std::io::Error::from_raw_os_error(error as i32)).context("Accept control client"),
                }
            }
            self.connected = Some(Instant::now());
        }
        let elapsed = self.connected.expect("connected pipe").elapsed();
        if elapsed > Duration::from_secs(2) {
            if !self.replied { eprintln!("Control client timed out"); }
            self.disconnect()?;
            return Ok(());
        }
        let mut bytes = [0u8; 64];
        let mut read = 0;
        let ok = unsafe { ReadFile(self.pipe.0, bytes.as_mut_ptr(), bytes.len() as u32, &mut read, null_mut()) };
        if ok == 0 {
            match unsafe { GetLastError() } {
                ERROR_NO_DATA => return Ok(()),
                ERROR_BROKEN_PIPE | 233 => { self.disconnect()?; return Ok(()); }
                ERROR_MORE_DATA => { eprintln!("Oversized control message"); self.disconnect()?; return Ok(()); }
                error => return Err(std::io::Error::from_raw_os_error(error as i32)).context("Read control pipe"),
            }
        }
        if read == 0 || self.replied { self.disconnect()?; return Ok(()); }
        let status = match std::str::from_utf8(&bytes[..read as usize]) {
            Ok(line) if line.ends_with('\n') => match Command::parse(line.trim_end()) {
                Ok(command) => {
                    let reply = apply(command);
                    if command == Command::Stop { self.stopping = true; }
                    reply
                },
                Err(e) => { eprintln!("Control command: {e:#}"); "error" }
            },
            _ => { eprintln!("Invalid control message"); "error" }
        };
        let reply = format!("{status}\n");
        let mut written = 0;
        if unsafe { WriteFile(self.pipe.0, reply.as_ptr(), reply.len() as u32, &mut written, null_mut()) } == 0 || written != reply.len() as u32 {
            eprintln!("Control reply failed: {}", std::io::Error::last_os_error());
            self.disconnect()?;
        } else {
            // Keep the pipe connected until the client reads and closes.
            self.replied = true;
        }
        Ok(())
    }
}

pub fn send(command: Command) -> Result<()> {
    let (_, name) = identity()?;
    let deadline = Instant::now() + Duration::from_secs(4);
    let pipe = loop {
        let pipe = unsafe {
            CreateFileW(name.as_ptr(), 0x80000000 | 0x40000000, 0, null(),
                OPEN_EXISTING, SECURITY_SQOS_PRESENT | SECURITY_IDENTIFICATION, null_mut())
        };
        if pipe != INVALID_HANDLE_VALUE { break Handle(pipe); }
        let error = unsafe { GetLastError() };
        if error == ERROR_FILE_NOT_FOUND { bail!("No controlled live Floatpaper instance in this Windows session"); }
        if error != ERROR_PIPE_BUSY || Instant::now() >= deadline {
            return Err(std::io::Error::from_raw_os_error(error as i32)).context("Connect to Floatpaper control pipe");
        }
        thread::sleep(Duration::from_millis(20));
    };
    let mode = PIPE_READMODE_MESSAGE | PIPE_NOWAIT;
    if unsafe { SetNamedPipeHandleState(pipe.0, &mode, null(), null()) } == 0 {
        return Err(std::io::Error::last_os_error()).context("Configure nonblocking control client");
    }
    let message = format!("{}\n", command.wire());
    let mut written = 0;
    if unsafe { WriteFile(pipe.0, message.as_ptr(), message.len() as u32, &mut written, null_mut()) } == 0 {
        return Err(std::io::Error::last_os_error()).context("Send control command");
    }
    if written != message.len() as u32 { bail!("Incomplete control command write"); }
    let mut bytes = [0u8; 64];
    loop {
        let mut read = 0;
        if unsafe { ReadFile(pipe.0, bytes.as_mut_ptr(), bytes.len() as u32, &mut read, null_mut()) } != 0 {
            let line = std::str::from_utf8(&bytes[..read as usize])?;
            match line {
                "paused\n" | "running\n" | "stopping\n" => { print!("{line}"); return Ok(()); }
                _ => bail!("Control command failed: {}", line.trim_end()),
            }
        }
        let error = unsafe { GetLastError() };
        if error != ERROR_NO_DATA {
            return Err(std::io::Error::from_raw_os_error(error as i32)).context("Read control reply");
        }
        if Instant::now() >= deadline { bail!("Render loop did not acknowledge command"); }
        thread::sleep(Duration::from_millis(10));
    }
}
