//! Cancellable command execution using POSIX process groups and nonblocking pipes.
use anyhow::{bail, Context, Result};
use std::{
    io::{ErrorKind, Read},
    os::fd::AsRawFd,
    os::unix::process::CommandExt,
    path::Path,
    process::{Child, Command, Stdio},
    thread,
    time::{Duration, Instant},
};
const MAX_OUTPUT: usize = 16384;
const POLL: Duration = Duration::from_millis(25);

// Own the process group so scripts' ordinary subprocesses are cancelled too.
struct Running(Child);
impl Drop for Running {
    fn drop(&mut self) {
        // The leader is kept unreaped until group termination, preventing PID reuse.
        unsafe {
            libc::kill(-(self.0.id() as i32), libc::SIGKILL);
        }
        if let Err(e) = self.0.wait() {
            eprintln!("Reap text command: {e}");
        }
    }
}
pub(crate) fn execute(
    command: &[String],
    base: &Path,
    timeout: Duration,
    cancelled: impl Fn() -> bool,
) -> Result<String> {
    if cancelled() {
        bail!("cancelled");
    }
    let start = Instant::now();
    let mut child = Running(
        Command::new(&command[0])
            .args(&command[1..])
            .current_dir(base)
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .process_group(0)
            .spawn()
            .context("Spawn command")?,
    );
    let mut stdout = child.0.stdout.take().context("Missing command stdout")?;
    let fd = stdout.as_raw_fd();
    // Nonblocking read: a child cannot hang the worker by keeping its pipe open.
    let flags = unsafe { libc::fcntl(fd, libc::F_GETFL) };
    if flags < 0 || unsafe { libc::fcntl(fd, libc::F_SETFL, flags | libc::O_NONBLOCK) } < 0 {
        return Err(std::io::Error::last_os_error()).context("Set nonblocking command stdout");
    }
    let mut output = Vec::new();
    let mut buffer = [0u8; 4096];
    loop {
        if cancelled() {
            bail!("cancelled");
        }
        if start.elapsed() >= timeout {
            bail!("timed out after {:.2}s", timeout.as_secs_f64());
        }
        match stdout.read(&mut buffer) {
            Ok(0) => {
                // Inspect exit status without reaping, so Drop can safely clean up
                // any remaining members of the original process group.
                let mut info: libc::siginfo_t = unsafe { std::mem::zeroed() };
                let status = unsafe {
                    libc::waitid(
                        libc::P_PID,
                        child.0.id() as libc::id_t,
                        &mut info,
                        libc::WEXITED | libc::WNOHANG | libc::WNOWAIT,
                    )
                };
                if status < 0 {
                    return Err(std::io::Error::last_os_error())
                        .context("Inspect command exit status");
                }
                if unsafe { info.si_pid() } != 0 {
                    if info.si_code != libc::CLD_EXITED || unsafe { info.si_status() } != 0 {
                        bail!("command exited unsuccessfully");
                    }
                    break;
                }
                thread::sleep(POLL);
            }
            Ok(n) => {
                if output.len() + n > MAX_OUTPUT {
                    bail!("stdout exceeds {MAX_OUTPUT} bytes");
                }
                output.extend_from_slice(&buffer[..n]);
            }
            Err(e) if e.kind() == ErrorKind::WouldBlock || e.kind() == ErrorKind::Interrupted => {
                thread::sleep(POLL)
            }
            Err(e) => return Err(e).context("Read command stdout"),
        }
    }
    let text = String::from_utf8(output).context("Command output is not UTF-8")?;
    // Strip only final line endings, retaining indentation and trailing spaces.
    Ok(text.trim_end_matches(['\r', '\n']).to_owned())
}


#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn command_success_failure_and_timeout() {
        let base = Path::new(".");
        let run = |args: &[&str], timeout| {
            execute(
                &args.iter().map(|s| s.to_string()).collect::<Vec<_>>(),
                base,
                timeout,
                || false,
            )
        };
        assert_eq!(
            run(&["printf", " 42 \\n"], Duration::from_secs(2)).unwrap(),
            " 42 "
        );
        assert!(run(&["false"], Duration::from_secs(2)).is_err());
        assert!(run(&["sleep", "5"], Duration::from_millis(100)).is_err());
    }
}
