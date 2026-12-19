# Execute one real BlueGlassHD branch only inside the isolated validation runtime.
param([ValidateSet(0,1,2)][int]$ChoiceIndex = 2)
$ErrorActionPreference = 'Stop'
$validation = (Resolve-Path -LiteralPath (Join-Path $PSScriptRoot '../native/validation')).Path
$native = (Resolve-Path -LiteralPath (Join-Path $PSScriptRoot '../native')).Path
$workspace = Split-Path $native
$reference = Join-Path $validation 'reference-runtime'
$game = Join-Path $reference 'game'
$original = (Resolve-Path -LiteralPath (Join-Path $workspace 'old-game/BlueGlassHD-2.2.1-win')).Path
foreach ($path in @($workspace, (Split-Path $validation), $validation, $reference, $game, (Join-Path $game 'saves'))) {
    $item = Get-Item -LiteralPath $path -Force
    if ($item.Attributes -band [IO.FileAttributes]::ReparsePoint) { throw "Reference write root is redirected: $path" }
}
foreach ($relative in @('story/story_branches.rpy','core/engine_state.rpy','core/stage_engine.rpy','core/story_variables.rpy','ui/screens.rpy','options.rpy')) {
    $copyHash = (Get-FileHash -LiteralPath (Join-Path $game $relative) -Algorithm SHA256).Hash
    $sourceHash = (Get-FileHash -LiteralPath (Join-Path $original "game/$relative") -Algorithm SHA256).Hash
    if ($copyHash -ne $sourceHash) { throw "Isolated reference source differs: $relative" }
}
$stamp = (Get-Date -Format 'yyyyMMdd-HHmmss') + '-c' + $ChoiceIndex
$script = Join-Path $game 'zz_native_reference_branch.rpy'
if (Test-Path -LiteralPath $script) {
    if ((Get-Item -LiteralPath $script -Force).Attributes -band [IO.FileAttributes]::ReparsePoint) { throw "Instrumentation target is redirected: $script" }
}
Copy-Item -LiteralPath (Join-Path $PSScriptRoot 'reference-branch.rpy') -Destination $script
$saves = Join-Path $validation "reference-branch-$stamp-saves"
New-Item -ItemType Directory -Path $saves | Out-Null
$trace = Join-Path $validation "reference-branch-$stamp-trace.json"
$report = Join-Path $validation "reference-branch-$stamp-run.json"
$python = Join-Path $original 'lib/py3-windows-x86_64/python.exe'
$entry = Join-Path $original 'BlueGlassHD.py'
$stdout = Join-Path $validation "reference-branch-$stamp.stdout.txt"
$stderr = Join-Path $validation "reference-branch-$stamp.stderr.txt"
$oldBytecode = $env:PYTHONDONTWRITEBYTECODE
$oldAudio = $env:SDL_AUDIODRIVER
$oldTrace = $env:BG_NATIVE_BRANCH_TRACE
$oldIndex = $env:BG_NATIVE_BRANCH_INDEX
try {
    $env:PYTHONDONTWRITEBYTECODE = '1'
    $env:SDL_AUDIODRIVER = 'dummy'
    $env:BG_NATIVE_BRANCH_TRACE = $trace
    $env:BG_NATIVE_BRANCH_INDEX = [string]$ChoiceIndex
    $proc = Start-Process -FilePath $python -ArgumentList @('-B', "`"$entry`"", "`"$reference`"", 'test', 'native_reference_branch', '--nopersist', '--report-detailed', '--savedir', "`"$saves`"") -WorkingDirectory $reference -WindowStyle Hidden -PassThru -RedirectStandardOutput $stdout -RedirectStandardError $stderr
} finally {
    $env:PYTHONDONTWRITEBYTECODE = $oldBytecode
    $env:SDL_AUDIODRIVER = $oldAudio
    $env:BG_NATIVE_BRANCH_TRACE = $oldTrace
    $env:BG_NATIVE_BRANCH_INDEX = $oldIndex
}
if (-not $proc.WaitForExit(150000)) { throw "Isolated Ren'Py still running (PID $($proc.Id)); inspect it, do not launch a duplicate" }
if ($proc.ExitCode -ne 0) { throw "Isolated Ren'Py branch run failed ($($proc.ExitCode)); inspect $stdout and $stderr" }
$capture = Get-Content -LiteralPath $trace -Raw | ConvertFrom-Json
$rows = @($capture.texts)
if ($capture.choices.Count -ne 2) { throw "Expected first and following choice vectors" }
if ($rows.Count -le 187) { throw "Expected branch trace beyond the known 187-text opening segment; got $($rows.Count)" }
$hashes = @{}
foreach ($relative in @('story/story_branches.rpy','core/engine_state.rpy','core/stage_engine.rpy','core/story_variables.rpy','ui/screens.rpy','options.rpy')) {
    $hashes[$relative] = (Get-FileHash -LiteralPath (Join-Path $original "game/$relative") -Algorithm SHA256).Hash.ToLowerInvariant()
}
@{date=(Get-Date -Format 'yyyy-MM-dd'); runtime='isolated RenPy; --nopersist; dummy audio'; savedir=$saves; trace=$trace; trace_rows=$rows.Count; selected_index=$ChoiceIndex; selected_choice=$capture.choices[0][$ChoiceIndex]; reached_following_choice=$true; source_sha256=$hashes; scope='One original choice branch to the following choice; not whole-route or rendering/audio parity'} | ConvertTo-Json -Depth 6 | Set-Content -LiteralPath $report -Encoding utf8
Write-Output "Isolated branch trace: $trace ($($rows.Count) text events). Run metadata: $report"
