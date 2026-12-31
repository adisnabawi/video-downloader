# Installs what is missing and connects the helper program to your browsers.
# A release has the program ready-made, in bin. A git clone builds it.
# Double-click install.cmd to run it. Safe to run again, to repair the setup.
# update.cmd runs it with -Update, which first gets the newest release, yt-dlp and ffmpeg.
param([switch]$Update, [switch]$Fetched)
Set-Location -LiteralPath $PSScriptRoot
$dir = Join-Path $env:LOCALAPPDATA 'Video Downloader'
$gnu = 'stable-x86_64-pc-windows-gnu'

function Stop-Setup($text) {
    Write-Host ''
    Write-Host $text -ForegroundColor Red
    exit 1
}

# Programs installed a moment ago are not in this window's PATH yet, so read it again.
function Update-Path {
    $env:Path = @(
        (Join-Path $env:LOCALAPPDATA 'Microsoft\WinGet\Links')
        [Environment]::GetEnvironmentVariable('Path', 'User')
        [Environment]::GetEnvironmentVariable('Path', 'Machine')
        (Join-Path $env:USERPROFILE '.cargo\bin')
        $env:Path
    ) -join ';'
}

function Test-Tool($name) { [bool](Get-Command $name -CommandType Application -ErrorAction SilentlyContinue) }

function Test-YtDlp {
    if (-not (Test-Tool 'yt-dlp')) { return $false }
    # Older versions lack a safety option the program relies on.
    return [bool]((& yt-dlp --help | Out-String) -match '--no-remote-components')
}

function Test-FFmpeg { (Test-Tool 'ffmpeg') -and (Test-Tool 'ffprobe') }

function Install-Package($id, $also = @(), $options = @()) {
    if (-not (Test-Tool 'winget')) {
        Stop-Setup 'winget is missing. Install "App Installer" from the Microsoft Store, then run this again.'
    }
    # Remember what was not here before, so uninstalling never offers to remove your own tools.
    $new = @(@($id) + $also | Where-Object {
        & winget list --id $_ --exact --accept-source-agreements | Out-Null
        $LASTEXITCODE -ne 0
    })
    Write-Host "Installing $id"
    # This also updates a copy that is already there.
    & winget install --id $id --exact --source winget --accept-source-agreements --accept-package-agreements @options | Out-Host
    New-Item -ItemType Directory -Force -Path $dir | Out-Null
    foreach ($name in $new) {
        & winget list --id $name --exact --accept-source-agreements | Out-Null
        if ($LASTEXITCODE -eq 0) { Add-Content -LiteralPath (Join-Path $dir 'winget.txt') -Value $name }
    }
    Update-Path
}

# Copies the newest release from GitHub over the files in this folder.
function Get-Release {
    $ErrorActionPreference = 'Stop'
    $ProgressPreference = 'SilentlyContinue' # showing progress makes downloads very slow
    [Net.ServicePointManager]::SecurityProtocol = [Net.ServicePointManager]::SecurityProtocol -bor [Net.SecurityProtocolType]::Tls12
    $repo = 'adisnabawi/video-downloader'
    $tag = (Invoke-RestMethod -UseBasicParsing "https://api.github.com/repos/$repo/releases/latest").tag_name
    $have = (Get-Content -Raw -LiteralPath (Join-Path $PSScriptRoot 'extension/manifest.json') | ConvertFrom-Json).version
    if ($tag -eq "v$have") {
        Write-Host "Version $have is the newest version."
        return $false
    }
    Write-Host "Getting $tag from GitHub"
    $name = 'video-downloader-windows.zip'
    $tmp = Join-Path ([IO.Path]::GetTempPath()) "video-downloader-$tag"
    New-Item -ItemType Directory -Force -Path $tmp | Out-Null
    $zip = Join-Path $tmp $name
    $sums = Join-Path $tmp 'SHA256SUMS'
    Invoke-WebRequest -UseBasicParsing "https://github.com/$repo/releases/download/$tag/$name" -OutFile $zip
    Invoke-WebRequest -UseBasicParsing "https://github.com/$repo/releases/download/$tag/SHA256SUMS" -OutFile $sums
    $hash = (Get-FileHash -Algorithm SHA256 -LiteralPath $zip).Hash
    if (-not (Select-String -LiteralPath $sums -SimpleMatch "$hash  $name" -Quiet)) { throw 'The download is damaged.' }
    Expand-Archive -LiteralPath $zip -DestinationPath $tmp -Force
    Copy-Item -Path (Join-Path $tmp 'Video Downloader/*') -Destination $PSScriptRoot -Recurse -Force
    return $true
}

