#!/bin/sh
# Removes the helper program and disconnects it from your browsers.
# Add --tools to also remove the Homebrew tools that install.sh added.
set -e
cd "$(dirname "$0")"
export PATH="/opt/homebrew/bin:/usr/local/bin:$PATH"

support="$HOME/Library/Application Support"
[ "$(uname -s)" = Darwin ] || support="$HOME/.config"
dir="$support/Video Downloader"

tools=
if [ "$1" = --tools ] && [ -f "$dir/homebrew.txt" ]; then
  tools=$(sort -u "$dir/homebrew.txt")
fi

if [ -x "$dir/video-downloader" ]; then
  "$dir/video-downloader" uninstall
else
  echo "The helper program is not installed."
fi
rm -rf "$dir" target

for tool in $tools; do
  case $tool in
    yt-dlp | ffmpeg | rust)
      # Homebrew refuses when something else still needs the tool.
      brew uninstall "$tool" || echo "Kept $tool."
      ;;
  esac
done
