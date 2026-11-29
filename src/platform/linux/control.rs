//! Local runtime commands for one controlled live instance per Wayland display.
use anyhow::{bail, Context, Result};
use crate::control::Command;
use calloop::channel::Sender;
use std::{
    fs::{self, File, OpenOptions},
    io::{BufRead, BufReader, Read, Write},
    os::unix::{
        fs::{FileTypeExt, MetadataExt, OpenOptionsExt, PermissionsExt},
        net::{UnixListener, UnixStream},
    },
    path::PathBuf,
    sync::mpsc,
    thread,
    time::Duration,
};

pub struct Request {
    pub command: Command,
    pub reply: mpsc::Sender<&'static str>,
    pub delivered: mpsc::Receiver<()>,
}

fn socket_path() -> Result<PathBuf> {
    let runtime =
        PathBuf::from(std::env::var_os("XDG_RUNTIME_DIR").context("XDG_RUNTIME_DIR not set")?);
    let meta = fs::metadata(&runtime).context("Inspect XDG_RUNTIME_DIR")?;
    if !runtime.is_absolute()
        || !meta.is_dir()
        || meta.uid() != unsafe { libc::geteuid() }
        || meta.mode() & 0o077 != 0
    {
        bail!("XDG_RUNTIME_DIR must be an absolute private directory owned by the current user");
    }
    let display = std::env::var_os("WAYLAND_DISPLAY").unwrap_or_else(|| "wayland-0".into());
    let display = std::path::Path::new(&display)
        .file_name()
        .context("Invalid WAYLAND_DISPLAY")?;
    let mut name = std::ffi::OsString::from("floatpaper-");
    name.push(display);
    name.push(".sock");
    Ok(runtime.join(name))
}

pub struct Server {
    listener: UnixListener,
    path: PathBuf,
    // Held until after the socket is unlinked in Drop. The lock file itself
    // is intentionally retained so a restart never races a second inode.
    _lock: File,
}

impl Server {
    pub fn bind() -> Result<Self> {
        let path = socket_path()?;
        let lock = OpenOptions::new()
            .read(true)
            .write(true)
            .create(true)
            .truncate(false)
            .mode(0o600)
            .custom_flags(libc::O_NOFOLLOW | libc::O_NONBLOCK)
            .open(path.with_extension("lock"))
            .context("Open Floatpaper control lock")?;
        let meta = lock.metadata()?;
        if !meta.is_file() || meta.uid() != unsafe { libc::geteuid() } || meta.nlink() != 1 {
            bail!("Unsafe Floatpaper control lock");
        }
        lock.set_permissions(fs::Permissions::from_mode(0o600))?;
        lock.try_lock().map_err(|e| anyhow::anyhow!(
            "Cannot acquire Floatpaper control lock (another controlled instance may be running): {e}"))?;
        match fs::symlink_metadata(&path) {
            Ok(meta) if meta.file_type().is_socket() => {
                fs::remove_file(&path).context("Remove stale control socket")?
            }
            Ok(_) => bail!(
                "Control path exists and is not a socket: {}",
                path.display()
            ),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
            Err(e) => return Err(e).context("Inspect control socket"),
        }
        let listener = UnixListener::bind(&path).context("Bind Floatpaper control socket")?;
        if let Err(e) = fs::set_permissions(&path, fs::Permissions::from_mode(0o600)) {
            if let Err(cleanup) = fs::remove_file(&path) {
                eprintln!("Remove failed control socket: {cleanup}");
            }
            return Err(e).context("Restrict control socket permissions");
        }
        Ok(Self {
            listener,
            path,
            _lock: lock,
        })
    }

    pub fn start(&self, tx: Sender<Request>) -> Result<()> {
        let listener = self.listener.try_clone()?;
        thread::Builder::new()
            .name("floatpaper-control".into())
            .spawn(move || {
                // Block in accept while idle: no extra timer or polling loop.
                for incoming in listener.incoming() {
                    let mut stream = match incoming {
                        Ok(stream) => stream,
                        Err(e) if e.kind() == std::io::ErrorKind::Interrupted => continue,
                        Err(e) => {
                            eprintln!("Control accept: {e}");
                            break;
                        }
                    };
                    if let Err(e) = handle(&mut stream, &tx) {
                        eprintln!("Control request: {e:#}");
                        if let Err(e) = stream.write_all(b"error\n") {
                            eprintln!("Control error reply: {e}");
                        }
                    }
                }
            })
            .context("Start control socket worker")?;
        eprintln!("Runtime control: {}", self.path.display());
        Ok(())
    }
}

impl Drop for Server {
    fn drop(&mut self) {
        if let Err(e) = fs::remove_file(&self.path) {
            if e.kind() != std::io::ErrorKind::NotFound {
                eprintln!("Remove control socket: {e}");
            }
        }
    }
}

fn handle(stream: &mut UnixStream, tx: &Sender<Request>) -> Result<()> {
    stream.set_read_timeout(Some(Duration::from_secs(1)))?;
    stream.set_write_timeout(Some(Duration::from_secs(1)))?;
    let mut line = String::new();
    BufReader::new(&mut *stream).take(64).read_line(&mut line)?;
    if !line.ends_with('\n') {
        bail!("Incomplete control command");
    }
    let command = Command::parse(line.trim_end())?;
    let (reply, response) = mpsc::channel();
    let (done, delivered) = mpsc::channel();
    tx.send(Request { command, reply, delivered })
        .map_err(|_| anyhow::anyhow!("Render loop has stopped"))?;
    let status = response
        .recv_timeout(Duration::from_secs(2))
        .context("Render loop did not acknowledge command")?;
    let result = writeln!(stream, "{status}");
    if let Err(e) = done.send(()) { if command == Command::Stop { eprintln!("Stop acknowledgement receiver closed: {e}"); } }
    result?;
    Ok(())
}

pub fn send(command: Command) -> Result<()> {
    let path = socket_path()?;
    let mut stream = UnixStream::connect(&path).with_context(|| {
        format!(
            "Cannot connect to a controlled live Floatpaper instance at {}",
            path.display()
        )
    })?;
    stream.set_read_timeout(Some(Duration::from_secs(4)))?;
    stream.set_write_timeout(Some(Duration::from_secs(1)))?;
    writeln!(stream, "{}", command.wire())?;
    let mut line = String::new();
    BufReader::new(stream).take(64).read_line(&mut line)?;
    match line.as_str() {
        "paused\n" | "running\n" | "stopping\n" => print!("{line}"),
        _ => bail!("Control command failed: {}", line.trim_end()),
    }
    Ok(())
}

