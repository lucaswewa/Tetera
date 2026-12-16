# Keeps Tetera's camera attached to WSL (ADR-0045). The logon task that
# register-camera-attach-task.ps1 registers runs it, from a copy in %LOCALAPPDATA%\Tetera, as
# the repository is inside WSL and so not there while WSL is down.
#
# usbipd attaches only to a running WSL, and its loop (`--auto-attach`) runs inside WSL: it
# attaches the camera again when it is unplugged and plugged back into the same socket, and it
# ends when WSL stops. So this waits for the distribution to run, without starting it,
# attaches, and when the loop ends waits again. Its log is attach-camera.log beside it.
param(
    [string]$Distribution = "Ubuntu-24.04",
    [string]$HardwareId = "5453:ec0b"
)
$usbipd = Join-Path $env:ProgramFiles "usbipd-win\usbipd.exe"
$log = Join-Path $PSScriptRoot "attach-camera.log"
# wsl.exe lists in UTF-8 with this, not UTF-16.
$env:WSL_UTF8 = "1"

function Write-Log([string]$Line) {
    if ((Test-Path $log) -and (Get-Item $log).Length -gt 1MB) {
        Move-Item $log "$log.old" -Force
    }
    "$(Get-Date -Format s) $Line" | Add-Content $log -Encoding UTF8
}

while ($true) {
    while (@(wsl.exe --list --running --quiet) -notcontains $Distribution) {
        Start-Sleep -Seconds 2
    }
    Write-Log "$Distribution is running: attaching $HardwareId"
    # Without the camera plugged in, this ends at once, and the next try is 5 s later. usbipd
    # attaches to every WSL 2 distribution, and asks not to be given one. It writes its news to
    # stderr, which Windows PowerShell would wrap as errors, and in UTF-16: each line is logged
    # as text instead.
    & $usbipd attach --wsl --hardware-id $HardwareId --auto-attach 2>&1 |
        ForEach-Object { Write-Log "$_" }
    Write-Log "usbipd's loop ended ($LASTEXITCODE)"
    Start-Sleep -Seconds 5
}
