# Removes the helper program and disconnects it from your browsers.
# Double-click uninstall.cmd to run it.
$dir = Join-Path $env:LOCALAPPDATA 'Video Downloader'
$program = Join-Path $dir 'video-downloader.exe'
$list = Join-Path $dir 'winget.txt'

$tools = @()
if (Test-Path -LiteralPath $list) { $tools = @(Get-Content -LiteralPath $list | Sort-Object -Unique) }

if (Test-Path -LiteralPath $program) {
    & $program uninstall
} else {
    Write-Host 'The helper program is not installed.'
}

if ($tools.Count -gt 0) {
    Write-Host ''
    Write-Host "Setup also installed these tools: $($tools -join ', ')"
    $answer = Read-Host 'Remove them too? Keep them if you use them for anything else. (y/N)'
    if ($answer -eq 'y') {
        foreach ($id in $tools) {
            & winget uninstall --id $id --exact | Out-Host
            if ($LASTEXITCODE -ne 0) { Write-Host "Kept $id." }
        }
    }
}

foreach ($folder in @($dir, (Join-Path $PSScriptRoot 'target'))) {
    if (Test-Path -LiteralPath $folder) {
        Remove-Item -LiteralPath $folder -Recurse -Force -ErrorAction SilentlyContinue
        if (Test-Path -LiteralPath $folder) {
            Write-Host "Couldn't delete $folder. Close your browser, then run this again." -ForegroundColor Red
            exit 1
        }
    }
}
exit 0
