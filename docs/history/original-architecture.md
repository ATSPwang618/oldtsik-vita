# BlueGlassHD Native / Classic Moon design

> 历史记录：保留当时的实现与验证上下文。历史命令、路径和未上传的本地证据不属于现行公开入口；以[当前文档索引](../README.md)为准。

The user's full Rust/Vita task is the governing scope. Native rewrite, not RenPy emulation. Reference directories are read-only and protected by validation/reference-guard.json. No push, deploy, install, or old-save writes. No narrowing the goal to a title demo. User-provided design approved by requesting execution as the thread goal.

## Architecture
Rust core with versioned IR, explicit expressions/commands, bounded rollback snapshots, per-run vs global persistence, semantic event stream. An offline Python compiler parses only enumerated syntax and fails with file/line on everything else; never eval imported code. SDL2/image/ttf/mixer behind a thin C shim provides host and Vita backends while shared Rust handles UI and behavior. Optional platform feature avoids coupling core tests to multimedia.

## Sources and semantics
Audit 39 story modules plus script.rpy, core phase labels, helpers and UI data. Track source hashes/line provenance. Flat op array, absolute resolved label/conditional/choice targets, stable source IDs. Expressions are tagged AST (literal/variable/unary/binary/compare/call). Strict whitelisted helpers; semantic event consumers must acknowledge unimplemented operations, not silently skip them. Full source compilation does not establish equivalence. Unknown resource/dangling target is an error or explicit diagnostic gate, never implicit success.

## UI
960x544 logical pixels. Palette: night #06164c, cobalt #10438e, blue #2161aa, silver #bad1eb, moon #eff5ff, ink #143054. Original moon art remains local data. Title has centered vertical menu, grouped extras. Full-page menus with 40px rows, 24px body, restrained Jinwen headings and readable fallbacks. Save/load 2x2 with 4 slots/page; L/R paging, D-pad focus, configurable circle/cross, Start menu, touch optional. Focus saved per page and popup. Original 4:3 art fitted to 720x540; never stretched. No PC sidebar or miniature graph.

## Memory and correctness
Start with configurable 32MiB texture cache, 8MiB text cache, 64 rollback pages; tune only with measurements. These are design budgets, not measured performance. Stream audio, bounded decoded resources, preserve stage/music in save and rollback. Version/checksum/source identity checked before loading. Atomic replace and corrupt/truncated data rejection. Never claim RenPy save compatibility.

## Roadmap and acceptance
1. Source/feature matrix, strict compiler tests, toolchain probe.
2. Deterministic VM + checked saves + input/layout tests + real script IR.
3. Native host UI and Vita cross-build/VPK with original data separate.
4. Full visuals/transitions/phase/ending/affection/chart/gallery/music/read/skip/rollback parity and differential traces.
5. Target runtime, sleep/resume, long sessions and memory; real Vita testing requires explicit authorized device access.
Each requirement is tracked in docs/compatibility.md with actual evidence. A stage passing is not full completion. No hardware claim without logs from hardware. No generated game data or user font in VPK.
## Gallery controller adaptation (implemented scope, 2026-12-15)

A platform-independent catalog derives scene groups from the reference metadata and suffix rule; it never drops image IDs. The viewer stores category + scene + raw variant indices, rather than a single global flat asset index. Unlock checks include the explicit master unlock and native global seen-CG set. Imported RenPy image-seen state is not assumed available.

The page shows six scene cards (three columns by two rows), seven category tabs and variant collection statistics. A scene thumbnail is its first unlocked variant; locked variants stay inaccessible unless master unlock is active. Left/right follows the original unlocked image sequence, wrapping only in the chosen category; up/down and the numbered touch strip select within the scene; shoulders skip scenes. Back restores the gallery stack's category/focus. Confirm/H or canvas tap toggles HUD, and a tap with HUD hidden restores it instead of activating an invisible control. All graphics keep their aspect ratio; memory CGs resolve under bg rather than cg.

Tests and reference data comparisons are detailed in compatibility.md; none establish hardware usability or complete original UI/rendering equivalence.

## Flowchart handheld adaptation (implemented scope, 2026-12-15)

Keep the full original topology and expose a selected-node neighborhood rather than shrinking the PC all-route canvas. Incoming/outgoing edges use readable cards, directed line connectors and paged relation rows; the selected center and link detail list preserve access to every edge. Original Near/Far/Extra scopes coexist with single-route filters; Far includes only the common midnight gate plus far routes. Up/down traverses the filtered collection; left/right follows one adjacent link; complete branch choice uses the detail's scrollable connection list. L/R switches filters/detail tabs and H locates current progress. Full bilingual metadata and cast/preset data are kept in three detail tabs.

Current node is tracked when labels execute, before rollback snapshots; original epilogue alias overrides apply. This avoids incorrectly inferring current from the most recent arbitrary seen label. Availability of both target labels precedes master unlock; prologue defaults open; Eclipse uses the original ending gate. Inspecting locked nodes is harmless; starting them remains blocked. Confirmed jumps create fresh run state/history with original node presets and retained global progress; scene-mode termination cleans up without returning through old gameplay frames. Reference timing/fades are still a separate acceptance gap.

Read-only full data comparison and actual RenPy policy/callback oracle are distinct tests. The latter runs only the isolated validation copy with original helper hashes and local save roots checked. Neither is a whole-game/pixel/hardware equivalence claim.

## Heroine / ending handheld pages (implemented scope, 2026-12-15)

Keep original five profiles and nine canonical endings in a pure-Rust policy module shared with the VM clear counter. Use separate full-screen Heroine / Endings tabs: five heroine selectors and one large local portrait/score/bar, versus a focus-scrolled ten-row collection including Eclipse. Named ending rows open chart details only, retaining original target gates and explicit confirmation before replacing play state. Page stack supplies live-reading context so title Extras never shows stale run-local affection. Global clear status is not rolled back by local saves; master unlock affects visibility/portraits without fabricating actual clear count.

All original caps, thresholds, ending labels/order, palette accents and normal/warm portrait rules remain. Local portraits are user assets with exact original byte checks and manifest entries, never packaged in public VPK. Missing portrait is a recoverable, visibly diagnosed UI state. Native action tests cover buttons/touch/return/save state and render each expression/language; independent original runtime oracle covers synthetic policy inputs, not screen-pixel/full-route or device equivalence.
