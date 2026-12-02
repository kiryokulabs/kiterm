pub mod ai_usage;
pub mod git;
mod menu;
pub mod metrics;
pub mod ssh;
pub use menu::{SettingsMenu, SettingsMenuAction};

use anyhow::{Context, Result};
use std::{
    env,
    path::{Path, PathBuf},
};

/// Set the native application name before winit creates its standard menus.
pub fn set_application_name(name: &str) {
    #[cfg(target_os = "macos")]
    objc2_foundation::NSProcessInfo::processInfo()
        .setProcessName(&objc2_foundation::NSString::from_str(name));
    #[cfg(not(target_os = "macos"))]
    let _ = name;
}
/// Apply the Dock icon for both bundled and Cargo-launched macOS processes.
pub fn set_application_icon(png: &[u8]) -> Result<()> {
    #[cfg(target_os = "macos")]
    {
        use objc2::{AnyThread, MainThreadMarker};
        use objc2_app_kit::{NSApplication, NSImage};
        use objc2_foundation::NSData;
        let mtm = MainThreadMarker::new().context("Application icon requires the main thread")?;
        let data = NSData::with_bytes(png);
        let image =
            NSImage::initWithData(NSImage::alloc(), &data).context("Decode application icon")?;
        // SAFETY: AppKit is called on the main thread with a valid retained image.
        unsafe {
            NSApplication::sharedApplication(mtm).setApplicationIconImage(Some(&image));
        }
    }
    #[cfg(not(target_os = "macos"))]
    let _ = png; // Window icons on other platforms are handled by winit.
    Ok(())
}
pub fn home() -> PathBuf {
    env::var_os("HOME")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("/"))
}
pub fn default_shell() -> String {
    env::var("SHELL")
        .ok()
        .filter(|s| Path::new(s).is_file())
        .unwrap_or_else(|| {
            if cfg!(target_os = "macos") {
                "/bin/zsh".into()
            } else {
                "/bin/sh".into()
            }
        })
}
pub fn config_dir() -> PathBuf {
    if let Some(path) = env::var_os("KITERM_CONFIG_DIR") {
        return path.into();
    }
    env::var_os("XDG_CONFIG_HOME")
        .filter(|path| Path::new(path).is_absolute())
        .map(PathBuf::from)
        .unwrap_or_else(|| home().join(".config"))
        .join("kiterm")
}
/// Previous macOS preferences location; state storage remains unchanged.
pub fn legacy_config_file() -> Option<PathBuf> {
    // Explicit test/profile directories must remain isolated from normal settings.
    if env::var_os("KITERM_CONFIG_DIR").is_some() {
        return None;
    }
    #[cfg(target_os = "macos")]
    {
        Some(home().join("Library/Application Support/Kiterm/config.toml"))
    }
    #[cfg(not(target_os = "macos"))]
    {
        None
    }
}
pub fn data_dir() -> PathBuf {
    if let Some(path) = env::var_os("KITERM_DATA_DIR") {
        return path.into();
    }
    #[cfg(target_os = "macos")]
    {
        home().join("Library/Application Support/Kiterm")
    }
    #[cfg(not(target_os = "macos"))]
    {
        env::var_os("XDG_DATA_HOME")
            .map(PathBuf::from)
            .unwrap_or_else(|| home().join(".local/share"))
            .join("kiterm")
    }
}
pub fn copy(text: String) -> Result<()> {
    arboard::Clipboard::new()?
        .set_text(text)
        .context("Copy failed")
}
pub fn paste() -> Result<String> {
    arboard::Clipboard::new()?
        .get_text()
        .context("Paste failed")
}

/// Enumerate installed families once when opening Settings, not every frame.
pub fn font_families() -> Vec<String> {
    let mut db = fontdb::Database::new();
    db.load_system_fonts();
    let mut names: Vec<String> = db
        .faces()
        .flat_map(|face| face.families.iter().map(|(name, _)| name.clone()))
        .collect();
    names.push("Hack Nerd Font Mono".into());
    names.sort_by_key(|name| name.to_lowercase());
    names.dedup();
    names
}

