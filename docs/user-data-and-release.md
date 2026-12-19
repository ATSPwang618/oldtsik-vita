# PS Vita：用四份自备来源生成游戏数据包

[返回文档索引](README.md)

项目把引擎与专有游戏数据分开。**VPK 和素材转换工具由项目提供；四份游戏来源由玩家自行提供，转换只在本机运行。** 不需要上传原始文件，也不要分发生成后的游戏数据包。项目 VPK 自带两段首页视频、四张开场 logo、自定义气泡和电子说明书，玩家无需另找这些文件。

## 1. 准备四个目录

| 参数 | 自备目录 | 用途 |
| --- | --- | --- |
| `--blueglass` | `BlueGlassHD-2.2.1-win` | 从 `game/` 读剧本、图像、音频和基础字体；不启动原 EXE、不读取旧存档。 |
| `--hawkwin` | `Hawkwin 修正版 v0.97-剧情文本修正补丁` | 读取修正版 `0.txt`。 |
| `--fonts` | `老月姬标题使用字体` | 根目录下两份 `华康金文体W3-*.ttf`，以及 `其他字体/方正金陵 Bold.TTF`、`其他字体/方正细金陵 GBK.TTF`。 |
| `--ons` | `月姬 v1.4` | 读取未打补丁的原版 `0.txt`，用于匹配文本修正；不需要 `arc.nsa`、BGM 或旧存档。 |

请先解压这些目录，保留里面的目录结构。原版和补丁 `0.txt` 必须是两份不同的文件。Hawkwin 只导入可唯一对齐的文本与选项显示文字；未对齐项会写入报告，不会覆盖剧本跳转或分支。

## 2. 运行玩家入口

唯一的四输入入口是 `python -m vita_asset_pipeline`。运行目录应是 `vita_asset_pipeline/` 的上一级。只复制模块目录使用时，另备一个受信任的 VPK 和对应 JSON，并用 `--engine-dir` 指向它们。

使用 Python **3.11+**、Git 和支持 `libvorbis` 的 FFmpeg（`git` 和 `ffmpeg` 要在 `PATH`）。在仓库根目录执行：

```powershell
py -3 -m pip install -r vita_asset_pipeline\requirements.txt
```

