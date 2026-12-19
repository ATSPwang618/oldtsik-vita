# Runs the original Ren'Py engine with a local validation copy and synthetic NVL cues.
param()
$ErrorActionPreference = 'Stop'
$validation = (Resolve-Path -LiteralPath (Join-Path $PSScriptRoot '../native/validation')).Path
$workspace = Split-Path (Split-Path $validation)
$reference = Join-Path $validation 'reference-runtime'
$game = Join-Path $reference 'game'
$original = (Resolve-Path -LiteralPath (Join-Path $workspace 'old-game/BlueGlassHD-2.2.1-win')).Path
# Refuse any reparse point on the write paths; assets under audio/images are read-only.
foreach ($path in @($workspace, (Split-Path $validation), $validation, $reference, $game, (Join-Path $game 'saves'))) {
    $entry = Get-Item -LiteralPath $path -Force
    if ($entry.Attributes -band [IO.FileAttributes]::ReparsePoint) { throw "Not isolated: $path" }
}
foreach ($relative in @('core/stage_engine.rpy','ui/screens.rpy','options.rpy')) {
    $copyHash = (Get-FileHash -LiteralPath (Join-Path $game $relative)).Hash
    $sourceHash = (Get-FileHash -LiteralPath (Join-Path $original "game/$relative")).Hash
    if ($copyHash -ne $sourceHash) { throw "Isolated source differs: $relative" }
}
$stamp = Get-Date -Format 'yyyyMMdd-HHmmss'
$saves = Join-Path $validation "nvl-reference-$stamp-saves"
New-Item -ItemType Directory -Path $saves | Out-Null
$script = Join-Path $game 'zz_native_nvl_compositing.rpy'
$report = Join-Path $validation "nvl-reference-$stamp-interactions.json"
if ((Test-Path -LiteralPath $script) -and ((Get-Item -LiteralPath $script).Attributes -band [IO.FileAttributes]::ReparsePoint)) { throw "Not isolated: $script" }
Copy-Item -LiteralPath (Join-Path $PSScriptRoot 'reference-nvl-compositing.rpy') -Destination $script
$oldBytecode = $env:PYTHONDONTWRITEBYTECODE; $oldAudio = $env:SDL_AUDIODRIVER; $oldReport = $env:BG_NVL_RESULT
try {
    $env:PYTHONDONTWRITEBYTECODE = '1'; $env:SDL_AUDIODRIVER = 'dummy'; $env:BG_NVL_RESULT = $report
    $python = Join-Path $original 'lib/py3-windows-x86_64/python.exe'
    $entry = Join-Path $original 'BlueGlassHD.py'
    $proc = Start-Process -FilePath $python -ArgumentList @('-B',"`"$entry`"","`"$reference`"",'test','native_nvl_compositing','--nopersist','--report-detailed','--savedir',"`"$saves`"") -WorkingDirectory $reference -WindowStyle Hidden -PassThru -RedirectStandardOutput (Join-Path $validation "nvl-reference-$stamp.stdout.txt") -RedirectStandardError (Join-Path $validation "nvl-reference-$stamp.stderr.txt")
} finally {
    $env:PYTHONDONTWRITEBYTECODE = $oldBytecode; $env:SDL_AUDIODRIVER = $oldAudio; $env:BG_NVL_RESULT = $oldReport
}
if (-not $proc.WaitForExit(90000)) { throw "Reference still running: PID $($proc.Id)" }
if ($proc.ExitCode -ne 0) { throw "Reference failed: $($proc.ExitCode)" }
$rows = @(Get-Content -LiteralPath $report -Raw | ConvertFrom-Json)
if ($rows.Count -ne 6) { throw "Expected six transition observations, got $($rows.Count)" }
Write-Output "Isolated game produced: $report"
