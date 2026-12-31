//! The folders and settings that differ between macOS, Windows and Linux.
use std::path::{Path, PathBuf};
use std::process::Command;

pub fn home() -> PathBuf {
    std::env::var_os(if cfg!(windows) { "USERPROFILE" } else { "HOME" }).map(PathBuf::from).unwrap_or_default()
}

/// Where programs keep their settings. Browsers keep theirs here too.
pub fn config() -> PathBuf {
    let set = |key: &str| std::env::var_os(key).map(PathBuf::from).filter(|p| p.is_absolute());
    if cfg!(target_os = "macos") {
        home().join("Library/Application Support")
    } else if cfg!(windows) {
        set("LOCALAPPDATA").unwrap_or_else(|| home().join("AppData").join("Local"))
    } else {
        set("XDG_CONFIG_HOME").unwrap_or_else(|| home().join(".config"))
    }
}

/// The Downloads folder, which can be moved on Windows and is translated on Linux.
pub fn downloads() -> PathBuf {
    #[cfg(windows)]
    let found = windows::registry(
        windows::CURRENT_USER,
        r"Software\Microsoft\Windows\CurrentVersion\Explorer\User Shell Folders",
        "{374DE290-123F-4565-9164-39C4925E467B}",
    )
    .map(PathBuf::from);
    #[cfg(target_os = "macos")]
    let found = None;
    #[cfg(not(any(windows, target_os = "macos")))]
    let found = std::fs::read_to_string(config().join("user-dirs.dirs")).ok().and_then(|text| xdg_downloads(&text, &home()));
    found.filter(|p: &PathBuf| p.is_absolute()).unwrap_or_else(|| home().join("Downloads"))
}

/// Finds the line XDG_DOWNLOAD_DIR="$HOME/...". The home folder itself means "not set".
#[cfg_attr(any(windows, target_os = "macos"), allow(dead_code))]
fn xdg_downloads(text: &str, home: &Path) -> Option<PathBuf> {
    let value = text.lines().find_map(|l| l.trim().strip_prefix("XDG_DOWNLOAD_DIR="))?.trim().trim_matches('"');
    let path = match value.strip_prefix("$HOME") {
        Some(rest) => home.join(rest.trim_start_matches('/')),
        None => PathBuf::from(value),
    };
    (path != home).then_some(path)
}

/// Browsers don't see every folder a terminal does, so add the ones the tools are in.
pub fn extend_path() {
    let mut dirs: Vec<PathBuf> = Vec::new();
    #[cfg(target_os = "macos")]
    dirs.extend(["/opt/homebrew/bin", "/usr/local/bin"].map(PathBuf::from));
    #[cfg(all(unix, not(target_os = "macos")))]
    {
        // The .deb package puts its own copies next to this program.
        dirs.extend(std::env::current_exe().ok().and_then(|p| Some(p.parent()?.join("bin"))));
        dirs.extend(["/usr/local/bin", "/usr/bin", "/bin", "/home/linuxbrew/.linuxbrew/bin"].map(PathBuf::from));
        dirs.push(home().join(".local/bin"));
    }
    #[cfg(windows)]
    {
        // A browser that was already open has the PATH from before the tools were installed.
        dirs.push(config().join(r"Microsoft\WinGet\Links"));
        let user = windows::registry(windows::CURRENT_USER, "Environment", "Path");
        let machine = windows::registry(windows::LOCAL_MACHINE, r"SYSTEM\CurrentControlSet\Control\Session Manager\Environment", "Path");
        for path in [user, machine].into_iter().flatten() {
            dirs.extend(std::env::split_paths(&path).filter(|p| p.is_absolute()));
        }
    }
    let old = std::env::var_os("PATH").unwrap_or_default();
    dirs.extend(std::env::split_paths(&old));
    if let Ok(path) = std::env::join_paths(dirs) {
        std::env::set_var("PATH", path);
    }
}

/// A command that never opens a console window on Windows.
pub fn command(program: &str) -> Command {
    #[allow(unused_mut)]
    let mut cmd = Command::new(program);
    #[cfg(windows)]
    std::os::windows::process::CommandExt::creation_flags(&mut cmd, 0x0800_0000); // CREATE_NO_WINDOW
    cmd
}

#[cfg(windows)]
mod windows {
    use std::ffi::{c_void, OsStr, OsString};
    use std::os::windows::ffi::{OsStrExt, OsStringExt};
    use std::ptr::null_mut;

    // Registry roots are fixed numbers, sign-extended to the size of a pointer.
    pub const CURRENT_USER: isize = 0x8000_0001_u32 as i32 as isize;
    pub const LOCAL_MACHINE: isize = 0x8000_0002_u32 as i32 as isize;
    const TEXT: u32 = 0x2; // RRF_RT_REG_SZ, which also covers text with %NAMES%, already filled in

    #[link(name = "advapi32")]
    extern "system" {
        fn RegGetValueW(root: isize, key: *const u16, name: *const u16, flags: u32, kind: *mut u32, data: *mut c_void, bytes: *mut u32) -> i32;
    }

    /// Reads one text value from the registry.
    pub fn registry(root: isize, key: &str, name: &str) -> Option<OsString> {
        let wide = |s: &str| OsStr::new(s).encode_wide().chain([0]).collect::<Vec<u16>>();
        let (key, name) = (wide(key), wide(name));
        let mut bytes = 0u32;
        // SAFETY: both strings end in 0, and with no buffer only the size is written.
        let result = unsafe { RegGetValueW(root, key.as_ptr(), name.as_ptr(), TEXT, null_mut(), null_mut(), &mut bytes) };
        if result != 0 {
            return None;
        }
        let mut buf = vec![0u16; bytes as usize / 2 + 1];
        bytes = buf.len() as u32 * 2;
        // SAFETY: as above, and `bytes` is the size of `buf`.
        let result = unsafe { RegGetValueW(root, key.as_ptr(), name.as_ptr(), TEXT, null_mut(), buf.as_mut_ptr().cast(), &mut bytes) };
        let end = buf.iter().position(|c| *c == 0)?;
        (result == 0 && end > 0).then(|| OsString::from_wide(&buf[..end]))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn translated_downloads_folder() {
        let find = |text: &str| xdg_downloads(text, Path::new("/home/a"));
        assert_eq!(find("# x\nXDG_DOWNLOAD_DIR=\"$HOME/Muat Turun\"\n"), Some("/home/a/Muat Turun".into()));
        assert_eq!(find("XDG_DOWNLOAD_DIR=\"/data/dl\""), Some("/data/dl".into()));
        assert_eq!(find("XDG_DOWNLOAD_DIR=\"$HOME/\""), None);
        assert_eq!(find("XDG_MUSIC_DIR=\"$HOME/Music\""), None);
    }

    #[cfg(windows)]
    #[test]
    fn reads_the_registry() {
        assert!(windows::registry(windows::LOCAL_MACHINE, r"SYSTEM\CurrentControlSet\Control\Session Manager\Environment", "Path").is_some());
        assert!(windows::registry(windows::CURRENT_USER, "Environment", "no such value").is_none());
    }
}
