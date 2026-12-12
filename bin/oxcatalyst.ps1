#requires -Version 7.0

# oxcatalyst launcher.
#   oxcatalyst install|status|apply|clean [claude|codex] [-n]   deploy the agent harnesses
#   oxcatalyst render|check|new [args]                          run the matching `bun run` script
#   oxcatalyst setup                                            trust mise.toml and install dependencies
$ErrorActionPreference = 'Stop'
$root = (Resolve-Path (Join-Path $PSScriptRoot '..')).Path
$env:OXCATALYST_ROOT = $root

if ($args.Count -eq 0 -or $args[0] -in '-h', '--help', 'help') {
    Write-Host @'
Usage: oxcatalyst <command> [harness] [-n]

  install [claude|codex] [-n]   apply every harness, then clean those with clean_on_install
  status  [claude|codex]        report differences; exit 1 when not in sync
  apply   [claude|codex] [-n]   create or repair managed entries
  clean   [claude|codex] [-n]   apply, then move every unmanaged item to the backup folder
  render | check | new          run the matching bun script in the repository
  setup                         mise trust and bun install --frozen-lockfile
'@
    exit 0
}

$command = [string]$args[0]
$rest = @($args | Select-Object -Skip 1)

function Invoke-InRoot([scriptblock]$Block) {
    Push-Location $root
    try { & $Block; exit $LASTEXITCODE }
    finally { Pop-Location }
}

switch ($command) {
    { $_ -in 'install', 'status', 'apply', 'clean' } {
        $python = Get-Command python, python3 -CommandType Application -ErrorAction SilentlyContinue |
            Where-Object {
                if ($_.Source -notlike '*\Microsoft\WindowsApps\*') {
                    try {
                        & $_.Source -c 'import sys; sys.exit(sys.version_info < (3, 11))' *> $null
                        $LASTEXITCODE -eq 0
                    }
                    catch {
                        $false
                    }
                }
            } |
            Select-Object -First 1
        if (-not $python) { throw 'oxcatalyst requires Python 3.11 or later on PATH.' }
        & $python.Source (Join-Path $root 'scripts/deploy/agent_harness.py') $command @rest
        exit $LASTEXITCODE
    }
    { $_ -in 'render', 'check', 'new' } {
        Invoke-InRoot { mise exec -- bun run $command @rest }
    }
    'setup' {
        Invoke-InRoot {
            mise trust
            if ($LASTEXITCODE -ne 0) { return }
            mise exec -- bun install --frozen-lockfile
        }
    }
    default {
        [Console]::Error.WriteLine("oxcatalyst: unknown command '$command' (try --help)")
        exit 2
    }
}
