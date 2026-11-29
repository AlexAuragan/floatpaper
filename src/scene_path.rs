//! Resolve bundled scene names without depending on the working directory.
use anyhow::{bail, Context, Result};
use std::path::{Path, PathBuf};

pub fn resolve(path: &Path) -> Result<PathBuf> {
    // Explicit paths keep their original meaning, including ./custom.toml.
    if path.components().count() != 1 || path.is_absolute() {
        return Ok(path.to_path_buf());
    }
    let exe = std::env::current_exe().context("Locate Floatpaper executable")?;
    let cwd = std::env::current_dir().context("Locate working directory")?;
    let mut roots: Vec<PathBuf> = exe.ancestors().skip(1).map(Path::to_path_buf).collect();
    #[cfg(target_os = "linux")]
    if let Some(data) = std::env::var_os("XDG_DATA_HOME").filter(|p| !p.is_empty()).map(PathBuf::from)
        .or_else(|| std::env::var_os("HOME").map(|p| PathBuf::from(p).join(".local/share"))) {
        roots.push(data.join("floatpaper"));
    }
    #[cfg(target_os = "windows")]
    if let Some(data) = std::env::var_os("LOCALAPPDATA") {
        roots.push(PathBuf::from(data).join("Floatpaper"));
    }
    roots.extend(cwd.ancestors().map(Path::to_path_buf));
    resolve_in(path, &roots)
}

fn resolve_in(path: &Path, roots: &[PathBuf]) -> Result<PathBuf> {
    for root in roots {
        let scenes = root.join("scenes");
        if !scenes.is_dir() { continue; }
        let mut matches = Vec::new();
        for entry in std::fs::read_dir(&scenes).with_context(|| format!("Read {}", scenes.display()))? {
            let entry = entry?;
            if entry.file_type()?.is_dir() {
                let candidate = entry.path().join(path);
                if candidate.is_file() { matches.push(candidate); }
            }
        }
        match matches.len() {
            0 => {},
            1 => return Ok(matches.remove(0)),
            _ => bail!("Ambiguous scene name {}; use an explicit path", path.display()),
        }
    }
    if path.is_file() { return Ok(path.to_path_buf()); }
    bail!("Scene {} not found; use an installed scene name or an explicit TOML path", path.display())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn bundled_names_resolve() {
        let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
        let path = resolve_in(Path::new("spaceship.toml"), &[root.clone()]).unwrap();
        assert_eq!(path, root.join("scenes/spaceship/spaceship.toml"));
        assert!(resolve_in(Path::new("nonexistent-floatpaper-test.toml"), &[root]).is_err());
    }
}
