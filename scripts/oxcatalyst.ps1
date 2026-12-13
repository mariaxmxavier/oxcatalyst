#requires -Version 7.0
<#
.SYNOPSIS
  Deploy OxCatalyst skills, agents and hooks globally for Claude Code and Codex through directory symlinks.

.DESCRIPTION
  oxcatalyst install   [--force] [--verbose] [--dry-run]   link every skill; add scripts/ to the user PATH;
                                                          run Oxide install and point Claude Code and Codex
                                                          at its bash (OXIDE_REPO or ..\oxide, needs cargo)
  oxcatalyst sync      [--force] [--verbose] [--dry-run]   same links, without touching PATH or Oxide
  oxcatalyst uninstall [--verbose] [--dry-run]             remove every managed link
  oxcatalyst status                                        report link and Oxide drift; exit 1 when out of sync
  oxcatalyst update    [--verbose]                         refresh upstream skills (skills-lock.json)

  A managed entry is a symlink whose target lies inside this repository. Unmanaged entries are never
  touched, except with --force, which first erases the global skills, agents and hooks folders of
  Claude Code (~/.claude) and Codex (~/.codex, ~/.agents/skills). Codex's own ~/.codex/skills/.system
  is kept. Inspired by mattpocock/skills scripts/link-skills.sh (MIT).

  Oxide (~/.oxide) owns the bash shell, its PATH entries and the Claude Code and Codex shell settings
  (CLAUDE_CODE_GIT_BASH_PATH, Codex [windows] shell_path); its RTK and Bash rewrite hooks are installed
  by Oxide, not by inventory.yaml.
#>
$ErrorActionPreference = 'Stop'
$Root = (Resolve-Path (Join-Path $PSScriptRoot '..')).Path
$SkillsRoot = Join-Path $Root 'harnesses'
$UserHome = [Environment]::GetFolderPath('UserProfile')
$OxideHome = Join-Path $UserHome '.oxide'
$OxideBin = Join-Path $OxideHome 'bin'
$OxideShell = Join-Path $OxideBin 'oxide-shell.exe'
$CodexHome = if ($env:CODEX_HOME) { $env:CODEX_HOME } else { Join-Path $UserHome '.codex' }

