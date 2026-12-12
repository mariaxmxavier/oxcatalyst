#requires -Version 7.0
<#
.SYNOPSIS
  Deploy OxCatalyst skills globally for Claude Code and Codex through directory symlinks.

.DESCRIPTION
  oxcatalyst install   [--force] [--verbose] [--dry-run]   link every skill; add scripts/ to the user PATH
  oxcatalyst sync      [--force] [--verbose] [--dry-run]   same links, without touching PATH
  oxcatalyst uninstall [--verbose] [--dry-run]             remove every managed link
  oxcatalyst status                                        report drift; exit 1 when out of sync
  oxcatalyst update    [--verbose]                         refresh upstream skills (skills-lock.json)

  A managed entry is a symlink whose target lies inside this repository. Unmanaged entries are never
  touched, except with --force, which first erases the global skills, agents and hooks folders of
  Claude Code (~/.claude) and Codex (~/.codex, ~/.agents/skills). Codex's own ~/.codex/skills/.system
  is kept. Inspired by mattpocock/skills scripts/link-skills.sh (MIT).
#>
$ErrorActionPreference = 'Stop'
$Root = (Resolve-Path (Join-Path $PSScriptRoot '..')).Path
$SkillsRoot = Join-Path $Root 'harnesses'
$UserHome = [Environment]::GetFolderPath('UserProfile')

# Provider -> skill sources (shared first, then provider-specific) and global discovery directory.
$Providers = [ordered]@{
    claude = @{
        Sources = @('shared/skills', 'claude/skills')
        Target  = Join-Path $UserHome '.claude/skills'
        Homes   = @(Join-Path $UserHome '.claude')
        Erase   = @('.claude/skills', '.claude/agents', '.claude/hooks')
    }
    codex  = @{
        Sources = @('shared/skills', 'codex/skills')
        Target  = Join-Path $UserHome '.agents/skills'
        Homes   = @((Join-Path $UserHome '.codex'), (Join-Path $UserHome '.agents'))
        Erase   = @('.agents/skills', '.codex/skills', '.codex/agents', '.codex/hooks')
    }
}

$Command = if ($args.Count) { [string]$args[0] } else { 'help' }
$Flags = @($args | Select-Object -Skip 1)
foreach ($f in $Flags) {
    if ($f -notin '--force', '--verbose', '--dry-run', '-f', '-v', '-n') { throw "unknown option '$f'" }
}
$Force = $Flags -match '^(--force|-f)$'
$Verbose = $Flags -match '^(--verbose|-v)$'
$DryRun = $Flags -match '^(--dry-run|-n)$'

function Write-Step([string]$Message) {
    if ($Verbose -or $DryRun) { Write-Host ($(if ($DryRun) { "[dry-run] $Message" } else { $Message })) }
}

function Test-Managed([IO.FileSystemInfo]$Item) {
    if (-not $Item.LinkType) { return $false }
    $target = [string]$Item.Target
    $target.StartsWith($Root, [StringComparison]::OrdinalIgnoreCase)
}

function Remove-Entry([string]$Path) {
    $item = Get-Item -LiteralPath $Path -Force
    Write-Step "remove $Path$(if ($item.LinkType) { " -> $($item.Target)" })"
    if ($DryRun) { return }
    if ($item.LinkType) { $item.Delete() }   # deletes the link only, never its target
    else { Remove-Item -LiteralPath $Path -Recurse -Force }
}

# Recursively discover skills (folders holding SKILL.md) and validate unique identifiers.
function Get-Skills([string]$Provider) {
    $skills = [ordered]@{}
    foreach ($rel in $Providers[$Provider].Sources) {
        $dir = Join-Path $SkillsRoot $rel
        if (-not (Test-Path $dir)) { continue }
        Get-ChildItem $dir -Recurse -File -Filter SKILL.md | Sort-Object FullName | ForEach-Object {
            $folder = $_.Directory
            $name = (Select-String -LiteralPath $_.FullName -Pattern '^name:\s*(.+?)\s*$' |
                Select-Object -First 1).Matches.Groups[1].Value.Trim('"', "'")
            if ($name -ne $folder.Name) { throw "$($_.FullName): name '$name' must equal folder '$($folder.Name)'" }
            if ($skills.Contains($name)) { throw "duplicate skill '$name': $($skills[$name]) and $($folder.FullName)" }
            $skills[$name] = $folder.FullName
        }
    }
    $skills
}

function Clear-Provider([string]$Provider) {
    foreach ($rel in $Providers[$Provider].Erase) {
        $dir = Join-Path $UserHome $rel
        if (-not (Test-Path -LiteralPath $dir)) { continue }
        if ($rel -ne '.codex/skills') { Remove-Entry $dir; continue }
        Get-ChildItem -LiteralPath $dir -Force | Where-Object Name -ne '.system' |
            ForEach-Object { Remove-Entry $_.FullName }
    }
}

# Remove managed links that are stale or dangling (top of each provider home and its skills folder).
function Remove-Stale([string]$Provider, $Desired) {
    $target = $Providers[$Provider].Target
    $dirs = @($Providers[$Provider].Homes) + $target | Where-Object { Test-Path -LiteralPath $_ }
    foreach ($item in Get-ChildItem -LiteralPath $dirs -Force) {
        if (-not (Test-Managed $item)) { continue }
        $want = if ((Split-Path $item.FullName) -eq $target) { $Desired[$item.Name] }
        if ($want -and $want -eq [string]$item.Target) { continue }
        Remove-Entry $item.FullName
    }
}

