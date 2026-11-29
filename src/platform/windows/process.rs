//! Fail closed until Windows process-tree cancellation and trust are implemented.
use anyhow::{bail, Result};
use std::{path::Path, time::Duration};

pub(crate) fn execute(
    _command: &[String],
    _base: &Path,
    _timeout: Duration,
    _cancelled: impl Fn() -> bool,
) -> Result<String> {
    bail!("Windows command execution is not implemented yet")
}
