# Shortcut for: ant sync.mjs [--agent <name>] [--dry-run] [--no-backup]
param(
    [string]$Agent,
    [switch]$DryRun,
    [switch]$NoBackup
)

$Ant = Join-Path $env:USERPROFILE ".ant\bin\ant.exe"
if (-not (Test-Path $Ant)) { $Ant = "ant" }

$SyncArgs = @((Join-Path $PSScriptRoot "sync.mjs"))
if ($Agent) { $SyncArgs += @("--agent", $Agent) }
if ($DryRun) { $SyncArgs += "--dry-run" }
if ($NoBackup) { $SyncArgs += "--no-backup" }

& $Ant @SyncArgs
exit $LASTEXITCODE
