//! Native platform entry points. The scene and GPU renderer are platform independent.
use anyhow::Result;
use std::path::Path;

#[cfg(not(any(target_os = "linux", target_os = "windows")))]
compile_error!("Floatpaper currently targets Linux and Windows");

#[cfg(target_os = "linux")]
mod linux;
#[cfg(target_os = "windows")]
mod windows;

#[cfg(target_os = "linux")]
pub(crate) use linux::{audio_test, capture, control, desktop, imp_change_trust, play, process};
#[cfg(target_os = "windows")]
pub(crate) use windows::{audio_test, capture, control, desktop, imp_change_trust, play, process};

pub enum Mode {
    Preview { width: u32, height: u32 },
    Live { output: Option<String> },
}

// Keep platform entry points behind this boundary.
pub fn change_trust(path: &Path, grant: bool) -> Result<()> {
    imp_change_trust(path, grant)
}
