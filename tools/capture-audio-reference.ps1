# Execute original audio helpers only inside the isolated validation runtime; no real audio output is tested.
param()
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
$stamp = Get-Date -Format 'yyyyMMdd-HHmmss'
python (Join-Path $PSScriptRoot 'audio_resolution_cases.py')
if ($LASTEXITCODE -ne 0) { throw 'Audio cases generation failed' }
$script = Join-Path $game 'zz_native_audio_resolution.rpy'
if (Test-Path -LiteralPath $script) {
    if ((Get-Item -LiteralPath $script -Force).Attributes -band [IO.FileAttributes]::ReparsePoint) { throw "Instrumentation target is redirected: $script" }
}
Copy-Item -LiteralPath (Join-Path $PSScriptRoot 'reference-audio.rpy') -Destination $script
$saves = Join-Path $validation "reference-audio-$stamp-saves"
New-Item -ItemType Directory -Path $saves | Out-Null
$trace = Join-Path $validation "audio-resolution-reference.json"
$python = Join-Path $original 'lib/py3-windows-x86_64/python.exe'
$entry = Join-Path $original 'BlueGlassHD.py'
$stdout = Join-Path $validation "reference-audio-$stamp.stdout.txt"
$stderr = Join-Path $validation "reference-audio-$stamp.stderr.txt"
$oldBytecode = $env:PYTHONDONTWRITEBYTECODE
$oldAudio = $env:SDL_AUDIODRIVER

try {
    $env:PYTHONDONTWRITEBYTECODE = '1'
    $env:SDL_AUDIODRIVER = 'dummy'
    $proc = Start-Process -FilePath $python -ArgumentList @('-B', "`"$entry`"", "`"$reference`"", 'test', 'native_audio_resolution', '--nopersist', '--report-detailed', '--savedir', "`"$saves`"") -WorkingDirectory $reference -WindowStyle Hidden -PassThru -RedirectStandardOutput $stdout -RedirectStandardError $stderr
} finally {
    $env:PYTHONDONTWRITEBYTECODE = $oldBytecode
    $env:SDL_AUDIODRIVER = $oldAudio
}
if (-not $proc.WaitForExit(150000)) { throw "Isolated Ren'Py still running (PID $($proc.Id)); inspect it, do not launch a duplicate" }
if ($proc.ExitCode -ne 0) { throw "Isolated Ren'Py audio helper run failed ($($proc.ExitCode)); inspect $stdout and $stderr" }
$capture = Get-Content -LiteralPath $trace -Raw | ConvertFrom-Json
$cases = @(Get-Content -LiteralPath (Join-Path $validation 'audio-resolution-cases.json') -Raw | ConvertFrom-Json)
if ($capture.cases.Count -ne $cases.Count) { throw "Audio helper capture incomplete" }
Write-Output "Isolated audio helper report: $trace ($($cases.Count) cases); no real sound output tested"
