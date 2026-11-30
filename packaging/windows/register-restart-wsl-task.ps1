# Registers the Windows task that restarts WSL for Tetera's `power` Thing (ADR-0024): it
# shuts WSL down, then starts the distribution again, and with it Tetera's service. Tetera
# runs it with `schtasks.exe /Run /TN "Tetera restart WSL"`, through WSL's interop, as WSL
# can't restart itself from inside. Run it in PowerShell as the Windows user who runs WSL:
#
#   powershell -ExecutionPolicy Bypass -File register-restart-wsl-task.ps1
#
# `Unregister-ScheduledTask -TaskName "Tetera restart WSL"` removes it. See README.md beside
# this file.
param(
    [string]$Distribution = "Ubuntu-24.04",
    [string]$TaskName = "Tetera restart WSL"
)
$ErrorActionPreference = "Stop"

# A task's actions run one after the other, each waiting for the one before.
$stop = New-ScheduledTaskAction -Execute "wsl.exe" -Argument "--shutdown"
$start = New-ScheduledTaskAction -Execute "wsl.exe" -Argument "-d $Distribution --exec /bin/true"
$settings = New-ScheduledTaskSettingsSet -AllowStartIfOnBatteries -DontStopIfGoingOnBatteries `
    -ExecutionTimeLimit (New-TimeSpan -Minutes 2) -MultipleInstances IgnoreNew
Register-ScheduledTask -TaskName $TaskName -Action $stop, $start -Settings $settings `
    -Description "Restarts WSL ($Distribution), and with it Tetera's service: run by Tetera's power Thing" `
    -Force | Out-Null
Write-Output "Registered the task `"$TaskName`": it restarts $Distribution."
