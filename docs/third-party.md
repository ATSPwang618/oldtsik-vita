# Third-party and source provenance

The runtime is a new Rust implementation informed by the local BlueGlassHD 2.2.1 sources. Adapted story helper semantics, route gates, metadata structures and UI features retain attribution to Blue Glass Engine Contributors. The upstream MIT notice is preserved in [LICENSE](../native/LICENSE). See [En-nagakiro/BlueGlassHD](https://github.com/En-nagakiro/BlueGlassHD) for the upstream project.

Rust dependencies are pinned in Cargo.lock. serde, serde_json, sha2, cc and their transitive dependencies require a release-time license inventory. This is a development package, not a license audit sign-off.

Platform dependencies: VitaSDK, SDL2, SDL2_image, SDL2_ttf/FreeType, SDL2_mixer and codec libraries; their license obligations must be audited for a public binary release. Static linking is used for the Vita development build. No Sony firmware modules are distributed.

`local-data/` contains the user's original game script/art/audio and supplied Jinwen font. These are NOT relicensed by the engine license and MUST NOT be committed or distributed with engine binaries. The local heading cmap is repaired to omit blank glyphs; source font is untouched. No redistribution permission has been established for it.

The maintainer designated the current LiveArea, electronic manual, title videos and startup logos as project-supplied presentation assets. Both VPK variants bundle only the explicitly listed presentation files under `native/platform/livearea/` and `native/thanks/`.

The public `blueglass-native.vpk` contains no fonts, player game data, saves or firmware. The local `blueglass-native-local-fonts.vpk` adds two DynaComware JinWen W3 variants and two Founder Jinling faces. The engine license does not extend to those fonts. Do not publish the local-fonts build.

## SDL GXM extension

`tools/prepare-vita-gxm.py` uses upstream SDL 2.32.8 (source archive SHA-256 `0ca83e9c9b31e18288c7ec811108e58bac1f1bb5ec6577ad386830eac51c787e`) and compiles an altered GXM driver with the project's `title_gxm.inc` appended. SDL's original zlib notice is retained in [SDL-LICENSE.txt](../native/platform/SDL-LICENSE.txt) and in the verified source archive. The replacement object uses SDL's internal types, so SDK SDL upgrades require explicit ABI review. No Sony firmware module is packaged. See [the Vita title video notes](vita-title-video.md) for ownership, budgets and unverified device behavior.
