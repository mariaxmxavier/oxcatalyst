#Requires -Version 7.0
<#
.SYNOPSIS
Live check of the Herdr, Zoetrope and Oxide stack on a real native Windows Herdr session.

.DESCRIPTION
Run by hand, not in CI. Starts one Claude Worker and one Codex Worker in the two given
panes, has each run a bash command through Oxide, checks that RTK compressed an eligible
command, checks that Herdr's JSON comes back raw, and opens the Zoetrope graph for the
focused Claude Worker. Prints one line per step and ends with PASS or FAIL. Compatibility
is claimed only after this passes.

Create the two Worker panes first (for example with `herdr pane split --current --direction
right --cwd "$PWD" --no-focus`) and pass their pane ids. Focus the Claude Worker's pane
before running the zoe step, because the Zoetrope plugin opens the graph for the focused pane.

.PARAMETER ClaudePane
Pane id for the Claude Worker.

.PARAMETER CodexPane
Pane id for the Codex Worker.

.PARAMETER Herdr
Herdr executable. Defaults to HERDR_BIN_PATH, then `herdr` on PATH.

.PARAMETER ZoetropeBin
Built Zoetrope plugin binary. Defaults to the release build in the sibling zoetrope-plugin folder.

.PARAMETER ClaudeFlags
Extra Claude flags, one string, passed after `--` when the Worker starts.

.PARAMETER CodexFlags
Extra Codex flags, one string, passed after `--` when the Worker starts.

.PARAMETER PromptTimeoutMs
Timeout for each prompt that waits for the agent to finish.

.PARAMETER ZoeWaitSeconds
How long to wait for a zoe process that follows the Claude session.

.PARAMETER SkipZoeProcessCheck
Launch the plugin pane but do not look for the zoe process. Used by the stub tests.

.EXAMPLE
pwsh -File harnesses\herdr\live-check\herdr-live-check.ps1 -ClaudePane 2 -CodexPane 3
#>
[CmdletBinding()]
param(
    [Parameter(Mandatory = $true)] [string] $ClaudePane,
    [Parameter(Mandatory = $true)] [string] $CodexPane,
    [string] $Herdr = $(if ($env:HERDR_BIN_PATH) { $env:HERDR_BIN_PATH } else { 'herdr' }),
    [string] $ZoetropeBin = (Join-Path $PSScriptRoot '..\zoetrope-plugin\target\release\zoetrope-plugin.exe'),
[string] $Rtk = 'rtk',
    [string] $ClaudeFlags = '',
    [string] $CodexFlags = '',
    [int] $PromptTimeoutMs = 120000,
    [int] $ZoeWaitSeconds = 20,
    [switch] $SkipZoeProcessCheck
)

$ErrorActionPreference = 'Continue'

function Fail-Step {
    param([string] $Step, [string] $Message)
    Write-Output "FAIL [$Step] $Message"
    Write-Output 'RESULT: FAIL'
    exit 1
}

function Invoke-Herdr {
    param([string[]] $Arguments, [switch] $StdoutOnly)
    if ($StdoutOnly) {
        $lines = @(& $Herdr @Arguments 2>$null | ForEach-Object { "$_" })
    } else {
        $lines = @(& $Herdr @Arguments 2>&1 | ForEach-Object { "$_" })
    }
    [pscustomobject]@{ Code = $LASTEXITCODE; Text = ($lines -join "`n") }
}

function Get-RawJson {
    # Herdr's JSON is printed as-is: stdout must be one JSON object, with no wrapper text.
    param([string] $Step, [string[]] $Arguments)
    $r = Invoke-Herdr -Arguments $Arguments -StdoutOnly
    $trimmed = $r.Text.Trim()
    if ($r.Code -ne 0) { Fail-Step $Step "herdr exited $($r.Code)" }
    if (-not $trimmed.StartsWith('{')) { Fail-Step $Step 'output is not raw JSON (does not start with an object)' }
    try {
        return ConvertFrom-Json -InputObject $trimmed
    } catch {
        Fail-Step $Step "output is not raw JSON: $($_.Exception.Message)"
    }
}

function Split-Flags {
    param([string] $Flags)
    return @($Flags -split '\s+' | Where-Object { $_ })
}

function Get-RtkGain {
    # RTK's savings report; its text changes when RTK compresses a command.
    $text = (& $Rtk gain 2>&1 | Out-String).Trim()
    if ($LASTEXITCODE -ne 0) { Fail-Step 'RTK gain' "$Rtk gain exited $LASTEXITCODE" }
    return $text
}

$workers = @(
    [pscustomobject]@{ Agent = 'claude'; Name = 'live-claude'; Pane = $ClaudePane; Flags = $ClaudeFlags },
    [pscustomobject]@{ Agent = 'codex'; Name = 'live-codex'; Pane = $CodexPane; Flags = $CodexFlags }
)

