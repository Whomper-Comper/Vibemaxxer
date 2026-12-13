param(
    [string]$ShortcutName = "Discord-Antigravity Bot.lnk"
)

$ErrorActionPreference = "Stop"

$RepoRoot = $PSScriptRoot
$Launcher = Join-Path $RepoRoot "Start-Discord-Bot.cmd"
if (-not (Test-Path $Launcher)) {
    throw "Missing launcher: $Launcher"
}

$Desktop = [Environment]::GetFolderPath("Desktop")
$ShortcutPath = Join-Path $Desktop $ShortcutName

$Shell = New-Object -ComObject WScript.Shell
$Shortcut = $Shell.CreateShortcut($ShortcutPath)
$Shortcut.TargetPath = $Launcher
$Shortcut.WorkingDirectory = $RepoRoot
$Shortcut.Description = "Start Discord-Antigravity-MCP Bot and Web UI"
$Shortcut.IconLocation = "$env:SystemRoot\System32\SHELL32.dll,21"
$Shortcut.Save()

Write-Output "Created Desktop shortcut: $ShortcutPath -> $Launcher"
