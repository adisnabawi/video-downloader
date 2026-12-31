//! One download: fetch to a private temp folder, check it is really a video,
//! and only then move it to Downloads.
use crate::platform::{command, downloads};
use crate::ytdlp::{explain, valid_lang, Proc, Source};
use serde_json::{json, Value};
use std::fs;
use std::io::{Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::Mutex;

#[derive(Default)]
pub struct Job {
    pub proc: Proc,
}

const NOT_MEDIA: &str = "Blocked: the file from this site is not a real video. It was deleted.";
const CONTAINERS: &str = "mov,mp4,m4a,3gp,3g2,mj2,matroska,webm,mp3,ogg";

/// Removed when dropped, however the job ends.
struct TempDir(PathBuf);

impl TempDir {
    fn new(id: &str) -> Result<Self, String> {
        let id: String = id.chars().filter(|c| c.is_ascii_alphanumeric()).take(40).collect();
        let dir = std::env::temp_dir().join(format!("video-downloader-{}-{id}", std::process::id()));
        #[allow(unused_mut)]
        let mut b = fs::DirBuilder::new();
        #[cfg(unix)]
        std::os::unix::fs::DirBuilderExt::mode(&mut b, 0o700);
        b.create(&dir).map_err(|e| format!("Couldn't create a temporary folder: {e}"))?;
        Ok(Self(dir))
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        // Windows keeps files locked for a moment after a cancelled download stops.
        for _ in 0..10 {
            if fs::remove_dir_all(&self.0).is_ok() || !self.0.exists() {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(100));
        }
    }
}

pub fn run(id: &str, msg: &Value, job: &Job) -> Result<Value, String> {
    let source = Source::parse(&msg["source"])?;
    let title = safe_title(msg["title"].as_str().unwrap_or_default());
    let quality = msg["quality"].as_str().unwrap_or("best");
    let tmp = TempDir::new(id)?;
    fs::create_dir_all(downloads()).map_err(|_| "The Downloads folder can't be used.")?;

    let mut saved = None;
    if quality != "subs" {
        let file = fetch_media(id, &source, quality, &tmp.0, job)?;
        let ext = check_media(&file, &job.proc)?;
        let file = fix_length(id, file, ext, &tmp.0, job)?;
        saved = Some(publish(&file, &title, ext)?);
    }
    let mut warning = None;
    if msg["sub"].is_object() {
        progress(id, "Getting subtitles", None);
        // Name the subtitle after the video so players pick it up automatically.
        let stem = saved.as_ref().and_then(|p| p.file_stem()).map_or(title, |s| s.to_string_lossy().into_owned());
        match fetch_subtitle(&source, &msg["sub"], &tmp.0, job).and_then(|(f, lang)| publish(&f, &format!("{stem}.{lang}"), "srt")) {
            Ok(path) => {
                saved.get_or_insert(path);
            }
            Err(e) if saved.is_none() => return Err(e),
            Err(_) => warning = Some("The video was saved, but its subtitles could not be downloaded."),
        }
    }
    let path = saved.ok_or("Choose a subtitle first.")?;
    Ok(json!({ "status": "done", "path": path, "file": path.file_name().map(|f| f.to_string_lossy()), "warning": warning }))
}

fn progress(id: &str, stage: &str, numbers: Option<(f64, Option<f64>, f64)>) {
    let (got, total, speed) = numbers.unwrap_or_default();
    crate::send(json!({ "type": "job", "id": id, "status": "running", "stage": stage, "got": got, "total": total, "speed": speed }));
}

fn quality_args(quality: &str) -> Result<Vec<String>, String> {
    if quality == "audio" {
        return Ok(["-f", "ba/b", "-x", "--audio-format", "mp3"].map(String::from).to_vec());
    }
    let res = match quality {
        "best" => "res".into(),
        q => format!("res:{}", q.parse::<u32>().map_err(|_| "Unknown quality.")?),
    };
    // Resolution first, then the formats QuickTime can play (H.264 + AAC).
    let sort = format!("{res},fps,vcodec:h264,acodec:aac");
    Ok(["-f", "bv*+ba/b", "-S", &sort, "--merge-output-format", "mp4/mkv"].map(String::from).to_vec())
}

fn fetch_media(id: &str, source: &Source, quality: &str, tmp: &Path, job: &Job) -> Result<PathBuf, String> {
    let mut cmd = source.command();
    cmd.args(["--no-simulate", "--no-mtime", "--progress", "--newline", "--progress-delta", "0.3", "-N", "8"])
        .args(["--progress-template", "download:@P %(progress.downloaded_bytes)s %(progress.total_bytes)s %(progress.total_bytes_estimate)s %(progress.speed)s"])
        .args(["--progress-template", "postprocess:@W", "--print", "after_move:@F %(filepath)s"])
        .args(["-o", "media.%(ext)s", "-P"])
        .arg(tmp)
        .args(quality_args(quality)?)
        .args(["--", &source.url]);
    let file = Mutex::new(None);
    let result = job.proc.run(&mut cmd, |line| {
        if let Some(p) = line.strip_prefix("@P ").and_then(parse_progress) {
            progress(id, "Downloading", Some(p));
        } else if line.starts_with("@W") {
            progress(id, "Finishing", None);
        } else if let Some(f) = line.strip_prefix("@F ") {
            *file.lock().unwrap() = Some(PathBuf::from(f));
        }
    });
    result.map_err(|e| explain(&e))?;
    let file = file.into_inner().unwrap();
    file.filter(|f: &PathBuf| f.starts_with(tmp) && f.is_file()).ok_or_else(|| "The site sent no video.".into())
}

/// "got total estimate speed", where unknown values are "NA".
fn parse_progress(line: &str) -> Option<(f64, Option<f64>, f64)> {
    let v: Vec<Option<f64>> = line.split(' ').map(|x| x.parse().ok()).collect();
    match v[..] {
        [Some(got), total, estimate, speed] => Some((got, total.or(estimate).filter(|t| *t > 0.0), speed.unwrap_or(0.0))),
        _ => None,
    }
}

/// Reads the actual contents, ignoring what the site claims. Returns the extension
/// to save as, so a file can never arrive as .exe, .dmg, .app or similar.
fn check_media(file: &Path, proc: &Proc) -> Result<&'static str, String> {
    let lines = Mutex::new(Vec::new());
    let mut cmd = command("ffprobe");
    cmd.args(["-v", "error", "-protocol_whitelist", "file", "-format_whitelist", CONTAINERS])
        .args(["-show_entries", "format=format_name:stream=codec_type", "-of", "default=noprint_wrappers=1", "-i"])
        .arg(file);
    proc.run(&mut cmd, |l| lines.lock().unwrap().push(l.to_string())).map_err(|_| NOT_MEDIA)?;
    let lines = lines.into_inner().unwrap();
    let kind = |k: &str| lines.iter().any(|l| l.strip_prefix("codec_type=") == Some(k));
    let container = lines.iter().find_map(|l| l.strip_prefix("format_name=")).unwrap_or_default();
    // Matroska can carry arbitrary attached files.
    if !(kind("video") || kind("audio")) || kind("attachment") {
        return Err(NOT_MEDIA.into());
    }
    let was = file.extension().and_then(|e| e.to_str()).unwrap_or_default();
    match container {
        "mov,mp4,m4a,3gp,3g2,mj2" => Ok(if kind("video") { "mp4" } else { "m4a" }),
        "matroska,webm" => Ok(if was == "webm" { "webm" } else { "mkv" }),
        "mp3" => Ok("mp3"),
        "ogg" => Ok("ogg"),
        _ => Err(NOT_MEDIA.into()),
    }
}

