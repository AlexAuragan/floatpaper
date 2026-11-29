//! Windows bring-up: offline scene validation/export work without a desktop backend.
pub(crate) mod capture;
pub(crate) mod control;
pub(crate) mod desktop;
mod wallpaper;
mod visibility;
pub(crate) mod process;

use anyhow::{bail, Result};
use std::path::Path;

pub fn audio_test(target: Option<String>, sensitivity: f32) -> Result<()> {
    crate::audio::diagnose(target, sensitivity)
}
pub fn imp_change_trust(_path: &Path, _grant: bool) -> Result<()> {
    bail!("Windows command authorization is not implemented yet; scene commands remain disabled")
}
pub fn play(_video: &Path, _output: String, _hwdec: String) -> Result<()> {
    bail!("Windows desktop video playback is not implemented yet")
}
