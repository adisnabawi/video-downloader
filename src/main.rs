//! Companion program for the Video Downloader extension.
//!
//! Chrome starts it and talks over stdin/stdout (native messaging), so there is
//! no open network port, and Chrome only lets our own extension ID connect.
mod install;
mod job;
mod platform;
mod ytdlp;

use serde_json::{json, Value};
use std::collections::HashMap;
use std::io::{Read, Write};
use std::sync::{Arc, Mutex};
use std::thread;

pub const EXTENSION_ID: &str = "hgmgninjhjgiplidammccbbajmppcfpn";

pub fn send(msg: Value) {
    let body = msg.to_string();
    let mut out = std::io::stdout().lock();
    let _ = out.write_all(&(body.len() as u32).to_ne_bytes());
    let _ = out.write_all(body.as_bytes());
    let _ = out.flush();
}

fn receive(input: &mut impl Read) -> Option<Value> {
    let mut len = [0; 4];
    input.read_exact(&mut len).ok()?;
    let len = u32::from_ne_bytes(len) as usize;
    if len > 32 * 1024 * 1024 {
        return None;
    }
    let mut body = vec![0; len];
    input.read_exact(&mut body).ok()?;
    serde_json::from_slice(&body).ok()
}

fn main() {
    platform::extend_path();
    let arg = std::env::args().nth(1).unwrap_or_default();
    match arg.as_str() {
        "install" => return install::install(),
        "uninstall" => return install::uninstall(),
        "--version" => return println!("{}", env!("CARGO_PKG_VERSION")),
        _ if arg == format!("chrome-extension://{EXTENSION_ID}/") => {}
        _ => {
            eprintln!("The browser extension starts this program by itself.\nTo set it up, run: video-downloader install");
            std::process::exit(2);
        }
    }

    let jobs: Arc<Mutex<HashMap<String, Arc<job::Job>>>> = Default::default();
    let inspections = Arc::new(ytdlp::Proc::default());
    let mut input = std::io::stdin().lock();
    while let Some(msg) = receive(&mut input) {
        let text = |key: &str| msg[key].as_str().unwrap_or_default().to_string();
        match msg["cmd"].as_str() {
            Some("inspect") => {
                let proc = inspections.clone();
                thread::spawn(move || {
                    let mut reply = match ytdlp::inspect(&msg["candidates"], &proc) {
                        Ok(video) => json!({ "video": video }),
                        Err(error) => json!({ "error": error, "setup": !ytdlp::tools_ready() }),
                    };
                    reply["type"] = "inspect".into();
                    reply["req"] = msg["req"].clone();
                    send(reply);
                });
            }
            Some("download") => {
                let id = text("id");
                let job = Arc::new(job::Job::default());
                jobs.lock().unwrap().insert(id.clone(), job.clone());
                let jobs = jobs.clone();
                thread::spawn(move || {
                    let mut reply = match job::run(&id, &msg, &job) {
                        Ok(done) => done,
                        Err(_) if job.proc.is_cancelled() => json!({ "status": "cancelled" }),
                        Err(error) => json!({ "status": "failed", "error": error }),
                    };
                    reply["type"] = "job".into();
                    reply["id"] = id.clone().into();
                    jobs.lock().unwrap().remove(&id);
                    send(reply);
                });
            }
            Some("cancel") => {
                if let Some(job) = jobs.lock().unwrap().get(&text("id")) {
                    job.proc.cancel();
                }
            }
            Some("reveal") => job::reveal(&text("path")),
            _ => {}
        }
    }

    // The browser closed: stop everything and remove partial files.
    inspections.cancel();
    jobs.lock().unwrap().values().for_each(|j| j.proc.cancel());
    for _ in 0..30 {
        if jobs.lock().unwrap().is_empty() {
            break;
        }
        thread::sleep(std::time::Duration::from_millis(50));
    }
}