/// Some sites send an MP4 in many small pieces and also state its full length up front.
/// Players such as QuickTime add the two and show double the real length, so rewrite the
/// file as one piece. Nothing is re-encoded. If it can't be rewritten, keep it as it came.
fn fix_length(id: &str, file: PathBuf, ext: &str, tmp: &Path, job: &Job) -> Result<PathBuf, String> {
    if !matches!(ext, "mp4" | "m4a") || !fs::File::open(&file).is_ok_and(|f| in_pieces(f).unwrap_or(false)) {
        return Ok(file);
    }
    progress(id, "Finishing", None);
    let fixed = tmp.join("fixed.mp4");
    let mut cmd = command("ffmpeg");
    cmd.args(["-v", "error", "-nostdin", "-protocol_whitelist", "file", "-format_whitelist", CONTAINERS, "-i"])
        .arg(&file)
        .args(["-map", "0:v?", "-map", "0:a?", "-map", "0:s?", "-c", "copy", "-movflags", "+faststart"])
        .arg(&fixed);
    let result = job.proc.run(&mut cmd, |_| {});
    if job.proc.is_cancelled() {
        return Err("Cancelled".into());
    }
    Ok(if result.is_ok() { fixed } else { file })
}

/// An MP4 is a list of boxes, each starting with its size and type. "moof" starts a piece.
fn in_pieces(mut file: impl Read + Seek) -> std::io::Result<bool> {
    let mut at = 0u64;
    loop {
        let mut head = [0; 16];
        file.seek(SeekFrom::Start(at))?;
        file.read_exact(&mut head[..8])?;
        if &head[4..8] == b"moof" {
            return Ok(true);
        }
        let size = match u32::from_be_bytes(head[..4].try_into().unwrap()) {
            1 => {
                file.read_exact(&mut head[8..])?;
                u64::from_be_bytes(head[8..].try_into().unwrap())
            }
            n => n.into(),
        };
        // 0 means "to the end of the file"; anything else this small is damaged.
        match at.checked_add(size) {
            Some(next) if size >= 8 => at = next,
            _ => return Ok(false),
        }
    }
}