本机已打包时，默认读取 `release/blueglass-native-local-fonts.vpk` 和同名 JSON。没有本机包的玩家可以使用[项目构建工作流](https://github.com/ATSPwang618/oldtsik-vita/actions/workflows/vita-build.yml)生成的制品 `tsukihime-classic-vita-engine` 的 `blueglass-native.vpk` 和 `blueglass-native.json`，放在独立目录后用 `--engine-dir` 指定。两种来源选一种即可。清单用于核对构建版本、PAK 支持和 SHA-256；流水线不会把 VPK 再复制到 `player-build/`。

```powershell
py -3 -m vita_asset_pipeline `
  --blueglass 'D:\MyOwnFiles\BlueGlassHD-2.2.1-win' `
  --hawkwin 'D:\MyOwnFiles\Hawkwin 修正版 v0.97-剧情文本修正补丁' `
  --fonts 'D:\MyOwnFiles\老月姬标题使用字体' `
  --ons 'D:\MyOwnFiles\月姬 v1.4' `
  --engine-dir 'D:\MyOwnFiles\BlueGlass-Vita-Engine'
```

默认输出为 `dist/psvita/player-build/`；如果已存在，用 `--output` 指定一个新目录。该入口不会读取仓库的 `native/local-data`，也不会把源文件、存档或失败的中间结果当成成品。成功输出：

```text
player-build/
├─ Tsukihime-classic/
│  └─ Tsukihime-classic.pak  # 唯一需要传到 Vita 的游戏资源文件
├─ build-report.json        # 含 PAK 大小和 SHA-256，留在电脑上
└─ reports/                 # 本地诊断报告，不复制到 Vita
```

需要使用支持 `TSIPAK01` 的新版 VPK 和对应 JSON。PAK 内含剧情、补丁、图片、字体、音频和资源清单，不含存档。游戏按索引直接读取，音乐流式读取；不用在 Vita 上解压。若想把自备《月姬 R》540p 原版动态光标也放进 PAK，可在上述命令额外加 `--remake-cursor 'D:\MyOwnFiles\TSUKIHIME-RE'`；不加则使用内置光标。

## 3. 安装到 PS Vita

1. 覆盖安装新版 VPK：本机用 `dist/psvita/blueglass-native-local-fonts.vpk`（与本地 `release/` 完全相同）；使用公开制品的玩家安装 `blueglass-native.vpk`。
2. 只把新版 `Tsukihime-classic.pak` 复制到 `ux0:data/Tsukihime-classic/Tsukihime-classic.pak`。旧散文件包可保留；新版优先读取 PAK，只有 PAK 不存在才回退到散文件。PAK 若损坏，应重新生成或传输，不会静默混用旧资源。
3. 存档、截图缩略图、全局进度和设置统一写到 `ux0:data/Tsukihime-classic/saves/`。更新数据包时只替换资源，不要删除或覆盖 `saves/`。

**从旧版升级：** 退出游戏并备份旧的 `ux0:data/blueglass-native/saves/`。如果新位置还没有存档，把旧的 `saves` 整个**复制**到 `ux0:data/Tsukihime-classic/`（不要套两层 `saves`）。如果新旧位置都有存档，先分别备份，不要直接合并或覆盖。新版不会自动迁移或改写旧目录。只安装了旧版数据包时仍能从 `ux0:data/blueglass-native/` 读取旧资源，但存档依然只写新位置。

Vita 首启或恢复默认设置时使用 `16:9 crop`。如果已保存 4:3 设置，可在「選項設置 → 畫面比例」调整，升级不会覆盖已有设置。

## 4. 维护者：本地只打一个自用 VPK

在配置好的 Linux / WSL 环境运行：

```sh
sh tools/build-vita.sh
```

仅维护者构建 VPK 时需要 FFprobe 和下列工具；玩家生成数据包不需要 VitaSDK 或 FFprobe。脚本使用 FFprobe、VitaSDK（含固定 SDL2 2.32.8、SDL2_image、SDL2_ttf 和 SDL2_mixer）、Rust `nightly-2026-05-28` 的 `rust-src`、`cargo-vita 0.2.2` 和 Python 3.11+。默认读取 `native/local-data/fonts/` 的四个本地字体和 `native/platform/livearea/` 的自定义气泡／说明书，可用 `BG_PRIVATE_FONTS_DIR` 和 `BG_PROJECT_LIVEAREA_DIR` 切换输入。开场另外读取 `native/thanks/logo-1.png` 至 `logo-4.png`（可用 `BG_STARTUP_LOGOS_DIR` 指定），图片只进 VPK，不进数据包，按编号每张淡入 1 秒、停留 2 秒、淡出 1 秒。首页另外从同目录读取 `普通标题.mp4` 与 `月蚀场景.mp4`（可用 `BG_TITLE_VIDEOS_DIR` 指定），只进 VPK，不改数据包；详见 [Vita 标题视频](vita-title-video.md)。只封装一次 `dist/psvita/blueglass-native-local-fonts.vpk`，然后把**同一个文件**和 JSON 清单同步到本地 `release/`。可以用 `BG_PRIVATE_OUTPUT` 和 `BG_VITA_OUTPUT` 修改两个本地输出目录。

本地 `release/` 不是 GitHub Release。两个目录里的自用 VPK 都包含本地字体和 LiveArea，不提交、不上传，也不部署到设备。剧情、游戏数据包美术、音频和存档不进 VPK；自用包仅额外携带明确指定的 LiveArea、字体、开场 logo 和首页视频。引擎标题 ID 仍是 `BGHD00001`。

公开 CI 独立运行 `sh tools/build-vita.sh --portable-ci`，从 `native/thanks/` 和 `native/platform/livearea/` 打包项目自带的界面素材，在 `dist/vita-ci/` 输出 `blueglass-native.vpk` 及同名 JSON。它不读取 `old-game/`、本地成品数据或 `release/`，不含字体、剧情、游戏数据包图像、音乐、存档或固件，也不自动发布 GitHub Release。封包检查和交叉构建都不等于 Vita3K 或实机验证。
