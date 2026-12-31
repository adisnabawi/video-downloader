# Installs what is missing, builds the helper program and connects it to your browsers.
# Double-click install.cmd to run it. Safe to run again, to update or repair the setup.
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

Update-Path
if (-not (Test-YtDlp)) { Install-Package 'yt-dlp.yt-dlp' @('yt-dlp.FFmpeg', 'DenoLand.Deno') }
if (-not (Test-FFmpeg)) { Install-Package 'yt-dlp.FFmpeg' }
if (-not (Test-YtDlp)) { Stop-Setup 'yt-dlp could not be installed, or an older copy is in the way. See the messages above.' }
if (-not (Test-FFmpeg)) { Stop-Setup 'ffmpeg could not be installed. See the messages above.' }

if (-not (Test-Tool 'cargo')) {
    # This kind of Rust brings its own linker. The usual kind needs Visual Studio as well.
    Install-Package 'Rustlang.Rustup' @() @('--override', '-y --profile minimal --default-host x86_64-pc-windows-gnu')
    if (-not (Test-Tool 'cargo')) { Stop-Setup 'Rust could not be installed. Get it from https://rustup.rs, then run this again.' }
}

Write-Host 'Building the helper program'
$env:CARGO_TARGET_DIR = Join-Path $PSScriptRoot 'target'
& cargo build --release --locked
if ($LASTEXITCODE -ne 0 -and (Test-Tool 'rustup')) {
    Write-Host 'Trying again with a Rust that does not need Visual Studio'
    & rustup toolchain install $gnu --profile minimal
    & cargo "+$gnu" build --release --locked
}
if ($LASTEXITCODE -ne 0) { Stop-Setup 'The helper program could not be built. See the messages above.' }

& (Join-Path $PSScriptRoot 'target\release\video-downloader.exe') install
if ($LASTEXITCODE -ne 0) { Stop-Setup 'The installation did not finish. See the message above.' }

Write-Host ''
Write-Host 'Last step, in your browser:' -ForegroundColor Green
Write-Host '  1. Open chrome://extensions and turn on Developer mode'
Write-Host "  2. Click Load unpacked and choose: $(Join-Path $PSScriptRoot 'extension')"
Write-Host 'If the extension is already loaded, click its reload button there instead.'
exit 0
