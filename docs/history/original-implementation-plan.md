# BlueGlassHD Rust Native Implementation Plan

> 历史记录：保留当时的实现与验证上下文。历史命令、路径和未上传的本地证据不属于现行公开入口；以[当前文档索引](../README.md)为准。

**Goal:** Full original task: Rust native runner with Vita-first UI and all BlueGlassHD functionality.
**Architecture:** Shared Rust IR/VM/UI/persistence plus offline strict converter and thin SDL2 C backend for host/Vita.
**Spec:** D:/AI-CODEX/oldtsik-vita/native/docs/design.md
**Constraints:** All old-game files read-only, isolated saves, no pushes or device deployments, no copyrighted data in distributable VPK. No stub declared supported.

## 1. Source and build baseline
- [x] SHA256 guard all reference files, record story statement/helper inventory.
- [x] Write design and evidence-based feature checklist.
- [x] Establish cargo core; failing tests for script expression/branch/choice behavior.
- [x] Probe Vita nightly build-std and build ELF/SELF/VPK, log exact commands.

## 2. Compiler and semantic core
Files: tools/compile_story.py, tests/test_compiler.py, src/ir.rs, src/vm.rs, src/save.rs, tests/core.rs.
- [x] Compiler tests must reject unknown Python/syntax/dangling labels and retain choices/conditions/source IDs.
- [x] Compile all actual script constructs with whitelist and resource manifests.
- [x] VM tests for calls/return, arithmetic, persistent gates, conditionals/choices, bounded rollback, stage/audio state.
- [x] Save tests: roundtrip, version/source/checksum mismatch, corrupt/truncated data, slot metadata.

## 3. Shared UI / input
Files: src/ui.rs, src/text.rs, src/app.rs, platform/media.c, src/platform.rs, src/main.rs.
- [ ] Controller-first page stack, focus restore, key repeat, touch hit testing, circle/cross swap.
- [ ] Title, extras, settings, 2x2 slots, history, chart list/detail, gallery viewer, music and dialogs.
- [ ] Text wrapping, CJK punctuation, font glyph fallback, streaming and bounded caches.
- [x] Actual 960x544 host screenshots and action tests; no screenshot-only UI.

## 4. Coverage / Vita validation
- [ ] Implement every audited stage/audio/phase/ending semantic and original UI function.
- [x] Prepare local data with checksums; validate all source labels/resources, independent native saves.
- [ ] PC real-script play/save/rollback checks and comparison against reference in isolated runtime.
- [x] Cross-build all native backend code and validate VPK contains no original art/fonts/story.
- [ ] Obtain explicit authorization/device evidence for install/launch/sleep/audio/memory/long-play validation; absent device evidence remains pending.
## 2026-12-15 evidence update
See compatibility.md for precise scope. Native Windows tests, bounded VM traversals and a 187-text actual RenPy comparison exist; completed checklist items are scoped implementation/verification steps, not full project acceptance. Original-equivalent visuals/all UI features and hardware runtime remain pending.

## Scoped gallery completion — 2026-12-15
- [x] Reproduce flat-list/differential-selection regressions before their implementations.
- [x] Pure Rust reference grouping; category-scoped locked/unlocked scene and variant navigation; aggregate/per-section progress.
- [x] 3×2 native cards, visible section strip, direct differential controls, hidden-HUD recovery and focus restoration.
- [x] Six native gallery tests; independent comparison of all 186 entries / 150 scenes against original table/regex.
- [x] Rebuild Windows and Vita; native Windows action screenshots. This is not physical-controller/touch or Vita runtime acceptance.
- [ ] Whole-project outstanding requirements in compatibility.md, including hardware/readability review, remain pending.

## Scoped flowchart implementation — 2026-12-15
- [x] Reference unlock/availability policy, bilingual fields, original graph topology and label tracking (including epilogue aliases).
- [x] Controller-first selected-node graph, complete predecessor/successor navigation, route filters and locate-current.
- [x] Story / branch-preset / full connections detail pages; destructive-jump confirmation; safe fresh state; global unlock retention; scene-mode cleanup.
- [x] Native tests traverse all 56 edges both directions and render 54 nodes/details in both languages, with actual-font text clipping checks; node/caption save/rollback verification.
- [x] Actual isolated RenPy oracle: 130 progression states, 7,020 unlock checks and 123 label callbacks match Rust. Original helper hash/save-root checks recorded.
- [x] Windows actual native action/screenshots and Vita cross-build/package check; no install/device validation.
- [ ] Reference dispatcher/audio/transition timing parity, full whole-game coverage and all remaining original requirements in compatibility.md remain pending.

## Scoped heroine / ending implementation — 2026-12-15
- [x] Original per-character caps, thresholds, integer/nonnegative score handling, warm/normal portrait and canonical ending flags/labels.
- [x] Controller-first heroine/ending pages, live pause entry, main-menu stale-score masking, named nine endings + Eclipse, safe chart detail links and focus restoration.
- [x] Import/check 10 local-only portrait assets; explicit missing-portrait fallback; no original art embedded in VPK.
- [x] Four new tests; actual isolated RenPy helper/expression oracle (71 states / 142 rows / 710 heroine states) agrees with native.
- [x] Windows native execution/screenshots and Vita rebuild/package format verification; not hardware acceptance.
- [ ] Unlocked eclipse title presentation, remaining preferences/import/help, complete render/audio semantics, license/provenance and Vita runtime acceptance remain pending.

## Scoped audio persistence and controls — 2026-12-15
- [x] Retain source fade durations and use SDL fade-in/out; preserve independent BGM, ambient and one-shot channels.
- [x] Save/restore BGM and loop offsets; keep older same-source native saves readable; prevent old one-shots from replaying during load/rollback.
- [x] Use free one-shot channels first; preserve manual pause across focus events; keep seek failure recoverable in the music room.
- [ ] Original decoder/fade timing parity, missing-audio policy comparison, audible verification, and Vita hardware audio/suspend acceptance remain pending.
