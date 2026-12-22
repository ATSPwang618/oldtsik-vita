# Third-party and source provenance

The runtime is a new Rust implementation informed by the local BlueGlassHD 2.2.1 sources. Adapted story helper semantics, route gates, metadata structures and UI features retain attribution to Blue Glass Engine Contributors. The upstream MIT notice is preserved in [LICENSE](../native/LICENSE). See [En-nagakiro/BlueGlassHD](https://github.com/En-nagakiro/BlueGlassHD) for the upstream project.

Rust dependencies are pinned in Cargo.lock. serde, serde_json, sha2, cc and their transitive dependencies require a release-time license inventory. This is a development package, not a license audit sign-off.

Platform dependencies: VitaSDK, FreeType, libpng and codec libraries on PS Vita; SDL2, SDL2_image, SDL2_ttf and SDL2_mixer on desktop. Static linking is used for the Vita development build. No Sony firmware modules are distributed.

`local-data/` contains the user's original game script/art/audio and supplied Jinwen font. These are NOT relicensed by the engine license and MUST NOT be committed or distributed with engine binaries. The local heading cmap is repaired to omit blank glyphs; source font is untouched. No redistribution permission has been established for it.

The pipeline now ships three text inputs (Hawkwin v0.97 Chinese revision, Japanese and English scripts) and four font files (JinWen W3-0/W3-1 and Founder Jinling Bold/Fine GBK) under `vita_asset_pipeline/bundled/`. See `sha256.json` in that directory for exact identities. These inputs are separate from the engine’s MIT license. No rights to redistribute third-party material are conferred by this repository. The original game installation directories, player saves and generated PAK remain local.

The maintainer designated the current LiveArea, electronic manual, title videos and startup logos as project-supplied presentation assets. Both VPK variants bundle only the explicitly listed presentation files under `native/platform/livearea/` and `native/thanks/`.

The public `blueglass-native.vpk` contains no fonts, player game data, saves or firmware. The local `blueglass-native-local-fonts.vpk` adds two DynaComware JinWen W3 variants and two Founder Jinling faces. The engine license does not extend to those fonts. Do not publish the local-fonts build.

## Historical SDL GXM extension (retired from Vita builds)

The previous Vita backend used a patched SDL2.32.8 GXM driver. The SDL
source download/patch tool and descriptor extension are retired from the active
Vita build; Windows keeps its SDL implementation. The unchanged native texture
shader payloads still retain their SDL zlib notice and provenance below. Native
Vita code links GXM/AvPlayer directly and ships no Sony firmware modules.

## Experimental native GXM renderer shaders

`native/platform/gxm/texture_v.h` and `texture_f.h` retain the zlib license notice of SDL 2.32.8. Their GXP payloads are extracted without byte changes from the public `SDL_render_vita_gxm_shaders.h`; only the C symbol names and alignment declarations differ. Byte lengths, SHA-256 and the exact upstream URL are recorded in `native/platform/gxm/shader-provenance.json`. Source archive verification uses the same SDL 2.32.8 archive identity listed above. These assets do not require linking the SDL runtime or distributing a Sony shader compiler module. The native Vita game calls VitaSDK GXM directly. A successful build is not hardware validation.


## Experimental native resource services

The opt-in `native-assets` feature directly links libpng and FreeType through the small C interfaces in `native/platform/assets`; the implementation does not use SDL_image or SDL_ttf. Their licenses, static transitive dependencies and exact versions must still be included in any future public native binary inventory. This stage builds an uninstalled probe ELF only, not a release-ready game backend. The original synthetic PNG/TrueType fixtures under `native/tests/fixtures` are project-created MIT test data (see that directory's README), not redistributable copies of player fonts. No user font, game resource or firmware is added to source by these tests.


## Optional native audio decoder (native-audio feature)

The native-audio feature pins unmodified Symphonia0.6.1 in `native/Cargo.lock`
with only PCM/WAV, FLAC, Ogg/Vorbis and MP3 support enabled (no default SIMD or
unrelated container features). It streams independently bounded PAK file slices;
Windows SDL builds do not enable it. Symphonia and its codec/container crates use
MPL-2.0. The new dependency inventory and exact bundled license texts are in
`native/licenses/native-audio/inventory.json`; the inventory also records the
licenses and source repositories of new transitive crates. No Symphonia source
files are modified or relicensed under this project's MIT notice. Future binary
packaging must include the relevant notices and provide the corresponding
MPL-covered source as required; this local migration step does not claim a
complete public-binary legal audit or publish any private VPK.

Native output uses the VitaSDK `sceAudioOut` API via the small project-owned
`native/platform/system/audio.c` bridge. No SDL_mixer, Sony firmware module or
commercial audio data is added to source by that implementation. Synthetic
waveform fixtures are generated in temporary folders by `test-native-audio.sh`.


## Native package notices

New native VPKs include the engine MIT notice, SDL texture-shader zlib notice,
this provenance document, all notices in `native/licenses/native-audio`, and the
native platform notices in `native/licenses/native-platform`. The latter record
FreeType2.14.3 upstream FTL/LICENSE and bzip2-1.0.8 LICENSE provenance plus the
libpng1.6.58/zlib1.3.2 license sections from the installed SDK headers. These
notices are not permissions to redistribute player fonts, game content or Sony
firmware. The existing Rust dependency and toolchain licenses retain their own
terms; public binary publication needs a full corresponding-source/inventory
review. This task only prepares a private local-fonts package and never publishes
that package. Symphonia sources are unmodified and pinned in Cargo.lock.

Portions of this software are copyright (c) The FreeType Project. All rights reserved. See the bundled FreeType FTL notice for attribution and terms.

A complete locked Rust dependency notice inventory (including build-only crates) and versioned unmodified source archive locations is included under `licenses/rust-dependencies/inventory.json` in new VPKs. These source links and the pinned Cargo.lock identify the corresponding MPL-covered Symphonia sources.
