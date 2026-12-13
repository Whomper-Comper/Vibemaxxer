param(
    [switch]$DryRun,
    [switch]$NoBackup
)

$ErrorActionPreference = "Stop"

$RepoRoot   = Split-Path -Parent $PSScriptRoot
$GeminiRoot = Join-Path $env:USERPROFILE ".gemini"
$ConfigRoot = Join-Path $GeminiRoot "config"
$SkillsDest = Join-Path $ConfigRoot "skills"
$HooksDest  = Join-Path $ConfigRoot "hooks"
$BackupDir  = Join-Path $GeminiRoot (".backups\" + (Get-Date -Format "yyyyMMdd-HHmmss"))

$SourceRules = Join-Path $RepoRoot "rules\AGENTS.md"
$SourceSkills = Join-Path $RepoRoot "skills"
$SourceHooksJson = Join-Path $RepoRoot "hooks\hooks.json"
$SourceHookScript = Join-Path $RepoRoot "hooks\safety-guard.mjs"
$SourceLongWorkHook = Join-Path $RepoRoot "hooks\long-work-ping.mjs"

$TargetRules = Join-Path $GeminiRoot "AGENTS.md"
$TargetHooksJson = Join-Path $ConfigRoot "hooks.json"
$TargetHookScript = Join-Path $HooksDest "safety-guard.mjs"
$TargetLongWorkHook = Join-Path $HooksDest "long-work-ping.mjs"

function Backup-IfExists {
    param([string]$Path, [string]$Label)
    if ($NoBackup -or $DryRun -or -not (Test-Path $Path)) { return }
    if (-not (Test-Path $BackupDir)) {
        New-Item -ItemType Directory -Path $BackupDir -Force | Out-Null
    }
    $dest = Join-Path $BackupDir $Label
    $destParent = Split-Path -Parent $dest
    if (-not (Test-Path $destParent)) {
        New-Item -ItemType Directory -Path $destParent -Force | Out-Null
    }
    Copy-Item -Path $Path -Destination $dest -Recurse -Force
}

# Validate source files exist
foreach ($req in @($SourceRules, $SourceSkills, $SourceHooksJson, $SourceHookScript, $SourceLongWorkHook)) {
    if (-not (Test-Path $req)) {
        throw "Missing required source path: $req"
    }
}

$rulesBytes = (Get-Item $SourceRules).Length
if ($rulesBytes -ge 24000) {
    Write-Warning "rules\AGENTS.md is $rulesBytes bytes (Antigravity per-file cap is 24,000 bytes)."
}

Write-Output "Sync source : $RepoRoot"
Write-Output "Sync target : $GeminiRoot"
Write-Output "AGENTS.md   : $rulesBytes / 24000 bytes"
if ($DryRun) { Write-Output "[DRY RUN] No files will be modified." }

# 1. Sync global AGENTS.md
if ($DryRun) {
    Write-Output "[DRY RUN] Would copy $SourceRules -> $TargetRules"
} else {
    Backup-IfExists -Path $TargetRules -Label "AGENTS.md"
    Copy-Item -Path $SourceRules -Destination $TargetRules -Force
    Write-Output "Synced rules  -> $TargetRules"
}

# 2. Sync skills (sync each skill folder managed by this repo)
$skillDirs = Get-ChildItem -Path $SourceSkills -Directory
foreach ($skill in $skillDirs) {
    $destSkillDir = Join-Path $SkillsDest $skill.Name
    if ($DryRun) {
        Write-Output "[DRY RUN] Would sync skill '$($skill.Name)' -> $destSkillDir"
    } else {
        if (-not (Test-Path $SkillsDest)) {
            New-Item -ItemType Directory -Path $SkillsDest -Force | Out-Null
        }
        if (Test-Path $destSkillDir) {
            Backup-IfExists -Path $destSkillDir -Label ("skills\" + $skill.Name)
            Remove-Item -Path $destSkillDir -Recurse -Force
        }
        Copy-Item -Path $skill.FullName -Destination $destSkillDir -Recurse -Force
        Write-Output "Synced skill  -> $destSkillDir"
    }
}

# 3. Sync hooks.json and safety-guard.mjs
if ($DryRun) {
    Write-Output "[DRY RUN] Would copy $SourceHooksJson -> $TargetHooksJson"
    Write-Output "[DRY RUN] Would copy $SourceHookScript -> $TargetHookScript"
} else {
    if (-not (Test-Path $HooksDest)) {
        New-Item -ItemType Directory -Path $HooksDest -Force | Out-Null
    }
    Backup-IfExists -Path $TargetHooksJson -Label "hooks.json"
    Backup-IfExists -Path $TargetHookScript -Label "hooks\safety-guard.mjs"
    Backup-IfExists -Path $TargetLongWorkHook -Label "hooks\long-work-ping.mjs"
    Copy-Item -Path $SourceHooksJson -Destination $TargetHooksJson -Force
    Copy-Item -Path $SourceHookScript -Destination $TargetHookScript -Force
    Copy-Item -Path $SourceLongWorkHook -Destination $TargetLongWorkHook -Force
    Write-Output "Synced hooks  -> $TargetHooksJson"
    Write-Output "Synced guard  -> $TargetHookScript"
    Write-Output "Synced ping   -> $TargetLongWorkHook"
}

if (-not $DryRun -and (Test-Path $BackupDir)) {
    Write-Output "Backup saved  -> $BackupDir"
}
Write-Output "Sync complete."
