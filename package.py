#!/usr/bin/env python3
"""Packs a release: python3 package.py mac|windows PROGRAM

The zip in dist/ has the ready-made helper program in bin/, so nobody needs Rust.
"""
import re
import sys
import zipfile
from pathlib import Path

ROOT = Path(__file__).resolve().parent
FILES = {
    "mac": ["install.sh", "update.sh", "uninstall.sh", "get-mac.sh", "README.md", "extension", "docs", "Video Downloader Setup.app"],
    "windows": ["install.cmd", "install.ps1", "update.cmd", "uninstall.cmd", "uninstall.ps1", "README.md", "extension", "docs"],
}


def main():
    if len(sys.argv) != 3 or sys.argv[1] not in FILES:
        sys.exit("Usage: python3 package.py mac|windows PROGRAM")
    system, program = sys.argv[1], Path(sys.argv[2])
    version = re.search(r'^version = "(.+)"', (ROOT / "Cargo.toml").read_text(), re.M).group(1)
    if f'"version": "{version}"' not in (ROOT / "extension/manifest.json").read_text():
        sys.exit("Cargo.toml and extension/manifest.json have different versions.")
    files = {}
    for name in FILES[system]:
        path = ROOT / name
        for file in sorted(path.rglob("*")) if path.is_dir() else [path]:
            if file.is_file() and file.name != ".DS_Store":
                files[file.relative_to(ROOT).as_posix()] = file
    files["bin/video-downloader" + program.suffix] = program
    out = ROOT / "dist" / f"video-downloader-{system}.zip"
    out.parent.mkdir(exist_ok=True)
    with zipfile.ZipFile(out, "w", zipfile.ZIP_DEFLATED) as z:
        for name, file in files.items():
            info = zipfile.ZipInfo.from_file(file, f"Video Downloader/{name}")
            runs = name.endswith((".sh", "/MacOS/setup")) or name.startswith("bin/")
            info.create_system = 3  # Unix, so the permissions below are used
            info.external_attr = (0o100755 if runs else 0o100644) << 16
            info.compress_type = zipfile.ZIP_DEFLATED
            z.writestr(info, file.read_bytes())
    print(f"Built {out} for version {version}")


main()
