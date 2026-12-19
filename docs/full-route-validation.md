# Full-route validation tools

> Historical validation procedure. Commands were run with separate local data and evidence, not on a clean public checkout. The current player entry point is `python -m vita_asset_pipeline`; see the [current guide](user-data-and-release.md).

These tools are local test infrastructure, not normal game entry points. They contain no original game assets. Outputs may include player-supplied game choice captions: keep `native/validation` private and out of releases.

## Evidence contract

- `native/examples/full_routes.rs`: actual VM branching from `start`, only naturally earned persistent unlocks, no master flag/affection/chapter injection; every visible choice explored modulo conservative future-live-variable state equivalence. Static analysis accounts for call stacks and return sites. Replays one newly earned ending at a time so changed unlocks cannot invalidate a witness. Collects original chart entry reachability separately.
- `native/examples/replay_full_routes.rs`: actual App new-game/confirmation/reading/choice/return-to-title boundaries; real SDL calls and quick-save/load at choices. Set dummy SDL drivers, disable motion and fast-confirm. Screens at every route end; render once per new interaction label, plus saved thumbnails. Does not validate every frame or real audio output.
- `native/examples/cover_remaining_text.rs`: generates complete choice paths for remaining unique text PCs. Supplemental App runs may resume an existing validation copy and use actual, previously earned branch-save checkpoints. No script PC assignment or fabricated state.
- `native/examples/replay_chart_only.rs`: copies only an existing earned validation save tree (path checked within validation directory), opens the actual chart, selects the GOOD ending prelude and completes it. Chart metadata presets are applied by the normal game UI and explicitly distinguished from from-start campaigns.
- `tools/audit_route_assets.py`: read-only manifest hashes, image decoding, script resource closure and post-overlay replacement character checks.
- `tools/summarize_route_validation.py`: refuses incomplete/error/identity-mismatched reports, compares actual App visited text PCs to all menu-reachable text PCs, and writes the Chinese report + hash manifest.

Do not describe an audit cap, source-level closure, or manually injected chapter as complete route validation. If new menu entries/expressions/gates are added, update the auditor dependency model and fixtures before trusting its equivalence analysis. An orphan diagnostic is not a naturally reachable playthrough.

## Reproduction order

Run from the repository root unless noted. These commands assume the existing local toolchain and player-generated `native/local-data` exist. Keep any manually changed save paths under `native/validation/full-routes`.

1. In `native`, run `cargo test --example full_routes`, then `cargo run --release --example full_routes`. This writes `validation/full-routes/vm-report.json` and `final-prefixes.json`.
2. In `native`, run `cargo run --release --features media --example replay_full_routes -- local-data linux`, with `SDL_VIDEODRIVER=dummy SDL_AUDIODRIVER=dummy`. Use the existing configured Linux Cargo/SDL runtime. This writes `linux-app-report.json` with isolated, naturally earned saves.
3. Cross-build the same example for Windows using the environment of `tools/build-windows.sh`: `cargo build --release --features media --example replay_full_routes --target x86_64-pc-windows-gnu`. Put only this test EXE and the Windows SDL dependency DLLs in `native/validation/full-routes/windows-runner` (do not replace a running production EXE).
4. On Windows set `BG_TEST_ROOT` to the absolute `native` path and both dummy SDL drivers. Launch `replay_full_routes.exe <absolute Vita data path> windows-all-terminals` with a hidden window. It reads the default VM report and writes one isolated 81-path App report. Preserve a copy as `windows-nine-endings-first-report.json` for the chart probe (the original run used a ten-route report; either complete naturally earned campaign report is sufficient).
5. Build/run `replay_chart_only` on Windows, with the same test root/drivers and the absolute Vita data path. It writes `windows-chart-only-report.json`.
6. Once both Linux and Windows reports say `complete: true`, run `cargo run --release --example cover_remaining_text` in `native`. It produces `coverage-plan.json` for the current residual text PCs; path counts can differ if terminal witnesses change.
7. On Windows run `replay_full_routes.exe <absolute Vita data path> windows-text-coverage <absolute coverage-plan.json path>`. It resumes only a **copy** of earned validation state. It may reuse its own prior branch saves through actual Load UI; all paths must still end normally. Do not run a second copy while the first is alive.
8. Run `python tools/audit_route_assets.py native/local-data native/validation/full-routes/local-assets-report.json` and the corresponding command for `dist/psvita/player-build/Tsukihime-classic`, producing `vita-assets-report.json`.
9. Decode each audio file fully with `ffmpeg -v error -xerror -i <file> -f null -`, recording every return code in `audio-decode-report.json` (a decoded stream is not listening/Vita audio evidence).
10. Run Clippy/tests and preserve logs as `native/validation/full-routes-clippy.txt` and `full-routes-tests.txt`. Run `python tools/summarize_route_validation.py`. It must reject incomplete reports and missing actual text coverage.

Current full-run limitations: no Vita3K or physical Vita execution; dummy audio/video; no real-time waits or animation/visual equivalence; no line-by-line translation review. See the generated Chinese report for exact counts and source hashes. Production scripts, assets, fonts and player saves are not modified by these tools.
