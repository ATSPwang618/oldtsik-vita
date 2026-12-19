param()
$ErrorActionPreference='Stop'
$root=[IO.Path]::GetFullPath((Join-Path $PSScriptRoot '../native'))
$workspace=Split-Path $root
$reference=Join-Path $root 'validation/reference-runtime'
$game=Join-Path $reference 'game'
if(-not(Test-Path -LiteralPath (Join-Path $game 'ui/flowchart.rpy'))){throw 'Isolated reference runtime missing'}
if((Get-Item -LiteralPath $game).Attributes -band [IO.FileAttributes]::ReparsePoint){throw 'Reference game root must not be a junction'}
Copy-Item -LiteralPath (Join-Path $PSScriptRoot 'reference-affection.rpy') -Destination (Join-Path $game 'zz_native_affection_reference.rpy')
$stamp=Get-Date -Format 'yyyyMMdd-HHmmss'
$saves=Join-Path $root "validation/reference-affection-$stamp-saves"
New-Item -ItemType Directory -Path $saves | Out-Null
# Read-only source provenance check: instrumentation must execute exactly the intended original helpers.
foreach($relative in @('ui/screens.rpy','core/engine_state.rpy')) {
 $copyHash=(Get-FileHash -LiteralPath (Join-Path $game $relative) -Algorithm SHA256).Hash
 $sourceHash=(Get-FileHash -LiteralPath (Join-Path $workspace "old-game/BlueGlassHD-2.2.1-win/game/$relative") -Algorithm SHA256).Hash
 if($copyHash -ne $sourceHash){throw "Reference copy differs: $relative"}
}
$python=Join-Path $workspace 'old-game/BlueGlassHD-2.2.1-win/lib/py3-windows-x86_64/python.exe'
$entry=Join-Path $workspace 'old-game/BlueGlassHD-2.2.1-win/BlueGlassHD.py'
$oldBytecode=$env:PYTHONDONTWRITEBYTECODE;$oldAudio=$env:SDL_AUDIODRIVER
try {
 $env:PYTHONDONTWRITEBYTECODE='1';$env:SDL_AUDIODRIVER='dummy'
 $p=Start-Process -FilePath $python -WorkingDirectory $reference -ArgumentList @('-B',$entry,$reference,'test','native_affection_reference','--nopersist','--report-detailed','--savedir',$saves) -WindowStyle Hidden -RedirectStandardOutput (Join-Path $root 'validation/affection-reference-test.txt') -RedirectStandardError (Join-Path $root 'validation/affection-reference-stderr.txt') -PassThru
} finally {$env:PYTHONDONTWRITEBYTECODE=$oldBytecode;$env:SDL_AUDIODRIVER=$oldAudio}
if(-not $p.WaitForExit(120000)){throw "Reference still running PID $($p.Id); inspect, do not restart"}
if($p.ExitCode -ne 0){throw "Reference failed exit $($p.ExitCode)"}
Write-Output "Isolated affection reference run exited successfully; inspect report and compare output. Saves: $saves"

python (Join-Path $PSScriptRoot 'compare_affection_policy.py') > (Join-Path $root 'validation/affection-policy-comparison.txt')
if($LASTEXITCODE -ne 0){throw 'Reference/native affection comparison failed'}
python (Join-Path $PSScriptRoot 'audit_source.py') > (Join-Path $root 'validation/reference-integrity.txt')
if($LASTEXITCODE -ne 0){throw 'Reference guard failed'}
