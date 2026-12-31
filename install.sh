#!/bin/sh
# Installs what is missing and connects the helper program to your browsers.
# Safe to run again: use it to repair the setup.
set -e
cd "$(dirname "$0")"

stop() {
  echo "$1" >&2
  exit 1
}

if [ "$(id -u)" = 0 ]; then
  stop "Run this without sudo. It installs for your own user account only."
fi

# A release has the program ready-made. A git clone builds it.
ready=false
if [ -f bin/video-downloader ]; then ready=true; fi

mac=false
if [ "$(uname -s)" = Darwin ]; then mac=true; fi
if $mac && ! $ready; then
  xcode-select -p >/dev/null 2>&1 ||
    stop "Apple's command line tools are missing. Run: xcode-select --install
When that finishes, run this again."
fi

export PATH="$HOME/.cargo/bin:/opt/homebrew/bin:/usr/local/bin:$PATH"

# A Mac browser only sees these folders, not the ones your Terminal adds. A yt-dlp
# from pip or conda works in Terminal but not in the browser, so look only here.
tool_path=$PATH
if $mac; then
  tool_path=/opt/homebrew/bin:/usr/local/bin:/usr/bin:/bin:/usr/sbin:/sbin
fi
has() { (PATH=$tool_path; command -v "$1" >/dev/null); }

need=
# Older versions of yt-dlp lack a safety option the program relies on.
if ! has yt-dlp || ! (PATH=$tool_path; yt-dlp --help 2>/dev/null) | grep -q -e --no-remote-components; then
  need="yt-dlp"
fi
if ! has ffmpeg || ! has ffprobe; then
  need="$need ffmpeg"
fi
if ! $ready && ! command -v cargo >/dev/null; then
  # Homebrew has ready-made Rust for Apple silicon; on Intel it would be compiled for hours.
  if $mac && [ "$(uname -m)" = arm64 ]; then
    need="$need rust"
  else
    stop "Rust is not installed. Get it from https://rustup.rs, then run this again."
  fi
fi

if [ -n "$need" ]; then
  command -v brew >/dev/null ||
    stop "Homebrew is not installed. Get it from https://brew.sh, then run this again."
  echo "Installing with Homebrew: $need"
  if $mac; then
    # Remember what was not here before, so uninstall.sh never offers to remove your own tools.
    added=
    for tool in $need; do
      brew list --formula "$tool" >/dev/null 2>&1 || added="$added $tool"
    done
  fi
  # shellcheck disable=SC2086 # one word per package
  brew install $need
  if $mac && [ -n "$added" ]; then
    support="$HOME/Library/Application Support/Video Downloader"
    mkdir -p "$support"
    for tool in $added; do echo "$tool"; done >>"$support/homebrew.txt"
  fi
fi

if $ready; then
  ./bin/video-downloader install
else
  cargo build --release --locked
  ./target/release/video-downloader install
fi

echo
echo "Last step, in your browser:"
echo "  1. Open chrome://extensions and turn on Developer mode"
echo "  2. Click Load unpacked and choose: $(pwd)/extension"
echo "If the extension is already loaded, click its reload button there instead."
