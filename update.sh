#!/bin/sh
# Updates this program, yt-dlp and ffmpeg, then connects your browsers again.
# Something that can't be updated, for example offline, is left as it is.

# Inside a function, so the shell has read it all before this file is replaced.
main() {
  cd "$(dirname "$0")" || exit 1
  export PATH="$HOME/.cargo/bin:/opt/homebrew/bin:/usr/local/bin:$PATH"

  echo "Looking for a new version"
  if [ ! -e .git ]; then
    sh ./get-mac.sh --update "$PWD" ||
      echo "Skipped the new version, because it could not be downloaded."
  elif [ -n "$(git status --porcelain 2>&1)" ]; then
    echo "Skipped the new version, because files in this folder were changed."
  else
    GIT_TERMINAL_PROMPT=0 GIT_SSH_COMMAND="ssh -o BatchMode=yes" git pull --ff-only ||
      echo "Skipped the new version, because it could not be fetched."
  fi

  if command -v brew >/dev/null; then
    for tool in yt-dlp ffmpeg; do
      if brew list --formula "$tool" >/dev/null 2>&1; then
        echo "Updating $tool"
        brew upgrade "$tool" || echo "Skipped $tool, because Homebrew could not update it."
      fi
    done
  fi

  exec ./install.sh
}

main
exit
