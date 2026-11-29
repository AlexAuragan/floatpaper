use serde::{Deserialize, Serialize};
use std::{fs, io, path::PathBuf};

#[derive(Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    pub family: String,
    pub variant: String,
    pub width: u32,
    pub height: u32,
    pub fps: u32,
    pub output: String,
    pub duration: String,
    pub allow_non_loop: bool,
}

impl Default for Settings {
    fn default() -> Self {
        Self { family: String::new(), variant: String::new(), width: 3840, height: 2160,
            fps: 30, output: String::new(), duration: String::new(), allow_non_loop: false }
    }
}

fn path() -> io::Result<PathBuf> {
    let root = if cfg!(windows) {
        std::env::var_os("LOCALAPPDATA").map(PathBuf::from).map(|p| p.join("Floatpaper"))
    } else {
        std::env::var_os("XDG_CONFIG_HOME").filter(|p| !p.is_empty()).map(PathBuf::from)
            .or_else(|| std::env::var_os("HOME").map(PathBuf::from).map(|p| p.join(".config")))
            .map(|p| p.join("floatpaper"))
    };
    root.map(|p| p.join("gui-settings.json")).ok_or_else(|| io::Error::new(io::ErrorKind::NotFound, "User configuration directory unavailable"))
}

impl Settings {
    pub fn load() -> io::Result<Self> {
        match fs::read(path()?) {
            Ok(bytes) => serde_json::from_slice(&bytes).map_err(io::Error::other),
            Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(Self::default()),
            Err(e) => Err(e),
        }
    }
    pub fn save(&self) -> io::Result<()> {
        let path = path()?;
        let parent = path.parent().ok_or_else(|| io::Error::other("Missing settings directory"))?;
        fs::create_dir_all(parent)?;
        let bytes = serde_json::to_vec_pretty(self).map_err(io::Error::other)?;
        let temp = parent.join(format!("gui-settings-{}.tmp", std::process::id()));
        fs::write(&temp, bytes)?;
        fs::rename(&temp, &path)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn settings_defaults_and_roundtrip() {
        let settings: Settings = serde_json::from_str("{}").unwrap();
        assert_eq!(settings.width, 3840);
        assert_eq!(settings.height, 2160);
        assert!(settings == serde_json::from_slice(&serde_json::to_vec(&settings).unwrap()).unwrap());
    }
}
