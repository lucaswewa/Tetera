# Registers the Windows task that keeps Tetera's camera attached to WSL (ADR-0045): at logon it
# runs attach-camera.ps1, which attaches the camera whenever the distribution runs, and again
# after it is unplugged and plugged back in. Run it in PowerShell as the Windows user who runs
# WSL, from this folder:
#
#   powershell -ExecutionPolicy Bypass -File register-camera-attach-task.ps1
#
# It copies attach-camera.ps1 to %LOCALAPPDATA%\Tetera, registers the task and starts it.
# `Unregister-ScheduledTask -TaskName "Tetera attach camera"` removes it. See README.md beside
# this file.
param(
    [string]$Distribution = "Ubuntu-24.04",
    [string]$HardwareId = "5453:ec0b",
    [string]$TaskName = "Tetera attach camera"
)
$ErrorActionPreference = "Stop"

$usbipd = Join-Path $env:ProgramFiles "usbipd-win\usbipd.exe"
if (-not (Test-Path $usbipd)) {
    throw "usbipd-win isn't installed: as an administrator, winget install --exact dorssel.usbipd-win"
}
# The camera must be shared once, by an administrator, before it can be attached.
$listed = & $usbipd list | Select-String -SimpleMatch $HardwareId
if ($listed -and ($listed -match "Not shared")) {
    throw "The camera isn't shared: as an administrator, usbipd bind --hardware-id $HardwareId"
}
if (-not $listed) {
    Write-Warning "The camera ($HardwareId) isn't plugged in: the task attaches it once it is."
}

# Registered before, its script is replaced: stop it first. usbipd's loop inside WSL outlives
# it, until WSL stops; the README says how to end it sooner.
if (Get-ScheduledTask -TaskName $TaskName -ErrorAction SilentlyContinue) {
    Stop-ScheduledTask -TaskName $TaskName
}

$folder = Join-Path $env:LOCALAPPDATA "Tetera"
New-Item -ItemType Directory -Force -Path $folder | Out-Null
$script = Join-Path $folder "attach-camera.ps1"
Copy-Item (Join-Path $PSScriptRoot "attach-camera.ps1") $script -Force

$arguments = "-NoProfile -WindowStyle Hidden -ExecutionPolicy Bypass -File `"$script`" " +
    "-Distribution $Distribution -HardwareId $HardwareId"
$action = New-ScheduledTaskAction -Execute "powershell.exe" -Argument $arguments
$trigger = New-ScheduledTaskTrigger -AtLogOn -User $env:USERNAME
# It runs as long as the logon lasts; Windows' default would stop it after three days.
$settings = New-ScheduledTaskSettingsSet -AllowStartIfOnBatteries -DontStopIfGoingOnBatteries `
    -ExecutionTimeLimit ([TimeSpan]::Zero) -MultipleInstances IgnoreNew `
    -RestartCount 3 -RestartInterval (New-TimeSpan -Minutes 1)
Register-ScheduledTask -TaskName $TaskName -Action $action -Trigger $trigger -Settings $settings `
    -Description "Keeps the camera ($HardwareId) attached to WSL ($Distribution) for Tetera" `
    -Force | Out-Null
Start-ScheduledTask -TaskName $TaskName
Write-Output "Registered and started the task `"$TaskName`": its log is $folder\attach-camera.log."
