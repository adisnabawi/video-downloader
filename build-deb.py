#!/usr/bin/env python3
"""Builds the Ubuntu package: python3 build-deb.py [amd64|arm64]

Works on Linux and macOS. Needs Rust from rustup, for its ready-made Linux targets.
The package lands in dist/. Downloads are kept in target/deb/ and checked every time.
"""
import gzip
import hashlib
import io
import json
import os
import platform
import re
import subprocess
import sys
import tarfile
import urllib.request
import zipfile
from pathlib import Path

ROOT = Path(__file__).resolve().parent
CACHE = Path(os.environ.get("CARGO_TARGET_DIR", ROOT / "target")) / "deb"
HOST = "my.adis.video_downloader"
LIB = "usr/lib/video-downloader"
# Debian's name: Rust's name, and yt-dlp's file.
ARCHES = {"amd64": ("x86_64", "yt-dlp_linux"), "arm64": ("aarch64", "yt-dlp_linux_aarch64")}
# Where Chrome, Chromium and Brave, and Edge look for helper programs.
MANIFESTS = ["etc/opt/chrome", "etc/chromium", "etc/opt/edge"]

UPDATE = f"""#!/bin/sh
# Gets the newest release from GitHub, then the newest yt-dlp, which changes more often.
site=https://github.com/adisnabawi/video-downloader/releases
if [ "$(id -u)" != 0 ]; then
  echo "Run: sudo video-downloader-update" >&2
  exit 1
fi
have=$(dpkg-query -W -f '${{Version}}' video-downloader)
latest=$(curl -fsSL -o /dev/null -w '%{{url_effective}}' "$site/latest") || latest=
latest=${{latest##*/v}}
if [ -z "$latest" ]; then
  echo "Skipped the new version, because GitHub could not be reached."
elif dpkg --compare-versions "$latest" gt "$have"; then
  echo "Getting version $latest from GitHub"
  tmp=$(mktemp -d)
  chmod 755 "$tmp" # apt reads the file as another user
  file=video-downloader-ubuntu-$(dpkg --print-architecture).deb
  if curl -fsSL -o "$tmp/$file" "$site/download/v$latest/$file" &&
    curl -fsSL -o "$tmp/SHA256SUMS" "$site/download/v$latest/SHA256SUMS" &&
    (cd "$tmp" && grep " $file\$" SHA256SUMS | sha256sum -c -); then
    apt-get install -y "$tmp/$file" || exit 1
  else
    echo "Skipped the new version, because it could not be downloaded."
  fi
else
  echo "Version $have is the newest version."
fi
exec /{LIB}/bin/yt-dlp --ignore-config -U
"""

COPYRIGHT = """This package includes unmodified copies of:

yt-dlp, https://github.com/yt-dlp/yt-dlp
  The source is under the Unlicense. The ready-made program also contains
  GPLv3+ parts; see THIRD_PARTY_LICENSES.txt in its repository.

Deno, https://github.com/denoland/deno
  MIT License. Copyright 2018-2026 the Deno authors.
"""


def get(url):
    request = urllib.request.Request(url, headers={"User-Agent": "build-deb"})
    with urllib.request.urlopen(request, timeout=60) as r:
        return r.read()


def latest(repo, name, sums):
    """Downloads a file from a project's latest release and checks it against its checksum."""
    base = f"https://github.com/{repo}/releases/latest/download/"
    text = get(base + sums).decode()
    # One checksum file may list many downloads, one per line.
    lines = [line for line in text.splitlines() if line.split()[-1:] == [name]] if sums == "SHA2-256SUMS" else [text]
    match = re.search(r"\b[0-9a-fA-F]{64}\b", "\n".join(lines))
    if not match:
        sys.exit(f"No checksum found for {name}")
    want = match.group().lower()
    file = CACHE / f"{want[:16]}-{name}"
    if not file.is_file() or hashlib.sha256(file.read_bytes()).hexdigest() != want:
        print(f"Downloading {name}")
        data = get(base + name)
        if hashlib.sha256(data).hexdigest() != want:
            sys.exit(f"{name} doesn't match its checksum")
        file.write_bytes(data)
    return file.read_bytes()


