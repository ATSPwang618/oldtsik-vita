# Windows-only importer tests and real junction fixture. Does not prepare game data.
param()
$ErrorActionPreference='Stop'
$root=[IO.Path]::GetFullPath((Join-Path $PSScriptRoot '../native'))
$validation=(Resolve-Path -LiteralPath (Join-Path $root 'validation')).Path
foreach($path in @($root,$validation)) {
    $entry=Get-Item -LiteralPath $path -Force
    if($entry.Attributes -band [IO.FileAttributes]::ReparsePoint) {throw "Validation path is redirected: $path"}
}
Push-Location (Split-Path -Parent $root)
try {
    python -m unittest discover -s tests -p 'test_audio_import.py' -v *> (Join-Path $validation 'windows-audio-import-tests.txt')
} finally { Pop-Location }
if($LASTEXITCODE -ne 0) {throw 'Windows audio import unit tests failed'}
$fixture=Join-Path $validation ('audio-junction-'+(Get-Date -Format 'yyyyMMdd-HHmmss-fff'))
New-Item -ItemType Directory -Path $fixture | Out-Null
$source=New-Item -ItemType Directory -Path (Join-Path $fixture 'source')
$protected=New-Item -ItemType Directory -Path (Join-Path $fixture 'protected')
[IO.File]::WriteAllText((Join-Path $source.FullName '01.wav'),'protected-source-fixture')
[IO.File]::WriteAllText((Join-Path $protected.FullName 'sentinel.txt'),'protected-target-fixture')
New-Item -ItemType Junction -Path (Join-Path $fixture 'link') -Target $protected.FullName | Out-Null
python (Join-Path $PSScriptRoot 'check_audio_junction_fixture.py') $fixture *> (Join-Path $validation 'windows-audio-junction-tests.txt')
if($LASTEXITCODE -ne 0) {throw "Real junction rejection test failed; inspect $fixture"}
Write-Output "Windows audio importer checks passed. Retained fixture (contains a junction): $fixture"
