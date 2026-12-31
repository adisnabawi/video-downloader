//! Tells Chromium browsers where this program is and which extension may use it.
use crate::platform::config;
use crate::{ytdlp, EXTENSION_ID};
use serde_json::json;
use std::fs;
use std::io;
use std::path::Path;

const HOST: &str = "my.adis.video_downloader";

/// Name, and settings folder inside `config()`.
#[cfg(target_os = "macos")]
const BROWSERS: &[(&str, &str)] =
    &[("Chrome", "Google/Chrome"), ("Edge", "Microsoft Edge"), ("Brave", "BraveSoftware/Brave-Browser"), ("Arc", "Arc/User Data"), ("Chromium", "Chromium")];
/// On Windows the same names are also used in the registry.
#[cfg(windows)]
const BROWSERS: &[(&str, &str)] =
    &[("Chrome", r"Google\Chrome"), ("Edge", r"Microsoft\Edge"), ("Brave", r"BraveSoftware\Brave-Browser"), ("Chromium", "Chromium")];
#[cfg(not(any(windows, target_os = "macos")))]
const BROWSERS: &[(&str, &str)] =
    &[("Chrome", "google-chrome"), ("Edge", "microsoft-edge"), ("Brave", "BraveSoftware/Brave-Browser"), ("Chromium", "chromium")];

fn browsers() -> Vec<(&'static str, &'static str)> {
    let used = |p: &str| {
        let dir = config().join(p);
        if cfg!(windows) { dir.join("User Data") } else { dir }.is_dir()
    };
    BROWSERS.iter().copied().filter(|(_, p)| used(p)).collect()
}

#[cfg(not(windows))]
mod connection {
    use super::*;

    fn file(browser: &str) -> std::path::PathBuf {
        config().join(browser).join("NativeMessagingHosts").join(format!("{HOST}.json"))
    }

    pub fn add(browser: &str, manifest: &str, _dir: &Path) -> io::Result<()> {
        let file = file(browser);
        fs::create_dir_all(file.parent().unwrap())?;
        fs::write(file, manifest)
    }

    pub fn remove(browser: &str) {
        let _ = fs::remove_file(file(browser));
    }
}

/// Windows browsers look in the registry for the path of the manifest.
#[cfg(windows)]
mod connection {
    use super::*;
    use std::process::Stdio;

    /// Brave reads Chrome's key, so give it both.
    fn keys(browser: &str) -> Vec<String> {
        let key = |b: &str| format!(r"HKCU\Software\{b}\NativeMessagingHosts\{HOST}");
        let mut keys = vec![key(browser)];
        if browser.starts_with("BraveSoftware") {
            keys.push(key(r"Google\Chrome"));
        }
        keys
    }

    fn reg(args: &[&str]) -> io::Result<()> {
        let status = crate::platform::command("reg").args(args).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).status()?;
        if status.success() { Ok(()) } else { Err(io::Error::other("the registry could not be changed")) }
    }

    pub fn add(browser: &str, manifest: &str, dir: &Path) -> io::Result<()> {
        let file = dir.join(format!("{HOST}.json"));
        fs::write(&file, manifest)?;
        let file = file.to_str().ok_or_else(|| io::Error::other("the folder name can't be used"))?;
        keys(browser).iter().try_for_each(|key| reg(&["add", key, "/ve", "/t", "REG_SZ", "/d", file, "/f"]))
    }

    pub fn remove(browser: &str) {
        for key in keys(browser) {
            let _ = reg(&["delete", &key, "/f"]);
        }
    }
}

fn fail(message: String) -> ! {
    eprintln!("{message}");
    std::process::exit(1)
}

pub fn install() {
    let dir = config().join("Video Downloader");
    let program = dir.join(if cfg!(windows) { "video-downloader.exe" } else { "video-downloader" });
    let copy = || -> io::Result<()> {
        fs::create_dir_all(&dir)?;
        let _ = fs::remove_file(&program);
        fs::copy(std::env::current_exe()?, &program)?;
        Ok(())
    };
    if let Err(e) = copy() {
        // Windows won't replace a program while it is running.
        let hint = if cfg!(windows) { "\nClose your browser, then run this again." } else { "" };
        fail(format!("Couldn't install: {e}{hint}"));
    }
    let manifest = json!({
        "name": HOST, "description": "Video Downloader", "type": "stdio", "path": program,
        "allowed_origins": [format!("chrome-extension://{EXTENSION_ID}/")],
    });
    let found = browsers();
    let mut connected = 0;
    for (name, path) in &found {
        match connection::add(path, &format!("{manifest:#}\n"), &dir) {
            Ok(_) => {
                connected += 1;
                println!("Connected to {name}");
            }
            Err(e) => eprintln!("Couldn't connect to {name}: {e}"),
        }
    }
    if found.is_empty() {
        let arc = if cfg!(target_os = "macos") { ", Brave or Arc" } else { " or Brave" };
        fail(format!("No supported browser found. Install Chrome, Edge{arc}, open it once, then run this again."));
    }
    if connected == 0 {
        std::process::exit(1);
    }
    if !ytdlp::tools_ready() {
        println!("\n{}", ytdlp::SETUP);
    }
}

pub fn uninstall() {
    // Every browser, in case one was removed since.
    for (_, path) in BROWSERS {
        connection::remove(path);
    }
    // Windows can't delete a running program, so there uninstall.ps1 removes the folder.
    if !cfg!(windows) {
        let _ = fs::remove_dir_all(config().join("Video Downloader"));
    }
    println!("Removed. You can now remove the extension from your browser too.");
}
