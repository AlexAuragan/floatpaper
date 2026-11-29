//! Windows bring-up: offline scene validation/export work without a desktop backend.
pub(crate) mod desktop;
pub(crate) mod process;

use anyhow::{bail, Result};
use std::path::Path;

pub fn audio_test(_target: Option<String>, _sensitivity: f32) -> Result<()> {
    bail!("Windows playback capture is not implemented yet (WASAPI loopback is planned)")
}
pub fn imp_change_trust(_path: &Path, _grant: bool) -> Result<()> {
    bail!("Windows command authorization is not implemented yet; scene commands remain disabled")
}
pub fn play(_video: &Path, _output: String, _hwdec: String) -> Result<()> {
    bail!("Windows desktop video playback is not implemented yet")
}