# 1. Start one Worker per agent in its pane.
foreach ($w in $workers) {
    $startArgs = @('agent', 'start', $w.Name, '--kind', $w.Agent, '--pane', $w.Pane)
    $flagList = Split-Flags $w.Flags
    if ($flagList.Count -gt 0) { $startArgs += '--'; $startArgs += $flagList }
    $r = Invoke-Herdr -Arguments $startArgs
    if ($r.Code -ne 0) { Fail-Step "agent start $($w.Name)" $r.Text }
    Write-Output "ok   agent start $($w.Name) ($($w.Agent)) in pane $($w.Pane)"
}

# 2. Each Worker runs a bash command through Oxide. The printed marker proves it ran.
foreach ($w in $workers) {
    $gainBefore = Get-RtkGain
    $prompt = "Run this exact command with the bash tool and reply with its output: printf 'oxcatalyst-%s\n' `$((6*7)) && git status --short"
    $r = Invoke-Herdr -Arguments @('agent', 'prompt', $w.Name, $prompt, '--wait', '--timeout', "$PromptTimeoutMs")
    if ($r.Code -ne 0) { Fail-Step "agent prompt $($w.Name)" $r.Text }

    $read = Invoke-Herdr -Arguments @('agent', 'read', $w.Name, '--source', 'recent-unwrapped', '--lines', '200')
    if ($read.Code -ne 0) { Fail-Step "agent read $($w.Name)" $read.Text }
    if (-not $read.Text.Contains('oxcatalyst-42')) {
        Fail-Step "bash $($w.Name)" 'the bash command did not print oxcatalyst-42 in recent output'
    }
    # 3. RTK compresses an eligible command (git status) in the Worker's bash session. The
    # "RTK: <orig> -> <rewritten>" line only shows a rewrite, so the proof is that RTK's own
    # savings counters moved while the prompt ran.
    $gainAfter = Get-RtkGain
    if ($gainAfter -eq $gainBefore) {
        Fail-Step "RTK $($w.Name)" 'rtk gain did not change while the git status command ran, so nothing was compressed'
    }
    Write-Output "ok   bash through Oxide and RTK compression for $($w.Name)"
}

# 4. Herdr's JSON comes back raw for the calls this check relies on.
$sessions = @{}
foreach ($w in $workers) {
    $null = Get-RawJson -Step "raw JSON agent get $($w.Name)" -Arguments @('agent', 'get', $w.Name)
    $pane = Get-RawJson -Step "raw JSON pane get $($w.Pane)" -Arguments @('pane', 'get', $w.Pane)
    $info = $pane.result.pane
    if ($null -eq $info) { Fail-Step "raw JSON pane get $($w.Pane)" 'missing result.pane' }
    $session = $info.agent_session
    if ($null -eq $session -or $session.kind -ne 'id' -or [string]::IsNullOrEmpty($session.value)) {
        Fail-Step "agent session $($w.Name)" 'pane has no agent session of kind id'
    }
    if ($info.agent -ne $w.Agent) { Fail-Step "agent session $($w.Name)" "pane runs $($info.agent), expected $($w.Agent)" }
    $sessions[$w.Agent] = [string] $session.value
    Write-Output "ok   raw JSON from herdr for $($w.Name) (session $($session.value))"
}

# 5. Zoetrope opens a graph for the focused Claude Worker.
if (-not (Test-Path -LiteralPath $ZoetropeBin)) {
    Fail-Step 'zoe' "zoetrope plugin not found at $ZoetropeBin (build it first)"
}
$context = (@{ focused_pane_id = $ClaudePane } | ConvertTo-Json -Compress)
$previousContext = $env:HERDR_PLUGIN_CONTEXT_JSON
$previousBin = $env:HERDR_BIN_PATH
$env:HERDR_PLUGIN_CONTEXT_JSON = $context
$env:HERDR_BIN_PATH = $Herdr
try {
    $plugin = Start-Process -FilePath $ZoetropeBin -ArgumentList 'pane' -PassThru -WindowStyle Normal
} finally {
    $env:HERDR_PLUGIN_CONTEXT_JSON = $previousContext
    $env:HERDR_BIN_PATH = $previousBin
}
Write-Output "ok   zoetrope pane started for focused pane $ClaudePane (process $($plugin.Id))"

if (-not $SkipZoeProcessCheck) {
    $claudeSession = $sessions['claude']
    $deadline = (Get-Date).AddSeconds($ZoeWaitSeconds)
    $found = $false
    while (-not $found -and (Get-Date) -lt $deadline) {
        $hits = @(Get-CimInstance Win32_Process -Filter "Name='zoe.exe'" |
            Where-Object { $_.CommandLine -like "*$claudeSession*" })
        $found = $hits.Count -gt 0
        if (-not $found) { Start-Sleep -Milliseconds 500 }
    }
    if (-not $found) {
        Fail-Step 'zoe' "no zoe.exe process followed session $claudeSession within $ZoeWaitSeconds seconds"
    }
    Write-Output "ok   zoe is following the focused Claude session $claudeSession"
}

Write-Output 'RESULT: PASS live check: two Workers, bash through Oxide, RTK, raw JSON, zoe'
exit 0