# Provider -> skill sources (shared first, then provider-specific) and global discovery directory.
$Providers = [ordered]@{
    claude = @{
        Sources = @('shared/skills', 'claude/skills')
        Target  = Join-Path $UserHome '.claude/skills'
        Homes   = @(Join-Path $UserHome '.claude')
        Erase   = @('.claude/skills', '.claude/agents', '.claude/hooks')
        Folders = [ordered]@{ '.claude/agents' = 'claude/agents'; '.claude/hooks' = 'shared/hooks' }
    }
    codex  = @{
        Sources = @('shared/skills', 'codex/skills')
        Target  = Join-Path $UserHome '.agents/skills'
        Homes   = @((Join-Path $UserHome '.codex'), (Join-Path $UserHome '.agents'))
        Erase   = @('.agents/skills', '.codex/skills', '.codex/agents', '.codex/hooks')
        Folders = [ordered]@{ '.codex/agents' = 'codex/agents'; '.codex/hooks' = 'shared/hooks' }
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

# Every managed link of a provider: link path -> repository target (skills, then agents/hooks folders).
function Get-Links([string]$Provider) {
    $p = $Providers[$Provider]
    $links = [ordered]@{}
    $skills = Get-Skills $Provider
    foreach ($name in $skills.Keys) { $links[(Join-Path $p.Target $name)] = $skills[$name] }
    foreach ($rel in $p.Folders.Keys) {
        $src = Join-Path $SkillsRoot $p.Folders[$rel]
        if (Test-Path $src) { $links[(Join-Path $UserHome $rel)] = (Resolve-Path $src).Path }
    }
    $links
}

# Managed links (top of each provider home and its skills folder) that are stale or dangling.
function Get-Stale([string]$Provider, $Links) {
    $dirs = @($Providers[$Provider].Homes) + $Providers[$Provider].Target | Where-Object { Test-Path -LiteralPath $_ }
    Get-ChildItem -LiteralPath $dirs -Force | Where-Object { Test-Managed $_ } |
        Where-Object { $Links[$_.FullName] -ne [string]$_.Target }
}

function Sync-Provider([string]$Provider) {
    $p = $Providers[$Provider]
    $links = Get-Links $Provider
    if ($Force) { Clear-Provider $Provider }
    Get-Stale $Provider $links | ForEach-Object { Remove-Entry $_.FullName }
    foreach ($link in $links.Keys) {
        $target = $links[$link]
        $existing = Get-Item -LiteralPath $link -Force -ErrorAction SilentlyContinue
        if ($existing -and $existing.LinkType -and [string]$existing.Target -eq $target) {
            Write-Step "ok     $link"; continue
        }
        if ($existing) { Write-Warning "skip ${link}: unmanaged entry exists (use --force)"; continue }
        $parent = Split-Path $link
        if (-not (Test-Path -LiteralPath $parent)) {
            Write-Step "create $parent"
            if (-not $DryRun) { New-Item -ItemType Directory -Force $parent | Out-Null }
        }
        Write-Step "link   $link -> $target"
        if (-not $DryRun) { New-Item -ItemType SymbolicLink -Path $link -Target $target | Out-Null }
    }
    Write-Host "$Provider`: $($links.Count) links ($($p.Target), agents, hooks)"
}

function Get-Drift([string]$Provider) {
    $links = Get-Links $Provider
    foreach ($link in $links.Keys) {
        $item = Get-Item -LiteralPath $link -Force -ErrorAction SilentlyContinue
        if (-not $item -or [string]$item.Target -ne $links[$link]) { "missing $link" }
    }
    Get-Stale $Provider $links | ForEach-Object { "stale   $($_.FullName)" }
}

function Add-UserPath([string[]]$Dirs) {
    $path = [Environment]::GetEnvironmentVariable('Path', 'User')
    $entries = @($path -split ';' | Where-Object { $_ })
    $added = @($Dirs | Where-Object { $entries -notcontains $_ })
    foreach ($dir in $added) { Write-Step "add $dir to user PATH" }
    if ($added.Count -and -not $DryRun) {
        [Environment]::SetEnvironmentVariable('Path', (@($entries + $added) -join ';'), 'User')
    }
}

# Oxide is built from its own repository (OXIDE_REPO, else the sibling ..\oxide); oxcatalyst only drives it.
function Get-OxideRepo {
    $repo = if ($env:OXIDE_REPO) { $env:OXIDE_REPO } else { Join-Path $Root '..\oxide' }
    if (-not (Test-Path -LiteralPath (Join-Path $repo 'Cargo.toml'))) {
        throw "oxide repository not found at '$repo' (set OXIDE_REPO to its path)"
    }
    (Resolve-Path -LiteralPath $repo).Path
}

function Invoke-OxideInstall([string]$Repo) {
    $manifest = Join-Path $Repo 'Cargo.toml'
    $cargoArgs = @('run', '--manifest-path', $manifest, '--release', '--locked', '-p', 'oxide', '--', 'install')
    if ($Force) { $cargoArgs += '--force' }
    if ($DryRun) { $cargoArgs += '--dry-run' }
    if ($Verbose) { $cargoArgs += '--verbose' }
    Write-Step "oxide  cargo $($cargoArgs -join ' ')"
    Push-Location $Repo
    try {
        & cargo @cargoArgs
        $oxideExitCode = $LASTEXITCODE
    }
    finally { Pop-Location }
    if ($oxideExitCode) { throw "oxide install failed ($oxideExitCode)" }
}

# Build the native lifecycle and notify adapters and place them in the shared hooks folder. The
# Claude and Codex hook-directory symlinks then resolve these files without a runtime Node install.
function Install-HookBinaries {
    $manifest = Join-Path $Root 'harnesses/shared/hooks-rs/Cargo.toml'
    $buildArgs = @('build', '--manifest-path', $manifest, '--release', '--bins')
    Write-Step "hooks  cargo $($buildArgs -join ' ')"
    & cargo @buildArgs
    if ($LASTEXITCODE) { throw "Rust hook build failed ($LASTEXITCODE)" }
    $source = Join-Path $Root 'harnesses/shared/hooks-rs/target/release'
    $destination = Join-Path $SkillsRoot 'shared/hooks'
    foreach ($name in @('hook', 'notify-codex')) {
        $binary = Join-Path $source "$name.exe"
        if (-not (Test-Path -LiteralPath $binary)) { throw "Rust hook binary was not built: $binary" }
        $target = Join-Path $destination "oxcatalyst-$name.exe"
        Write-Step "hooks  install $target"
        if (-not $DryRun) { Copy-Item -LiteralPath $binary -Destination $target -Force }
    }
}

# Bin folder of the active Oxide release (install.json active.id), or nothing before Oxide is installed.
function Get-OxideActiveBin {
    $manifest = Join-Path $OxideHome 'install.json'
    if (-not (Test-Path -LiteralPath $manifest)) { return }
    $id = (Get-Content -LiteralPath $manifest -Raw | ConvertFrom-Json).active.id
    if ($id) { Join-Path $OxideHome "releases\$id\bin" }
}

# Value of [windows] shell_path in the Codex config.toml, or nothing when absent.
function Get-CodexShellPath {
    $file = Join-Path $CodexHome 'config.toml'
    if (-not (Test-Path -LiteralPath $file)) { return }
    $inWindows = $false
    foreach ($line in Get-Content -LiteralPath $file) {
        if ($line -match '^\s*\[') { $inWindows = $line -match '^\s*\[windows\]\s*$'; continue }
        if ($inWindows -and $line -match '^\s*shell_path\s*=\s*(?:''([^'']*)''|"((?:[^"\\]|\\.)*)")\s*$') {
            # Literal strings ('...') are verbatim; basic strings ("...") unescape \\ and \".
            if ($Matches[1]) { return $Matches[1] }
            return $Matches[2] -replace '\\(["\\])', '$1'
        }
    }
}

function Invoke-OxideConfigure([string]$Agent, [string]$Bash) {
    $cmd = @('configure', $Agent, '--shell', $Bash)
    if ($Agent -eq 'codex') { $cmd += @('--codex-home', $CodexHome) }
    if ($DryRun) { $cmd += '--dry-run' }
    Write-Step "oxide  oxide-shell $($cmd -join ' ')"
    $out = & $OxideShell @cmd
    if ($LASTEXITCODE) { throw "oxide-shell configure $Agent failed ($LASTEXITCODE): $($out -join ' ')" }
    if ($Verbose) { Write-Host ($out -join ' ') }
}

# Put Oxide's bin folders on PATH and point Claude Code and Codex at the active release's bash.exe.
function Set-OxidePaths {
    $bin = Get-OxideActiveBin
    if (-not $bin) {
        if ($DryRun) { Write-Step 'oxide  no install.json yet; shell paths are set on a real install'; return }
        throw "oxide install.json has no active release ($OxideHome\install.json)"
    }
    $bash = Join-Path $bin 'bash.exe'
    # The active release and pinned RTK directory are owned by Oxide's environment step. The
    # stable oxide-shell path is invoked directly by hooks and must not be re-added here.
    Add-UserPath @($bin)
    if ([Environment]::GetEnvironmentVariable('CLAUDE_CODE_GIT_BASH_PATH', 'User') -ine $bash) {
        Invoke-OxideConfigure 'claude' $bash
    }
    if ((Get-CodexShellPath) -ine $bash) { Invoke-OxideConfigure 'codex' $bash }
}

function Get-OxideDrift {
    $bin = Get-OxideActiveBin
    if (-not $bin) { "missing  $OxideHome\install.json (run install)" }
    else {
        $bash = Join-Path $bin 'bash.exe'
        $claudeBash = [Environment]::GetEnvironmentVariable('CLAUDE_CODE_GIT_BASH_PATH', 'User')
        if (-not $claudeBash) { "missing  CLAUDE_CODE_GIT_BASH_PATH (expected $bash)" }
        elseif ($claudeBash -ine $bash) { "mismatch CLAUDE_CODE_GIT_BASH_PATH = $claudeBash (expected $bash)" }
        $codexBash = Get-CodexShellPath
        if (-not $codexBash) { "missing  $CodexHome\config.toml [windows] shell_path (expected $bash)" }
        elseif ($codexBash -ine $bash) { "mismatch codex shell_path = $codexBash (expected $bash)" }
    }
    $rtk = if ($env:OXIDE_RTK_PATH) { $env:OXIDE_RTK_PATH } else { [Environment]::GetEnvironmentVariable('OXIDE_RTK_PATH', 'User') }
    if (-not $rtk) { 'missing  OXIDE_RTK_PATH' }
    elseif (-not (Test-Path -LiteralPath $rtk)) { "missing  OXIDE_RTK_PATH file $rtk" }
    $rtkDoc = Join-Path $UserHome '.claude/RTK.md'
    if (-not (Test-Path -LiteralPath $rtkDoc)) { "missing  $rtkDoc" }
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
    'install' {
        # Check Oxide prerequisites before --force erases anything; the Oxide step still runs after linking.
        $oxideRepo = Get-OxideRepo
        if (-not (Get-Command cargo -ErrorAction SilentlyContinue)) {
            throw 'cargo not found on PATH; install Rust (rustup) to run oxide install'
        }
        Install-HookBinaries
        Add-UserPath @(Join-Path $Root 'scripts')
        foreach ($k in $Providers.Keys) { Sync-Provider $k }
        Invoke-OxideInstall $oxideRepo
        Set-OxidePaths
    }
    'sync' { foreach ($k in $Providers.Keys) { Sync-Provider $k } }
    'uninstall' { foreach ($k in $Providers.Keys) { Get-Stale $k @{} | ForEach-Object { Remove-Entry $_.FullName } } }
    'status' {
        $drift = @(foreach ($k in $Providers.Keys) { Get-Drift $k }) + @(Get-OxideDrift)
        if ($drift) { $drift; exit 1 }
        Write-Host 'in sync'
    }
    'update' { Update-Upstream }
    { $_ -in 'help', '-h', '--help' } { Get-Help $PSCommandPath -Detailed | Out-String | Write-Host }
    default { [Console]::Error.WriteLine("oxcatalyst: unknown command '$Command' (try --help)"); exit 2 }
}
