//! Windows authorization store: one registry value per canonical scene,
//! in the current user's registry hive. Never load authorization from a scene.
use crate::scene::{Scene, TextSource};
use anyhow::{bail, Context, Result};
use std::{collections::BTreeMap, path::Path};
use windows_sys::Win32::{
    Foundation::{ERROR_FILE_NOT_FOUND, ERROR_SUCCESS},
    System::Registry::{HKEY, HKEY_CURRENT_USER, KEY_QUERY_VALUE, KEY_SET_VALUE,
        REG_BINARY, REG_OPTION_NON_VOLATILE, RegOpenKeyExW, RegCreateKeyExW,
        RegQueryValueExW, RegSetValueExW, RegDeleteValueW, RegCloseKey},
};

type Commands = BTreeMap<String, Vec<String>>;
const MAX_STORE: usize = 4 * 1024 * 1024;
const KEY: &str = r"Software\Floatpaper\TrustedScenes";

fn wide(value: &str) -> Vec<u16> {
    value.encode_utf16().chain(std::iter::once(0)).collect()
}

fn declarations(scene: &Scene) -> Commands {
    scene.text_sources.iter().filter_map(|(name, source)| match source {
        TextSource::Command { command, .. } => Some((name.clone(), command.clone())),
        _ => None,
    }).collect()
}

fn value_name(path: &Path) -> Result<Vec<u16>> {
    let path = path.to_str().context("Scene path must be UTF-8")?;
    // Registry value names are case-insensitive. Encode UTF-8 bytes as hex
    // so distinct case-sensitive paths cannot collide.
    let mut name = String::with_capacity(path.len() * 2);
    for byte in path.bytes() {
        use std::fmt::Write;
        write!(&mut name, "{byte:02x}")?;
    }
    if name.len() > 16383 { bail!("Scene path too long for trust store"); }
    Ok(wide(&name))
}

struct Key(HKEY);
impl Drop for Key {
    fn drop(&mut self) { unsafe { RegCloseKey(self.0); } }
}

fn check(code: u32, operation: &str) -> Result<()> {
    if code != ERROR_SUCCESS {
        return Err(std::io::Error::from_raw_os_error(code as i32)).context(operation.to_owned());
    }
    Ok(())
}

fn open(write: bool, create: bool) -> Result<Option<Key>> {
    let path = wide(KEY);
    let mut key = std::ptr::null_mut();
    let access = KEY_QUERY_VALUE | if write { KEY_SET_VALUE } else { 0 };
    let code = unsafe {
        if create {
            RegCreateKeyExW(HKEY_CURRENT_USER, path.as_ptr(), 0, std::ptr::null(),
                REG_OPTION_NON_VOLATILE, access, std::ptr::null(), &mut key, std::ptr::null_mut())
        } else {
            RegOpenKeyExW(HKEY_CURRENT_USER, path.as_ptr(), 0, access, &mut key)
        }
    };
    if !create && code == ERROR_FILE_NOT_FOUND { return Ok(None); }
    check(code, "Open current-user trust registry")?;
    Ok(Some(Key(key)))
}

fn read(path: &Path) -> Result<Option<Commands>> {
    let Some(key) = open(false, false)? else { return Ok(None); };
    let name = value_name(path)?;
    let mut kind = 0;
    let mut size = 0;
    let code = unsafe { RegQueryValueExW(key.0, name.as_ptr(), std::ptr::null(),
        &mut kind, std::ptr::null_mut(), &mut size) };
    if code == ERROR_FILE_NOT_FOUND { return Ok(None); }
    check(code, "Read trust entry size")?;
    if kind != REG_BINARY || size as usize > MAX_STORE { bail!("Invalid trust entry"); }
    let mut data = vec![0u8; size as usize];
    check(unsafe { RegQueryValueExW(key.0, name.as_ptr(), std::ptr::null(),
        &mut kind, data.as_mut_ptr(), &mut size) }, "Read trust entry")?;
    if kind != REG_BINARY || size as usize > data.len() { bail!("Invalid trust entry"); }
    data.truncate(size as usize);
    Ok(Some(serde_json::from_slice(&data).context("Invalid trust declarations")?))
}

pub fn allowed(path: &Path, scene: &Scene) -> bool {
    let wanted = declarations(scene);
    if wanted.is_empty() { return false; }
    let allowed = match read(path) {
        Ok(saved) => saved.as_ref() == Some(&wanted),
        Err(e) => { eprintln!("Cannot verify scene trust: {e:#}"); false }
    };
    if !allowed {
        eprintln!("WARNING: Scene commands are not trusted: {}", path.display());
        eprintln!("Disabled command sources: {}", wanted.keys().cloned().collect::<Vec<_>>().join(", "));
        eprintln!("Command-backed text will display defaults. If you trust the scene and its scripts, run floatpaper trust <scene-path>, then restart or reload.");
    }
    allowed
}

pub fn change(path: &Path, grant: bool) -> Result<()> {
    let path = path.canonicalize().context("Scene path does not exist")?;
    let name = value_name(&path)?;
    if grant {
        let scene = Scene::load(&path)?;
        let commands = declarations(&scene);
        if commands.is_empty() { bail!("Scene has no command declarations"); }
        eprintln!("Authorizing commands for {} (including programs and scripts they invoke):", path.display());
        for (name, argv) in &commands { eprintln!("  {name}: {argv:?}"); }
        let data = serde_json::to_vec(&commands)?;
        if data.len() > MAX_STORE { bail!("Trust entry too large"); }
        let key = open(true, true)?.context("Missing trust registry")?;
        // One atomic registry value update; unrelated scenes cannot lose edits.
        check(unsafe { RegSetValueExW(key.0, name.as_ptr(), 0, REG_BINARY, data.as_ptr(), data.len() as u32) },
            "Save trust declarations")?;
    } else if let Some(key) = open(true, false)? {
        let code = unsafe { RegDeleteValueW(key.0, name.as_ptr()) };
        if code != ERROR_FILE_NOT_FOUND { check(code, "Revoke trust declarations")?; }
    }
    println!("{}: {}", if grant { "Trusted" } else { "Revoked" }, path.display());
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn declarations_ignore_visuals_but_not_arguments() {
        let config = r#"
[text_sources.clock]
kind = "command"
command = ["clock.exe", "one"]
interval = 1.0
timeout = 1.0
default = "--"
"#;
        let scene: Scene = toml::from_str(config).unwrap();
        let visual: Scene = toml::from_str(&format!("fps = 60\n{config}")).unwrap();
        let changed: Scene = toml::from_str(&config.replace("one", "two")).unwrap();
        assert_eq!(declarations(&scene), declarations(&visual));
        assert_ne!(declarations(&scene), declarations(&changed));
    }
    #[test]
    fn registry_value_names_preserve_case() {
        assert_ne!(value_name(Path::new(r"C:\A.toml")).unwrap(), value_name(Path::new(r"C:\a.toml")).unwrap());
    }
}
