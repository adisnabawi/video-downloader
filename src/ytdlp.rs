//! Running yt-dlp safely, and reading what a page offers.
use crate::platform::command;
use serde_json::{json, Value};
use std::collections::BTreeSet;
use std::io::{BufRead, BufReader, Read};
use std::process::{Command, Stdio};
use std::sync::Mutex;
use std::thread;

/// The child processes of one task, so they can all be stopped together.
#[derive(Default)]
pub struct Proc(Mutex<(bool, Vec<u32>)>);

impl Proc {
    pub fn is_cancelled(&self) -> bool {
        self.0.lock().unwrap().0
    }

    pub fn cancel(&self) {
        let mut s = self.0.lock().unwrap();
        s.0 = true;
        for pid in &s.1 {
            // yt-dlp starts ffmpeg itself, so stop the whole process group.
            #[cfg(unix)]
            let _ = Command::new("/bin/kill").args(["-KILL", "--", &format!("-{pid}")]).stderr(Stdio::null()).status();
            #[cfg(windows)]
            let _ = command("taskkill").args(["/PID", &pid.to_string(), "/T", "/F"]).stdout(Stdio::null()).status();
        }
    }

    /// Runs a program, passing each output line to `line`. Err holds its last error line.
    pub fn run(&self, cmd: &mut Command, line: impl Fn(&str) + Sync) -> Result<(), String> {
        // stdout belongs to the browser, so children must never inherit it.
        cmd.stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::piped()).env("PYTHONIOENCODING", "utf-8");
        #[cfg(unix)]
        std::os::unix::process::CommandExt::process_group(cmd, 0);
        let mut child = {
            let mut s = self.0.lock().unwrap();
            if s.0 {
                return Err("Cancelled".into());
            }
            let child = cmd.spawn().map_err(|_| SETUP.to_string())?;
            s.1.push(child.id());
            child
        };
        let error = Mutex::new(String::new());
        let (out, err) = (child.stdout.take().unwrap(), child.stderr.take().unwrap());
        thread::scope(|scope| {
            scope.spawn(|| {
                read_lines(err, |l| {
                    if l.starts_with("ERROR:") {
                        *error.lock().unwrap() = l.to_string();
                    }
                    line(l);
                })
            });
            read_lines(out, &line);
        });
        // Forget the pid before it is reaped and could be reused.
        let mut s = self.0.lock().unwrap();
        s.1.retain(|p| *p != child.id());
        let ok = child.wait().map_err(|e| e.to_string())?.success();
        if ok { Ok(()) } else { Err(error.into_inner().unwrap()) }
    }
}

fn read_lines(stream: impl Read, each: impl Fn(&str)) {
    let mut reader = BufReader::new(stream);
    let mut buf = Vec::new();
    while reader.read_until(b'\n', &mut buf).is_ok_and(|n| n > 0) {
        each(String::from_utf8_lossy(&buf).trim_end());
        buf.clear();
    }
}

pub const SETUP: &str = if cfg!(target_os = "macos") {
    "yt-dlp and ffmpeg are missing. In Terminal run: brew install yt-dlp ffmpeg"
} else if cfg!(windows) {
    "yt-dlp and ffmpeg are missing. Run install.cmd again."
} else {
    "yt-dlp or ffmpeg is missing. Install the Video Downloader .deb package again."
};

pub fn tools_ready() -> bool {
    let runs = |cmd: &str, arg: &str| {
        let s = command(cmd).arg(arg).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).status();
        s.is_ok_and(|s| s.success())
    };
    runs("yt-dlp", "--version") && runs("ffmpeg", "-version") && runs("ffprobe", "-version")
}

/// Where a video comes from. Headers are what the browser itself sent, which many
/// players require. Cookies are never passed along.
pub struct Source {
    pub url: String,
    referer: Option<String>,
    origin: Option<String>,
}

impl Source {
    pub fn parse(v: &Value) -> Result<Self, String> {
        let web = |key: &str| v[key].as_str().filter(|u| valid_url(u)).map(String::from);
        Ok(Self { url: web("url").ok_or("Only http and https links can be downloaded.")?, referer: web("referer"), origin: web("origin") })
    }

    /// A yt-dlp command with everything that could run other code switched off.
    pub fn command(&self) -> Command {
        let mut cmd = command("yt-dlp");
        cmd.args(["--ignore-config", "--no-plugin-dirs", "--no-exec", "--no-remote-components", "--no-cookies", "--no-cookies-from-browser"])
            .args(["--encoding", "utf-8"]) // Windows would otherwise garble file names
            .args(["--no-warnings", "--no-playlist", "--playlist-items", "1", "--socket-timeout", "20", "--downloader", "m3u8:native"]);
        if let Some(r) = &self.referer {
            cmd.args(["--referer", r]);
        }
        if let Some(o) = &self.origin {
            cmd.args(["--add-headers", &format!("Origin:{o}")]);
        }
        cmd
    }
}

