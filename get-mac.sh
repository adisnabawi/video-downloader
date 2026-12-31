#!/bin/sh
# Gets the newest release from GitHub and opens its setup window.
# update.sh also uses it: sh get-mac.sh --update FOLDER copies the new files over the ones in FOLDER.
set -e
site=https://github.com/adisnabawi/video-downloader/releases

stop() {
  echo "$1" >&2
  exit 1
}

version() { sed -n 's/^ *"version": "\(.*\)",*$/\1/p' "$1/extension/manifest.json"; }

# Everything is inside a function, so the shell has read it all before the files are replaced.
main() {
  [ "$(uname -s)" = Darwin ] || stop "This is for Macs. For Windows and Ubuntu, see https://github.com/adisnabawi/video-downloader"
  update=false
  folder="$HOME/Applications/Video Downloader"
  if [ "$1" = --update ]; then
    update=true
    folder=$2
  fi
  [ ! -e "$folder/.git" ] || stop "$folder was made with git clone. Update it with git pull."

  # The latest release's page has its version in the address: .../tag/v1.2.3
  latest=$(curl -fsSL -o /dev/null -w '%{url_effective}' "$site/latest")
  latest=${latest##*/v}
  if [ -f "$folder/bin/video-downloader" ] && [ "$(version "$folder")" = "$latest" ]; then
    echo "Version $latest is the newest version."
  else
    echo "Getting version $latest from GitHub"
    tmp=$(mktemp -d) # macOS empties its temporary folder by itself
    file=video-downloader-mac.zip
    curl -fsSL -o "$tmp/$file" "$site/download/v$latest/$file"
    curl -fsSL -o "$tmp/SHA256SUMS" "$site/download/v$latest/SHA256SUMS"
    (cd "$tmp" && grep " $file\$" SHA256SUMS | shasum -a 256 -c - >/dev/null) || stop "The download is damaged. Try again."
    ditto -x -k "$tmp/$file" "$tmp/new"
    [ -f "$tmp/new/Video Downloader/install.sh" ] || stop "The download is incomplete. Try again."
    mkdir -p "$folder"
    ditto "$tmp/new/Video Downloader" "$folder"
  fi
  if ! $update; then
    echo "It is in $folder"
    open "$folder/Video Downloader Setup.app"
  fi
}

main "$@"
exit
