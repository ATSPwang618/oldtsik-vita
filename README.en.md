# Tsukihime Classic · PS Vita / Windows

[简体中文](README.md) · [日本語](README.ja.md) · **English**

> **Upstream project: [En-nagakiro/BlueGlassHD](https://github.com/En-nagakiro/BlueGlassHD).** This project builds on BlueGlassHD 2.2.1 with a Rust runtime (native GXM on PS Vita, SDL2 on Windows) and a PS Vita port. Thanks to En-nagakiro and the Blue Glass Engine Contributors. Maintained by ATSPwang618. This is not an official TYPE-MOON release.

The port keeps the moonlit title screen and full-page NVL reading of the 2000 edition, with handheld typography, physical-button navigation, a story chart, a CG gallery, and a music room. Vita title videos use AvPlayer and GXM. The Windows build can read the same data pack.

> Native backend migration: the Vita build now uses GXM, native input/audio and AvPlayer without SDL. Existing screenshots document an earlier hardware build, **not hardware/performance/suspend acceptance of the new native backend**. Windows retains SDL2. See [migration notes](docs/native-gxm-migration.md).


## PS Vita hardware screenshots

These maintainer-supplied PS Vita hardware captures show startup, story reading, the in-game menus, the home-screen bubble, and LiveArea.

<table width="100%">
  <tr>
    <th width="50%" align="center">Startup screen</th>
    <th width="50%" align="center">Title menu</th>
  </tr>
  <tr>
    <td width="50%" align="center">
      <a href="docs/images/vita-startup.png"><img src="docs/images/previews/vita-startup.jpg" alt="Startup screen" width="480" height="272" loading="lazy"></a>
    </td>
    <td width="50%" align="center">
      <a href="docs/images/vita-title-menu.jpg"><img src="docs/images/previews/vita-title-menu.jpg" alt="Title menu" width="480" height="272" loading="lazy"></a>
    </td>
  </tr>
  <tr>
    <th width="50%" align="center">Story reading</th>
    <th width="50%" align="center">Story menu</th>
  </tr>
  <tr>
    <td width="50%" align="center">
      <a href="docs/images/vita-reading.jpg"><img src="docs/images/previews/vita-reading.jpg" alt="Story reading" width="480" height="272" loading="lazy"></a>
    </td>
    <td width="50%" align="center">
      <a href="docs/images/vita-story-menu.jpg"><img src="docs/images/previews/vita-story-menu.jpg" alt="Story menu" width="480" height="272" loading="lazy"></a>
    </td>
  </tr>
  <tr>
    <th width="50%" align="center">Story chart</th>
    <th width="50%" align="center">Settings</th>
  </tr>
  <tr>
    <td width="50%" align="center">
      <a href="docs/images/vita-story-chart.jpg"><img src="docs/images/previews/vita-story-chart.jpg" alt="Story chart" width="480" height="272" loading="lazy"></a>
    </td>
    <td width="50%" align="center">
      <a href="docs/images/vita-settings.jpg"><img src="docs/images/previews/vita-settings.jpg" alt="Settings" width="480" height="272" loading="lazy"></a>
    </td>
  </tr>
  <tr>
    <th width="50%" align="center">CG gallery</th>
    <th width="50%" align="center">Music room</th>
  </tr>
  <tr>
    <td width="50%" align="center">
      <a href="docs/images/vita-cg-gallery.jpg"><img src="docs/images/previews/vita-cg-gallery.jpg" alt="CG gallery" width="480" height="272" loading="lazy"></a>
    </td>
    <td width="50%" align="center">
      <a href="docs/images/vita-music-room.jpg"><img src="docs/images/previews/vita-music-room.jpg" alt="Music room" width="480" height="272" loading="lazy"></a>
    </td>
  </tr>
  <tr>
    <th width="50%" align="center">PS Vita bubble</th>
    <th width="50%" align="center">LiveArea</th>
  </tr>
  <tr>
    <td width="50%" align="center">
      <a href="docs/images/vita-home.jpg"><img src="docs/images/previews/vita-home.jpg" alt="PS Vita bubble" width="480" height="272" loading="lazy"></a>
    </td>
    <td width="50%" align="center">
      <a href="docs/images/vita-livearea.jpg"><img src="docs/images/previews/vita-livearea.jpg" alt="LiveArea" width="480" height="272" loading="lazy"></a>
    </td>
  </tr>
</table>

## Installation

[PSVitaAlive store listing](https://vegettosan.github.io/PSVitaAlive/app.html?title_id=BGHD00001)

1. Download `tsukihime-classic-vita-engine` from a successful [GitHub Actions build](https://github.com/ATSPwang618/oldtsik-vita/actions/workflows/vita-build.yml). It contains `blueglass-native.vpk` and its matching JSON manifest. The VPK includes two title videos, four startup logos, a custom LiveArea, and the digital manual.
2. Extract **BlueGlassHD 2.2.1 for Windows** and **unpatched ONS Tsukihime v1.4**. Download the full repository, then run the commands below from its root ([guide in Chinese](docs/user-data-and-release.md)).
3. Install the VPK (bubble name: `Tsukihime-2000`). Copy the PAK without extracting it to `ux0:data/Tsukihime-classic/Tsukihime-classic.pak`. Keep the neighboring `saves/` directory when updating.

**Chinese, English and Japanese are included by default.** The pipeline includes the Hawkwin v0.97 Chinese revision, English and Japanese scripts and four fonts. Switch UI and story language under Settings → Controls on the title screen. Each language has separate saves.

```powershell
python -m pip install -r vita_asset_pipeline/requirements.txt
python -X utf8 -m vita_asset_pipeline --blueglass "old-game/BlueGlassHD-2.2.1-win" --ons "old-game/月姬 v1.4"
```

`dist/psvita/player-build/Tsukihime-classic/Tsukihime-classic.pak`

## Documentation and licensing

[Documentation index](docs/README.md) · [VitaDeck logging (Chinese)](docs/vitadeck-logging.md) · [Compatibility and test coverage](docs/compatibility.md) · [MIT license](native/LICENSE) · [Third-party notices](docs/third-party.md)

Neither complete game, player saves, generated PAK files nor the private font-bundled VPK are provided. The engine’s MIT license does not cover the scripts or fonts. Please do not redistribute generated packs. Screenshots do not establish full hardware validation.
