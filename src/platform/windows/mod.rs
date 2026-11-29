//! Windows bring-up: offline scene validation/export work without a desktop backend.
pub(crate) mod capture;
pub(crate) mod control;
pub(crate) mod desktop;
mod wallpaper;
mod visibility;
mod trust;
pub(crate) mod process;

use anyhow::{bail, Result};
use std::path::Path;

pub fn audio_test(target: Option<String>, sensitivity: f32) -> Result<()> {
    crate::audio::diagnose(target, sensitivity)
}
pub fn imp_change_trust(path: &Path, grant: bool) -> Result<()> {
    trust::change(path, grant)
}
pub fn play(_video: &Path, _output: String, _hwdec: String) -> Result<()> {
    bail!("Windows desktop video playback is not implemented yet")
}