if ($Update -and -not $Fetched) {
    if (Test-Path -LiteralPath (Join-Path $PSScriptRoot '.git')) {
        Write-Host 'This folder was made with git clone, so run git pull to get new code.'
    } else {
        $new = $false
        try { $new = Get-Release } catch { Write-Host "Skipped the new version: $_" }
        if ($new) {
            # Continue with the new version of this file.
            & (Get-Process -Id $PID).Path -NoProfile -ExecutionPolicy Bypass -File $PSCommandPath -Update -Fetched
            exit $LASTEXITCODE
        }
    }
}

Update-Path
if (-not (Test-YtDlp)) { Install-Package 'yt-dlp.yt-dlp' @('yt-dlp.FFmpeg', 'DenoLand.Deno') }
if (-not (Test-FFmpeg)) { Install-Package 'yt-dlp.FFmpeg' }
if (-not (Test-YtDlp)) { Stop-Setup 'yt-dlp could not be installed, or an older copy is in the way. See the messages above.' }
if (-not (Test-FFmpeg)) { Stop-Setup 'ffmpeg could not be installed. See the messages above.' }

if ($Update) {
    foreach ($id in @('yt-dlp.yt-dlp', 'yt-dlp.FFmpeg')) {
        & winget list --id $id --exact --accept-source-agreements | Out-Null
        if ($LASTEXITCODE -eq 0) {
            Write-Host "Updating $id"
            # Also ends with an error when there is nothing newer, so that is not checked.
            & winget upgrade --id $id --exact --source winget --accept-source-agreements --accept-package-agreements | Out-Host
        }
    }
    Update-Path
}

$program = Join-Path $PSScriptRoot 'bin/video-downloader.exe'
$ready = Test-Path -LiteralPath $program
if (-not $ready -and -not (Test-Tool 'cargo')) {
    # This kind of Rust brings its own linker. The usual kind needs Visual Studio as well.
    Install-Package 'Rustlang.Rustup' @() @('--override', '-y --profile minimal --default-host x86_64-pc-windows-gnu')
    if (-not (Test-Tool 'cargo')) { Stop-Setup 'Rust could not be installed. Get it from https://rustup.rs, then run this again.' }
}

if (-not $ready) {
    Write-Host 'Building the helper program'
    $env:CARGO_TARGET_DIR = Join-Path $PSScriptRoot 'target'
    & cargo build --release --locked
    if ($LASTEXITCODE -ne 0 -and (Test-Tool 'rustup')) {
        Write-Host 'Trying again with a Rust that does not need Visual Studio'
        & rustup toolchain install $gnu --profile minimal
        & cargo "+$gnu" build --release --locked
    }
    if ($LASTEXITCODE -ne 0) { Stop-Setup 'The helper program could not be built. See the messages above.' }
    $program = Join-Path $PSScriptRoot 'target/release/video-downloader.exe'
}

& $program install
if ($LASTEXITCODE -ne 0) { Stop-Setup 'The installation did not finish. See the message above.' }

Write-Host ''
Write-Host 'Last step, in your browser:' -ForegroundColor Green
Write-Host '  1. Open chrome://extensions and turn on Developer mode'
Write-Host "  2. Click Load unpacked and choose: $(Join-Path $PSScriptRoot 'extension')"
Write-Host 'If the extension is already loaded, click its reload button there instead.'
exit 0
