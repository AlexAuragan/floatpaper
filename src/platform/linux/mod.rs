pub(crate) mod desktop;
pub(crate) mod trust;
pub(crate) mod visibility;
pub(crate) mod control;
pub(crate) mod capture;
pub(crate) mod process;

use anyhow::{bail, Context, Result};
use std::{path::Path, process::Command};

pub fn audio_test(target: Option<String>, sensitivity: f32) -> Result<()> {
    crate::audio::diagnose(target, sensitivity)
}
pub fn imp_change_trust(path: &Path, grant: bool) -> Result<()> {
    trust::change(path, grant)
}
pub fn play(video: &Path, output: String, hwdec: String) -> Result<()> {
    let video = video.canonicalize().context("Video path does not exist")?;
    // Limit the setting to a single mpv option value (no injected options).
    if hwdec.is_empty()
        || !hwdec
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')
    {
        bail!("Invalid hwdec value");
    }
    let status = Command::new("mpvpaper")
        .arg("-o")
        .arg(format!("no-audio loop-file=inf hwdec={hwdec} panscan=1.0"))
        .arg(output)
        .arg(video)
        .status()
        .context("Cannot launch mpvpaper; install mpvpaper from the AUR")?;
    if !status.success() {
        bail!("mpvpaper exited with {status}");
    }
    Ok(())
}