/// Resolve installed fonts here; core rendering never accesses OS font paths.
pub fn font(family: &str) -> Option<(Vec<u8>, u32)> {
    let mut db = fontdb::Database::new();
    db.load_system_fonts();
    // Ghostty/CoreText and fontdb can expose different family aliases.
    let alias = match family {
        "IosevkaTerm NF" => "IosevkaTerm Nerd Font",
        "Hack NF" => "Hack Nerd Font",
        other => other,
    };
    let families = [fontdb::Family::Name(family), fontdb::Family::Name(alias)];
    let id = db.query(&fontdb::Query {
        families: &families,
        ..Default::default()
    })?;
    db.with_face_data(id, |data, index| (data.to_vec(), index))
}

/// Resolve a real bold UI face; fall back to the platform sans-serif family.
pub fn bold_font(family: &str) -> Option<(Vec<u8>, u32)> {
    let mut db = fontdb::Database::new();
    db.load_system_fonts();
    for family in [fontdb::Family::Name(family), fontdb::Family::SansSerif] {
        let Some(id) = db.query(&fontdb::Query {
            families: &[family],
            weight: fontdb::Weight::BOLD,
            ..Default::default()
        }) else {
            continue;
        };
        if db.face(id).is_some_and(|face| face.weight.0 >= 600) {
            return db.with_face_data(id, |data, index| (data.to_vec(), index));
        }
    }
    None
}

/// Read the shell's live working directory without depending on prompt escape codes.
#[cfg(target_os = "macos")]
pub fn process_directory(pid: u32) -> std::io::Result<PathBuf> {
    use std::{
        ffi::OsString,
        mem::{size_of, MaybeUninit},
        os::unix::ffi::OsStringExt,
    };
    let pid = i32::try_from(pid)
        .map_err(|_| std::io::Error::new(std::io::ErrorKind::InvalidInput, "Invalid process ID"))?;
    let mut info = MaybeUninit::<libc::proc_vnodepathinfo>::zeroed();
    // SAFETY: libc supplies the ABI-correct structure. The writable buffer is
    // exactly its size, and it is read only after a complete successful result.
    let count = unsafe {
        libc::proc_pidinfo(
            pid,
            libc::PROC_PIDVNODEPATHINFO,
            0,
            info.as_mut_ptr().cast(),
            size_of::<libc::proc_vnodepathinfo>() as i32,
        )
    };
    if count != size_of::<libc::proc_vnodepathinfo>() as i32 {
        return Err(std::io::Error::last_os_error());
    }
    let info = unsafe { info.assume_init() };
    let bytes: Vec<u8> = info
        .pvi_cdir
        .vip_path
        .iter()
        .flatten()
        .map(|c| *c as u8)
        .take_while(|c| *c != 0)
        .collect();
    if bytes.is_empty() {
        return Err(std::io::Error::new(
            std::io::ErrorKind::NotFound,
            "Process directory unavailable",
        ));
    }
    Ok(PathBuf::from(OsString::from_vec(bytes)))
}
#[cfg(target_os = "linux")]
pub fn process_directory(pid: u32) -> std::io::Result<PathBuf> {
    std::fs::read_link(format!("/proc/{pid}/cwd"))
}
#[cfg(not(any(target_os = "macos", target_os = "linux")))]
pub fn process_directory(_pid: u32) -> std::io::Result<PathBuf> {
    Err(std::io::Error::new(
        std::io::ErrorKind::Unsupported,
        "Live process directory lookup is not implemented on this platform",
    ))
}
#[cfg(all(test, any(target_os = "macos", target_os = "linux")))]
mod directory_tests {
    #[test]
    fn reads_own_current_directory() {
        assert_eq!(
            super::process_directory(std::process::id()).unwrap(),
            std::env::current_dir().unwrap().canonicalize().unwrap()
        );
    }
}

#[cfg(test)]
mod sidebar_font_tests {
    #[test]
    fn sidebar_font_uses_a_real_bold_face_when_system_fonts_are_available() {
        if let Some((bytes, index)) = super::bold_font("") {
            let mut db = fontdb::Database::new();
            db.load_font_data(bytes);
            let face = db.faces().find(|face| face.index == index).unwrap();
            assert!(face.weight.0 >= 600);
        }
    }
}