pub fn valid_url(url: &str) -> bool {
    let rest = url.strip_prefix("https://").or_else(|| url.strip_prefix("http://"));
    rest.is_some_and(|r| !r.is_empty() && !r.starts_with('/')) && !url.contains(|c: char| c.is_whitespace() || c.is_control())
}

pub fn valid_lang(lang: &str) -> bool {
    // yt-dlp reads this as a pattern, so allow plain language codes only.
    !lang.is_empty() && lang != "all" && lang.len() < 60 && lang.chars().all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_') && !lang.starts_with('-')
}

/// Tries the page first, then the streams the browser actually loaded.
pub fn inspect(candidates: &Value, proc: &Proc) -> Result<Value, String> {
    let mut first_error = None;
    for (n, c) in candidates.as_array().into_iter().flatten().take(8).enumerate() {
        let result = Source::parse(c).and_then(|s| inspect_one(&s, proc));
        match result {
            Ok(mut video) => {
                video["source"] = c.clone();
                video["index"] = n.into();
                return Ok(video);
            }
            Err(e) => {
                let stop = e == DRM || e == SETUP;
                if stop {
                    return Err(e);
                }
                first_error.get_or_insert(e);
            }
        }
    }
    Err(first_error.unwrap_or_else(|| NOTHING.into()))
}

fn inspect_one(source: &Source, proc: &Proc) -> Result<Value, String> {
    let text = Mutex::new(String::new());
    let mut cmd = source.command();
    cmd.args(["-J", "--", &source.url]);
    proc.run(&mut cmd, |l| {
        if l.starts_with('{') {
            *text.lock().unwrap() = l.to_string();
        }
    })
    .map_err(|e| explain(&e))?;
    let info: Value = serde_json::from_str(&text.into_inner().unwrap()).map_err(|_| NOTHING)?;
    let mut video = summarize(if info["_type"] == "playlist" { &info["entries"][0] } else { &info })?;
    // Not a site yt-dlp knows by name, so the page title is the better title.
    video["generic"] = ["Generic", "HTML5MediaEmbed"].contains(&info["extractor_key"].as_str().unwrap_or_default()).into();
    Ok(video)
}

fn summarize(info: &Value) -> Result<Value, String> {
    let formats = info["formats"].as_array().filter(|f| !f.is_empty()).ok_or(NOTHING)?;
    if info["is_live"] == true {
        return Err("This is a live stream. It can be downloaded once the broadcast has ended.".into());
    }
    let heights: BTreeSet<u64> = formats.iter().filter(|f| f["vcodec"] != "none").filter_map(|f| f["height"].as_u64()).collect();
    let subs = |key: &str| -> Vec<Value> {
        let tracks = info[key].as_object().into_iter().flatten();
        tracks
            .filter(|(lang, _)| valid_lang(lang) && *lang != "live_chat")
            .take(300)
            .map(|(lang, list)| json!({ "lang": lang, "name": list[0]["name"].as_str().unwrap_or(lang) }))
            .collect()
    };
    Ok(json!({
        "title": info["title"].as_str().unwrap_or("Video"),
        "duration": info["duration"].as_f64(),
        "heights": heights.into_iter().rev().collect::<Vec<_>>(),
        "subs": subs("subtitles"),
        "autoSubs": subs("automatic_captions"),
    }))
}

const DRM: &str = "This video is copy-protected (DRM), so it can't be downloaded.";
const NOTHING: &str = "No downloadable video was found here. Press play on the video, then try again.";

pub fn explain(error: &str) -> String {
    let e = error.to_lowercase();
    let has = |words: &[&str]| words.iter().any(|w| e.contains(w));
    if error == SETUP {
        SETUP.into()
    } else if has(&["drm"]) {
        DRM.into()
    } else if has(&["unsupported url", "no video formats", "no video could be found", "no media found"]) {
        NOTHING.into()
    } else if has(&["sign in", "log in", "login", "cookies", "private video", "members-only"]) {
        "This video is private or needs a sign-in, so it can't be downloaded.".into()
    } else if has(&["no space left"]) {
        "The disk is full.".into()
    } else if has(&["http error 403", "http error 410"]) {
        "The site's link has expired. Reload the page, press play, then try again.".into()
    } else if has(&["failed to resolve", "name or service not known", "nodename nor servname", "getaddrinfo failed", "timed out"]) {
        "Couldn't reach the site. Check your internet connection.".into()
    } else {
        let msg = error.trim_start_matches("ERROR:").split("; please report").next().unwrap_or("").trim();
        if msg.is_empty() { "The download failed.".into() } else { msg.chars().take(200).collect() }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rejects_unsafe_input() {
        assert!(valid_url("https://example.com/v?a=1"));
        for bad in ["", "example.com", "https://", "file:///etc/passwd", "--exec x", "https://a b", "https://a\nX: y"] {
            assert!(!valid_url(bad), "{bad}");
        }
        assert!(valid_lang("zh-Hans") && valid_lang("en"));
        for bad in ["", "all", ".*", "en,ms", "-all", "a b"] {
            assert!(!valid_lang(bad), "{bad}");
        }
    }
}
