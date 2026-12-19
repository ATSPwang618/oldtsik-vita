# Tsukihime Classic · PS Vita / Windows

[简体中文](README.md) · [日本語](README.ja.md) · **English**

> **Upstream project: [En-nagakiro/BlueGlassHD](https://github.com/En-nagakiro/BlueGlassHD).** This project builds on BlueGlassHD 2.2.1 with a Rust/SDL2 runtime and a PS Vita port. Thanks to En-nagakiro and the Blue Glass Engine Contributors. Maintained by ATSPwang618. This is not an official TYPE-MOON release.

The port keeps the moonlit title screen and full-page NVL reading of the 2000 edition, with handheld typography, physical-button navigation, a story chart, a CG gallery, and a music room. Vita title videos use AvPlayer and GXM. The Windows build can read the same data pack.

## PS Vita hardware screenshots

These maintainer-supplied captures show the startup screen and the title menu on PS Vita hardware.

| Startup screen | Title menu |
| --- | --- |
| ![Startup screen on PS Vita hardware](docs/images/vita-startup.png) | ![Title menu on PS Vita hardware](docs/images/vita-title.png) |

## Installation

1. Download `tsukihime-classic-vita-engine` from a successful [GitHub Actions build](https://github.com/ATSPwang618/oldtsik-vita/actions/workflows/vita-build.yml). It contains `blueglass-native.vpk` and its matching JSON manifest. The VPK includes two title videos, four startup logos, a custom LiveArea, and the digital manual.
2. Supply and extract four inputs: **BlueGlassHD 2.2.1 for Windows, the Hawkwin v0.97 text correction patch, the required local fonts, and an unpatched ONS copy of Tsukihime v1.4**. Run `python -m vita_asset_pipeline` from the repository root using the [data pack guide (Chinese)](docs/user-data-and-release.md). It creates one `Tsukihime-classic.pak` locally without uploading inputs or requiring VitaSDK.
3. Install the VPK (bubble name: `Tsukihime-2000`). Copy the PAK without extracting it to `ux0:data/Tsukihime-classic/Tsukihime-classic.pak`. Keep the neighboring `saves/` directory when updating.

## Documentation and licensing

[Documentation index](docs/README.md) · [Compatibility and test coverage](docs/compatibility.md) · [MIT license](native/LICENSE) · [Third-party notices](docs/third-party.md)

Original game files, the text patch, player fonts, saves, and the private font-bundled VPK are not distributed here. Please do not redistribute generated PAK files. The screenshots are not evidence that all routes, suspend/resume, or long play sessions have been verified on hardware.