def tar(files):
    """files: path -> (contents, mode). Everything belongs to root."""
    out = io.BytesIO()
    with tarfile.open(fileobj=out, mode="w", format=tarfile.GNU_FORMAT) as t:
        folders = {str(p) for f in files for p in Path(f).parents if str(p) != "."}
        for folder in ["", *sorted(folders)]:
            info = tarfile.TarInfo(f"./{folder}")
            info.type, info.mode = tarfile.DIRTYPE, 0o755
            info.uname = info.gname = "root"
            t.addfile(info)
        for name, (data, mode) in sorted(files.items()):
            info = tarfile.TarInfo(f"./{name}")
            info.size, info.mode = len(data), mode
            info.uname = info.gname = "root"
            t.addfile(info, io.BytesIO(data))
    return gzip.compress(out.getvalue(), 6, mtime=0)


def ar(members):
    out = b"!<arch>\n"
    for name, data in members:
        out += f"{name:<16}{0:<12}{0:<6}{0:<6}{'100644':<8}{len(data):<10}`\n".encode()
        out += data + b"\n" * (len(data) % 2)
    return out


def build_program(cpu):
    # Linked statically, so one package runs on every Ubuntu version.
    target = f"{cpu}-unknown-linux-musl"
    env = {**os.environ, "RUSTFLAGS": "-C linker=rust-lld -C linker-flavor=ld.lld"}
    command = ["cargo", "build", "--release", "--locked", "--target", target]
    if subprocess.run(command, cwd=ROOT, env=env).returncode:
        sys.exit(f"The build failed. If the target is missing, run: rustup target add {target}\n"
                 "That needs Rust from https://rustup.rs; Homebrew's and Ubuntu's own Rust don't have it.")
    return (CACHE.parent / target / "release/video-downloader").read_bytes()


def main():
    here = {"x86_64": "amd64", "aarch64": "arm64"}.get(platform.machine(), "") if sys.platform == "linux" else "amd64"
    arch = sys.argv[1] if len(sys.argv) > 1 else here
    if arch not in ARCHES:
        sys.exit("Usage: python3 build-deb.py [amd64|arm64]")
    cpu, ytdlp = ARCHES[arch]
    CACHE.mkdir(parents=True, exist_ok=True)
    version = re.search(r'^version = "(.+)"', (ROOT / "Cargo.toml").read_text(), re.M).group(1)
    extension_id = re.search(r'EXTENSION_ID: &str = "(\w+)"', (ROOT / "src/main.rs").read_text()).group(1)

    files = {f"{LIB}/video-downloader": (build_program(cpu), 0o755)}
    files[f"{LIB}/bin/yt-dlp"] = (latest("yt-dlp/yt-dlp", ytdlp, "SHA2-256SUMS"), 0o755)
    # yt-dlp needs Deno for YouTube.
    zipped = f"deno-{cpu}-unknown-linux-gnu.zip"
    with zipfile.ZipFile(io.BytesIO(latest("denoland/deno", zipped, f"{zipped}.sha256sum"))) as z:
        files[f"{LIB}/bin/deno"] = (z.read("deno"), 0o755)
    manifest = json.dumps({
        "name": HOST, "description": "Video Downloader", "type": "stdio", "path": f"/{LIB}/video-downloader",
        "allowed_origins": [f"chrome-extension://{extension_id}/"],
    }, indent=2) + "\n"
    for folder in MANIFESTS:
        files[f"{folder}/native-messaging-hosts/{HOST}.json"] = (manifest.encode(), 0o644)
    for file in sorted((ROOT / "extension").iterdir()):
        if file.is_file() and not file.name.startswith("."):
            files[f"usr/share/video-downloader/extension/{file.name}"] = (file.read_bytes(), 0o644)
    files["usr/bin/video-downloader-update"] = (UPDATE.encode(), 0o755)
    files["usr/share/doc/video-downloader/copyright"] = (COPYRIGHT.encode(), 0o644)

    control = f"""Package: video-downloader
Version: {version}
Architecture: {arch}
Maintainer: Video Downloader <root@localhost>
Installed-Size: {sum(len(d) for d, _ in files.values()) // 1024}
Depends: ffmpeg, curl, ca-certificates
Section: video
Priority: optional
Description: Saves videos from your browser
 The helper program for the Video Downloader browser extension, with the
 extension itself in /usr/share/video-downloader/extension.
"""
    package = ar([
        ("debian-binary", b"2.0\n"),
        ("control.tar.gz", tar({"control": (control.encode(), 0o644)})),
        ("data.tar.gz", tar(files)),
    ])
    out = ROOT / "dist" / f"video-downloader-ubuntu-{arch}.deb"
    out.parent.mkdir(exist_ok=True)
    out.write_bytes(package)
    print(f"Built {out} ({len(package) / 1e6:.0f} MB)")


main()