/// `sub` is a language offered by the site, or the text of a subtitle the page loaded.
fn fetch_subtitle(source: &Source, sub: &Value, tmp: &Path, job: &Job) -> Result<(PathBuf, String), String> {
    const FAILED: &str = "The subtitles could not be downloaded.";
    let dir = tmp.join("subs");
    fs::create_dir(&dir).map_err(|_| FAILED)?;
    let lang = sub["lang"].as_str().unwrap_or("sub").to_string();
    if !valid_lang(&lang) {
        return Err(FAILED.into());
    }
    if let Some(text) = sub["text"].as_str() {
        fs::write(dir.join("page.vtt"), text).map_err(|_| FAILED)?;
    } else {
        let write = if sub["auto"] == true { "--write-auto-subs" } else { "--write-subs" };
        let mut cmd = source.command();
        cmd.args(["--skip-download", write, "--sub-langs", &lang, "--sub-format", "srt/vtt/best", "-o", "sub.%(ext)s", "-P"])
            .arg(&dir)
            .args(["--", &source.url]);
        job.proc.run(&mut cmd, |_| {}).map_err(|e| explain(&e))?;
    }
    let raw = fs::read_dir(&dir).map_err(|_| FAILED)?.flatten().map(|e| e.path()).next().ok_or(FAILED)?;
    // Re-writing through ffmpeg's subtitle reader proves it is a subtitle and drops anything else.
    let clean = tmp.join("clean.srt");
    let mut cmd = command("ffmpeg");
    cmd.args(["-v", "error", "-nostdin", "-protocol_whitelist", "file", "-format_whitelist", "webvtt,srt,ass", "-i"])
        .arg(&raw)
        .args(["-map", "0:s:0", "-c:s", "srt"])
        .arg(&clean);
    job.proc.run(&mut cmd, |_| {}).map_err(|_| FAILED)?;
    if fs::metadata(&clean).map_or(0, |m| m.len()) == 0 {
        return Err(FAILED.into());
    }
    Ok((clean, lang))
}

fn safe_title(title: &str) -> String {
    let hidden = |c: char| c.is_control() || matches!(c, '\u{200b}'..='\u{200f}' | '\u{202a}'..='\u{202e}' | '\u{2060}'..='\u{2069}' | '\u{feff}');
    let clean: String = title.chars().filter(|c| !hidden(*c)).map(|c| if "/\\:*?\"<>|%".contains(c) { '_' } else { c }).collect();
    let mut out = String::new();
    for c in clean.trim().trim_start_matches(['.', '-']).chars() {
        if out.len() + c.len_utf8() > 180 {
            break;
        }
        out.push(c);
    }
    let out = out.trim().trim_end_matches('.');
    if out.is_empty() {
        "video".into()
    } else if reserved(out) {
        format!("_{out}")
    } else {
        out.into()
    }
}

/// Names Windows keeps for devices, whatever extension follows.
fn reserved(name: &str) -> bool {
    let base = name.split('.').next().unwrap_or_default().trim_end().to_ascii_uppercase();
    let numbered = |p: &str| base.strip_prefix(p).is_some_and(|n| n.len() == 1 && n != "0" && n.as_bytes()[0].is_ascii_digit());
    matches!(base.as_str(), "CON" | "PRN" | "AUX" | "NUL") || numbered("COM") || numbered("LPT")
}