function Sync-Provider([string]$Provider) {
    $p = $Providers[$Provider]
    $skills = Get-Skills $Provider
    if ($Force) { Clear-Provider $Provider }
    Remove-Stale $Provider $skills
    if (-not (Test-Path -LiteralPath $p.Target)) {
        Write-Step "create $($p.Target)"
        if (-not $DryRun) { New-Item -ItemType Directory -Force $p.Target | Out-Null }
    }
    foreach ($name in $skills.Keys) {
        $link = Join-Path $p.Target $name
        $existing = Get-Item -LiteralPath $link -Force -ErrorAction SilentlyContinue
        if ($existing -and $existing.LinkType -and [string]$existing.Target -eq $skills[$name]) {
            Write-Step "ok     $link"; continue
        }
        if ($existing) { Write-Warning "skip ${link}: unmanaged entry exists (use --force)"; continue }
        Write-Step "link   $link -> $($skills[$name])"
        if (-not $DryRun) { New-Item -ItemType SymbolicLink -Path $link -Target $skills[$name] | Out-Null }
    }
    Write-Host "$Provider`: $($skills.Count) skills -> $($p.Target)"
}

function Get-Drift([string]$Provider) {
    $p = $Providers[$Provider]
    $skills = Get-Skills $Provider
    foreach ($name in $skills.Keys) {
        $item = Get-Item -LiteralPath (Join-Path $p.Target $name) -Force -ErrorAction SilentlyContinue
        if (-not $item -or [string]$item.Target -ne $skills[$name]) { "missing $Provider/$name" }
    }
    $dirs = @($p.Homes) + $p.Target | Where-Object { Test-Path -LiteralPath $_ }
    Get-ChildItem -LiteralPath $dirs -Force | Where-Object { Test-Managed $_ } |
        Where-Object { (Split-Path $_.FullName) -ne $p.Target -or -not $skills.Contains($_.Name) } |
        ForEach-Object { "stale   $($_.FullName)" }
}

function Add-UserPath {
    $bin = Join-Path $Root 'scripts'
    $path = [Environment]::GetEnvironmentVariable('Path', 'User')
    if (($path -split ';') -contains $bin) { return }
    Write-Step "add $bin to user PATH"
    if (-not $DryRun) { [Environment]::SetEnvironmentVariable('Path', "$path;$bin".TrimStart(';'), 'User') }
}

# Refresh upstream skills into their domain folders, as recorded by skills-lock.json.
function Update-Upstream {
    $lockPath = Join-Path $Root 'skills-lock.json'
    $old = (Get-Content $lockPath -Raw | ConvertFrom-Json).skills
    $tmp = Join-Path ([IO.Path]::GetTempPath()) "oxcatalyst-$([guid]::NewGuid())"
    New-Item -ItemType Directory $tmp | Out-Null
    try {
        Push-Location $tmp
        npx -y skills@latest add mattpocock/skills --skill '*' -a codex --copy -y
        if ($LASTEXITCODE) { throw "npx skills failed ($LASTEXITCODE)" }
        Pop-Location
        $new = (Get-Content (Join-Path $tmp 'skills-lock.json') -Raw | ConvertFrom-Json).skills
        $dest = Join-Path $SkillsRoot 'shared/skills'
        foreach ($s in $old.PSObject.Properties) {
            $dir = Join-Path $dest "$($s.Value.skillPath.Split('/')[1])/$($s.Name)"
            if (Test-Path $dir) { Write-Step "remove $dir"; Remove-Item $dir -Recurse -Force }
        }
        foreach ($s in $new.PSObject.Properties) {
            $domain = Join-Path $dest $s.Value.skillPath.Split('/')[1]
            New-Item -ItemType Directory -Force $domain | Out-Null
            Write-Step "add    $domain\$($s.Name)"
            Move-Item (Join-Path $tmp ".agents/skills/$($s.Name)") $domain
        }
        Copy-Item (Join-Path $tmp 'skills-lock.json') $lockPath -Force
    }
    finally {
        if ((Get-Location).Path -eq $tmp) { Pop-Location }
        Remove-Item $tmp -Recurse -Force -ErrorAction SilentlyContinue
    }
}

switch ($Command) {
    'install' { Add-UserPath; foreach ($k in $Providers.Keys) { Sync-Provider $k } }
    'sync' { foreach ($k in $Providers.Keys) { Sync-Provider $k } }
    'uninstall' { foreach ($k in $Providers.Keys) { Remove-Stale $k @{} } }
    'status' {
        $drift = foreach ($k in $Providers.Keys) { Get-Drift $k }
        if ($drift) { $drift; exit 1 }
        Write-Host 'in sync'
    }
    'update' { Update-Upstream }
    { $_ -in 'help', '-h', '--help' } { Get-Help $PSCommandPath -Detailed | Out-String | Write-Host }
    default { [Console]::Error.WriteLine("oxcatalyst: unknown command '$Command' (try --help)"); exit 2 }
}
