# Video Downloader

A browser extension that finds the video on the page you are watching, plus a small Rust program that downloads it. Works in Chrome, Edge, Brave and Chromium, and in Arc on a Mac.

Install on: [Mac](#install-on-a-mac) | [Windows](#install-on-windows) | [Ubuntu](#install-on-ubuntu)

## Install on a Mac

You need a Mac with Apple silicon (M1 or later) and one of the browsers above, opened at least once. For an Intel Mac, see [below](#intel-macs).

**1. Install [Homebrew](https://brew.sh)**, if you don't have it. In Terminal:

    /bin/bash -c "$(curl -fsSL https://raw.githubusercontent.com/Homebrew/install/HEAD/install.sh)"

It also installs Apple's command line tools.

**2. Put this folder where it will stay.** The browser loads the extension from it, so moving or deleting it later breaks the extension.

**3. Double-click `Video Downloader Setup`** in this folder, then click **Install**. It installs what is missing (`yt-dlp`, `ffmpeg`, Rust), builds the program and connects it to each browser it finds. The first time can take several minutes. **Show Details** opens the full log.

If macOS won't open the app, go to System Settings > Privacy & Security, click **Open Anyway** and try again. Keep the app in this folder; it doesn't work on its own elsewhere.

Prefer Terminal? This does the same:

    cd ~/claude/video-downloader    # or wherever you put it
    ./install.sh

**4. Add the extension to your browser:**

1. Open `chrome://extensions` (this address also works in Edge, Brave and Arc).
2. Turn on **Developer mode**.
3. Click **Load unpacked** and choose the `extension` folder inside this one.

**5. Quit the browser with Cmd+Q and open it again.**

### Check that it works

Open `Video Downloader Setup` at any time to see what is installed and which browsers are connected.

Open a page with a video, press play, then click the extension's toolbar icon. You should see the video's title and a **Download** button. If macOS asks whether the browser may use your Downloads folder, click **Allow**.

### Intel Macs

Homebrew no longer has ready-made Intel Mac versions of `yt-dlp`, `ffmpeg` or Rust, so it would have to compile them, which can take hours or fail. Instead, before step 3:

- Install Rust from [rustup.rs](https://rustup.rs).
- Put `yt-dlp`, `ffmpeg` and `ffprobe` in `/usr/local/bin`. The [yt-dlp](https://github.com/yt-dlp/yt-dlp/releases) and [ffmpeg](https://ffmpeg.org/download.html) sites link to downloads.

The installer uses them if they are there.

## Install on Windows

You need 64-bit Windows 10 or 11 and Chrome, Edge or Brave, opened at least once.

1. Put this folder where it will stay. The browser loads the extension from it.
2. Double-click `install.cmd`. If Windows warns about it, click **More info**, then **Run anyway**. It installs what is missing (`yt-dlp`, `ffmpeg`, Deno, Rust) with winget, builds the program and connects it to your browsers. The first time can take several minutes.
3. Open `chrome://extensions`, turn on **Developer mode**, click **Load unpacked** and choose the `extension` folder inside this one.
4. Close every browser window and open the browser again.

## Install on Ubuntu

You need the `.deb` file for your computer: `amd64` for most PCs, `arm64` for ARM. To make it yourself, see [below](#for-developers).

1. In a terminal, in the folder with the file:

       sudo apt install ./video-downloader_0.1.0_amd64.deb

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

| To update | Do this |
| --- | --- |
| Site support (sites change often, so try this first when one stops working) | Mac: `brew upgrade yt-dlp ffmpeg`<br>Windows: `winget upgrade yt-dlp.yt-dlp`<br>Ubuntu: `sudo video-downloader-update` |
| This program, after its code changes | Mac: `./install.sh`<br>Windows: `install.cmd`<br>Ubuntu: install the new `.deb`<br>Then click reload on the extension in `chrome://extensions` |

## If something goes wrong

Where it says `./install.sh`, on Windows run `install.cmd`, and on Ubuntu install the `.deb` again.

| What you see | What to do |
| --- | --- |
| `Homebrew is not installed` | Do step 1, then run `./install.sh` again. |
| `Apple's command line tools are missing` | Run `xcode-select --install`, wait for it to finish, then run `./install.sh` again. |
| `permission denied: ./install.sh` | Run `sh install.sh` instead. |
| `lock file version 4` error while building | Your Rust is too old. Run `rustup update`, or `brew upgrade rust` if it came from Homebrew. |
| `No supported browser found` | Open your browser once, then run `./install.sh` again. |
| `The helper program is not installed yet` in the extension | Run `./install.sh`, then quit and reopen the browser. Do the same after installing another browser. |
| `yt-dlp and ffmpeg are missing` in the extension | Run `./install.sh`. Copies installed with pip or conda don't count, because the browser can't see them. |
| `Couldn't save to Downloads` | In System Settings > Privacy & Security > Files and Folders, let your browser use Downloads. |
| `winget is missing` on Windows | Install **App Installer** from the Microsoft Store, then run `install.cmd` again. |
| `Access is denied` while installing on Windows | Close the browser, then run `install.cmd` again. |

Copy-protected (DRM) videos, such as Netflix, and videos that need a sign-in can't be downloaded.

## Remove

1. On a Mac, double-click `Video Downloader Setup` and click **Uninstall**. If the installer added `yt-dlp`, `ffmpeg` or Rust, it asks whether to remove those too. It never offers to remove tools you already had. On Windows, `uninstall.cmd` does the same. On Ubuntu, run `sudo apt remove video-downloader`.
2. In `chrome://extensions`, click **Remove** on Video Downloader. The app can't do this for you.
3. Delete this folder if you no longer want it.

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
| `install.sh` | Installs the tools, builds the program and connects it to browsers. |
| `uninstall.sh` | Undoes `install.sh`. |
| `install.ps1`, `uninstall.ps1` | The same for Windows. The `.cmd` files start them with a double-click. |
| `build-deb.py` | Builds the Ubuntu package. |
| `Video Downloader Setup.app` | Windows for the two scripts above. The code is the shell script `Contents/MacOS/setup`. |

Run the tests with `cargo test`.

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
