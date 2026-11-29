//! Windows desktop entry point. No fake successful preview or wallpaper.
pub use crate::platform::Mode;
use anyhow::{bail, Result};
use std::path::Path;

pub fn run(_path: &Path, mode: Mode) -> Result<()> {
    match mode {
        Mode::Preview { width, height } => {
            if width == 0 || height == 0 {
                bail!("Preview dimensions must be positive");
            }
            bail!("Windows preview backend is not implemented yet")
        }
        Mode::Live { output } => {
            let _ = output;
            bail!("Windows live desktop backend is not implemented yet")
        }
    }
}
