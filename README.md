<img src="docs/logo.svg" alt="" width="88">

# Video Downloader

A browser extension that finds the video on the page you are watching, plus a small Rust program that downloads it. Works in Chrome, Edge, Brave and Chromium, and in Arc on a Mac.

Install on: [Mac](#install-on-a-mac) | [Windows](#install-on-windows) | [Ubuntu](#install-on-ubuntu)

## Install on a Mac

You need Chrome, Edge, Brave, Arc or Chromium, opened at least once.

**1. Install [Homebrew](https://brew.sh)**, if you don't have it. In Terminal:

    /bin/bash -c "$(curl -fsSL https://raw.githubusercontent.com/Homebrew/install/HEAD/install.sh)"

**2. Get the newest version from GitHub.** In Terminal:

    curl -fsSL https://github.com/adisnabawi/video-downloader/releases/latest/download/get-mac.sh | sh

It puts the program in `Applications/Video Downloader` in your home folder, and opens the setup window. Keep the folder there, because the browser loads the extension from it.

**3. Click Install.** It installs what is missing (`yt-dlp` and `ffmpeg`) and connects each browser it finds. The first time can take several minutes. **Show details** shows the full log.

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="docs/install-dark.png">
  <img src="docs/install-light.png" alt="The setup window before installing. It lists yt-dlp, ffmpeg, the helper program and the browsers it will connect." width="420">
</picture>

**4. Add the extension to your browser.** The setup window shows these steps, with buttons to copy the address and find the folder:

1. Open `chrome://extensions` (this address also works in Edge, Brave and Arc).
2. Turn on **Developer mode**.
3. Click **Load unpacked** and choose the `extension` folder.
4. Quit the browser with Cmd+Q and open it again.

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="docs/steps-dark.png">
  <img src="docs/steps-light.png" alt="The setup window after installing, with four numbered steps for adding the extension to the browser." width="420">
</picture>

To check that it works, open a page with a video, press play, then click the extension's toolbar icon. You should see the video's title and a **Download** button. If macOS asks whether the browser may use your Downloads folder, click **Allow**.

**Intel Macs:** Homebrew no longer has ready-made Intel versions of `yt-dlp` and `ffmpeg`, so it would compile them, which can take hours or fail. Before step 3, put `yt-dlp`, `ffmpeg` and `ffprobe` in `/usr/local/bin` yourself. The [yt-dlp](https://github.com/yt-dlp/yt-dlp/releases) and [ffmpeg](https://ffmpeg.org/download.html) sites link to downloads.

## Install on Windows

You need 64-bit Windows 10 or 11 and Chrome, Edge or Brave, opened at least once.

1. Download [video-downloader-windows.zip](https://github.com/adisnabawi/video-downloader/releases/latest/download/video-downloader-windows.zip). Right-click it, choose **Extract All**, and put the folder where it will stay. The browser loads the extension from it.
2. Double-click `install.cmd` in the folder. If Windows warns about it, click **More info**, then **Run anyway**. It installs what is missing (`yt-dlp`, `ffmpeg` and Deno) with winget and connects your browsers.
3. Open `chrome://extensions`, turn on **Developer mode**, click **Load unpacked** and choose the `extension` folder inside the folder from step 1.
4. Close every browser window and open the browser again.

## Install on Ubuntu

You need Ubuntu 22.04 or newer.

1. In a terminal:

       cd /tmp
       curl -fLO "https://github.com/adisnabawi/video-downloader/releases/latest/download/video-downloader-ubuntu-$(dpkg --print-architecture).deb"
       sudo apt install "./video-downloader-ubuntu-$(dpkg --print-architecture).deb"

   This also installs `ffmpeg`. `yt-dlp` and Deno are inside the package.
2. Open `chrome://extensions`, turn on **Developer mode**, click **Load unpacked** and choose `/usr/share/video-downloader/extension`. In the file window, press Ctrl+L to type that address.
3. Quit the browser and open it again.

Use Chrome, Edge or Brave from its own website. Browsers from Snap or Flatpak, including the Chromium in Ubuntu's App Center, are sealed off and can't start the helper program.

## Use

1. Play the video.
2. Point at it and click **Download**, or click the toolbar icon.
3. Pick quality and subtitles. Files are saved in Downloads, with subtitles as `.srt`.

Keep the browser open until a download finishes.

## Update

Each of these gets the newest [release](https://github.com/adisnabawi/video-downloader/releases) from GitHub, and the newest `yt-dlp`. Sites change often, so try this first when one stops working.

| On | Do this |
| --- | --- |
| Mac | Open `Video Downloader Setup` and click **Update**, or run `./update.sh` |
| Windows | Double-click `update.cmd` |
| Ubuntu | Run `sudo video-downloader-update` |

Then open `chrome://extensions` and click the reload button on Video Downloader.

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="docs/update-dark.png">
  <img src="docs/update-light.png" alt="The setup window when everything is installed, with Uninstall, Browser steps and Update buttons." width="420">
</picture>

## If something goes wrong

Where it says `./install.sh`, on Windows run `install.cmd`, and on Ubuntu install the `.deb` again.

| What you see | What to do |
| --- | --- |
| `Homebrew is not installed` | Do step 1, then run `./install.sh` again. |
| `Keep this app in its folder` on a Mac | macOS does this to apps downloaded with a browser. Use the command in [step 2](#install-on-a-mac) instead. |
| `No supported browser found` | Open your browser once, then run `./install.sh` again. |
| `The helper program is not installed yet` in the extension | Run `./install.sh`, then quit and reopen the browser. Do the same after installing another browser. |
| `yt-dlp and ffmpeg are missing` in the extension | Run `./install.sh`. Copies installed with pip or conda don't count, because the browser can't see them. |
| `Couldn't save to Downloads` | In System Settings > Privacy & Security > Files and Folders, let your browser use Downloads. |
| `winget is missing` on Windows | Install **App Installer** from the Microsoft Store, then run `install.cmd` again. |
| `Access is denied` while installing on Windows | Close the browser, then run `install.cmd` again. |

Copy-protected (DRM) videos, such as Netflix, and videos that need a sign-in can't be downloaded.

## Remove

1. On a Mac, double-click `Video Downloader Setup` and click **Uninstall**. If the installer added `yt-dlp` or `ffmpeg`, it asks whether to remove those too. It never offers to remove tools you already had. On Windows, `uninstall.cmd` does the same. On Ubuntu, run `sudo apt remove video-downloader`.
2. In `chrome://extensions`, click **Remove** on Video Downloader. The app can't do this for you.
3. Delete this folder if you no longer want it.

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="docs/uninstall-dark.png">
  <img src="docs/uninstall-light.png" alt="The uninstall screen. It lists what is removed, says downloaded videos are kept, and has a checkbox for also removing ffmpeg and yt-dlp." width="420">
</picture>

Your downloaded videos are kept. In Terminal, `./uninstall.sh` on a Mac does the same as step 1, and `./uninstall.sh --tools` also removes the tools the installer added.

## Safety

- Every file is downloaded to a private temporary folder and its contents are checked. Only real video, audio and subtitle files reach Downloads; anything else is deleted.
- Files are always named `.mp4`, `.mkv`, `.webm`, `.m4a`, `.mp3`, `.ogg` or `.srt`, and are never executable.
- Your cookies and passwords are not used. The program opens no network port, and only this extension can talk to it.
- This is not an antivirus. Keep your system, yt-dlp and ffmpeg up to date.

## For developers

| Path | What it is |
| --- | --- |
| `extension/` | The browser extension. No build step. |
| `src/` | The Rust program. The browser starts it through native messaging. |
| `install.sh` | Installs the tools and connects the program to browsers. In a git clone it builds the program too, which needs Rust. |
| `get-mac.sh` | Gets the newest release on a Mac. |
| `update.sh` | Gets the newest release, or `git pull` in a git clone, and newer tools. Then runs `install.sh`. |
| `uninstall.sh` | Undoes `install.sh`. |
| `install.ps1`, `uninstall.ps1` | The same for Windows. The `.cmd` files start them with a double-click. |
| `build-deb.py`, `package.py` | Build the Ubuntu packages, and the zips for Mac and Windows. |
| `.github/workflows/release.yml` | Tests every push on all three systems, and publishes releases. |
| `Video Downloader Setup.app` | A window for the three scripts above. The code is `window.html` and `window.js` in `Contents/Resources`. |
| `docs/` | The logo and the pictures on this page. |

Run the tests with `cargo test`. `tests/e2e.py` downloads a small video through the installed program.

To publish a new version:

1. Put the new number in `Cargo.toml` and `extension/manifest.json`, then run `cargo build` so `Cargo.lock` gets it too.
2. Commit, then push the commit and a tag with the same number:

       git tag v0.2.0
       git push origin main v0.2.0

GitHub then tests it, builds everything and publishes the release. If a test fails, nothing is published.

To build the Ubuntu package, on Linux or a Mac, you need Python 3 and Rust from [rustup.rs](https://rustup.rs). Use `aarch64` and `arm64` instead for ARM. The file appears in `dist/`, with the newest `yt-dlp` and Deno inside:

    rustup target add x86_64-unknown-linux-musl
    python3 build-deb.py amd64

On a Mac, apart from the Homebrew tools and Rust's own download cache, setup writes only these files outside this folder, all under `~/Library/`:

- `Application Support/Video Downloader/video-downloader`
- `Application Support/Video Downloader/homebrew.txt`, the list of tools the installer added
- `Application Support/<browser>/NativeMessagingHosts/my.adis.video_downloader.json`
- `Logs/Video Downloader Setup.log`, the log of the last setup, removed after uninstalling

On Windows, setup writes to `%LOCALAPPDATA%\Video Downloader` and adds a `NativeMessagingHosts\my.adis.video_downloader` key for each browser under `HKEY_CURRENT_USER\Software`.

The `key` in `extension/manifest.json` fixes the extension's ID, which must match `EXTENSION_ID` in `src/main.rs`. Change both or neither.
