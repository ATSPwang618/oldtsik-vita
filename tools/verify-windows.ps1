param([string]$Executable = (Join-Path $PSScriptRoot '../dist/windows/blueglass-native.exe'))
$ErrorActionPreference='Stop'
$root=[IO.Path]::GetFullPath((Join-Path $PSScriptRoot '../native'))
$env:SDL_VIDEODRIVER='dummy';$env:SDL_AUDIODRIVER='dummy';$env:BG_TEST_ROOT=$root
$bin=Split-Path ([IO.Path]::GetFullPath($Executable));$env:PATH=$bin+';'+$env:PATH
$env:BG_STARTUP_SCREENSHOT=Join-Path $root 'validation/windows-startup-diagnostics.png'
$env:BG_DATA_SCREENSHOT=Join-Path $root 'validation/windows-asset-diagnostics.png'
foreach($test in @('fusion_ui','classic_motion_model','classic_motion_platform','core','app_restore','reading_pages','input_platform','gallery','gallery_model','chart','chart_model','affection','affection_model','audio_model','audio_restore','stage_presentation','transition_masks','transition_scroll','phase_cards','nvl_compositing','eclipse_title','story_overlay','startup','save_recovery','asset_diagnostics','audio_missing','touch_rollback','audio_resolver','music_session','audio_settings','handheld_polish','ui_polish_model')){
 $path=Join-Path $bin "tests/$test.exe"
 if(Test-Path -LiteralPath $path){& $path --nocapture *> (Join-Path $root "validation/windows-$test-tests.txt");if($LASTEXITCODE -ne 0){throw "$test failed"}}
}
$stamp=Get-Date -Format 'yyyyMMdd-HHmmss'
$saves=Join-Path $root "validation/windows-$stamp-saves";$screens=Join-Path $root 'validation/windows-latest-screenshots'
$p=Start-Process -FilePath $Executable -ArgumentList @((Join-Path $root 'local-data'),$saves,'--smoke',$screens) -WindowStyle Hidden -RedirectStandardOutput (Join-Path $root 'validation/windows-smoke.stdout.txt') -RedirectStandardError (Join-Path $root 'validation/windows-smoke.stderr.txt') -PassThru
if(-not $p.WaitForExit(120000)){throw "Smoke still running PID $($p.Id); inspect, do not launch a duplicate"}
if($p.ExitCode -ne 0){throw "Smoke failed: $($p.ExitCode)"}
Write-Output "Windows tests and smoke passed. Isolated saves: $saves"