/// Moves a checked file into Downloads without ever replacing one that is there.
fn publish(file: &Path, stem: &str, ext: &str) -> Result<PathBuf, String> {
    #[cfg(unix)]
    let _ = fs::set_permissions(file, std::os::unix::fs::PermissionsExt::from_mode(0o644)); // never executable
    let dir = downloads();
    for n in 0..10_000 {
        let name = if n == 0 { format!("{stem}.{ext}") } else { format!("{stem} ({n}).{ext}") };
        let to = dir.join(name);
        // Reserve the name first, so two downloads can't pick the same one.
        match fs::OpenOptions::new().write(true).create_new(true).open(&to) {
            Ok(_) => {}
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => continue,
            Err(e) => return Err(format!("Couldn't save to Downloads: {e}")),
        }
        if let Err(e) = fs::rename(file, &to).or_else(|_| fs::copy(file, &to).map(|_| ())) {
            let _ = fs::remove_file(&to);
            return Err(format!("Couldn't save to Downloads: {e}"));
        }
        if cfg!(target_os = "macos") {
            // The marker browsers add to downloads, so macOS keeps applying its own checks.
            let _ = Command::new("/usr/bin/xattr").args(["-w", "com.apple.quarantine", "0081;00000000;Video Downloader;"]).arg(&to).output();
        }
        return Ok(to);
    }
    Err("Too many files with that name in Downloads.".into())
}

pub fn reveal(path: &str) {
    let path = PathBuf::from(path);
    if path.parent() != Some(&downloads()) || !path.is_file() {
        return;
    }
    let mut cmd = if cfg!(target_os = "macos") {
        let mut c = Command::new("/usr/bin/open");
        c.arg("-R").arg(&path);
        c
    } else if cfg!(windows) {
        #[allow(unused_mut)]
        let mut c = Command::new("explorer");
        // Explorer wants quotes around the path only. File names can't contain quotes.
        #[cfg(windows)]
        std::os::windows::process::CommandExt::raw_arg(&mut c, format!("/select,\"{}\"", path.display()));
        c
    } else {
        let mut c = Command::new("xdg-open");
        c.arg(downloads());
        c
    };
    // Some file managers only return when their window closes, so don't wait here.
    std::thread::spawn(move || cmd.output());
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn titles_are_safe_file_names() {
        assert_eq!(safe_title("../../etc/passwd"), "_.._etc_passwd");
        assert_eq!(safe_title("..."), "video");
        assert_eq!(safe_title("Cat\u{202e}4pm.exe"), "Cat4pm.exe"); // an extension is always added after this
        assert_eq!(safe_title("con"), "_con");
        assert_eq!(safe_title("COM1.x"), "_COM1.x");
        assert_eq!(safe_title("Contact"), "Contact");
        assert_eq!(safe_title("Lagu Raya / 2026"), "Lagu Raya _ 2026");
        assert!(safe_title(&"字".repeat(300)).len() <= 180);
    }

    #[test]
    fn progress_lines() {
        assert_eq!(parse_progress("10 100 NA 5.5"), Some((10.0, Some(100.0), 5.5)));
        assert_eq!(parse_progress("10 NA 90.5 NA"), Some((10.0, Some(90.5), 0.0)));
        assert_eq!(parse_progress("NA NA NA NA"), None);
    }

    #[test]
    fn finds_mp4_in_pieces() {
        let pieces = |bytes: &[u8]| in_pieces(std::io::Cursor::new(bytes.to_vec())).unwrap_or(false);
        assert!(pieces(b"\0\0\0\x0cftypisom\0\0\0\x08moof"));
        assert!(pieces(b"\0\0\0\x01mdat\0\0\0\0\0\0\0\x10\0\0\0\x08moof")); // 64-bit size
        assert!(!pieces(b"\0\0\0\x0cftypmoof\0\0\0\x08mdat")); // only counts as a box type
        assert!(!pieces(b"\0\0\0\0mdat....moof") && !pieces(b"\0\0\0\x02free") && !pieces(b""));
        assert!(!pieces(b"\0\0\0\x01mdat\xff\xff\xff\xff\xff\xff\xff\xff"));
    }

    #[test]
    fn quality_cannot_inject_options() {
        assert!(quality_args("720").is_ok());
        assert!(quality_args("720,x --exec").is_err());
    }
}
