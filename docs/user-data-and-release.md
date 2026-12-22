# PS Vita：用两个游戏目录生成三语数据包

[返回文档索引](README.md)

## 1. 准备两个目录

从仓库下载完整源码（或完整复制 `vita_asset_pipeline/`），解压以下两个自备目录。示例放在 `old-game/`，也可通过参数指向其他位置。

| 必填参数 | 目录 | 程序读取的内容 |
| --- | --- | --- |
| `--blueglass` | `BlueGlassHD-2.2.1-win` | `game/` 下的原生剧本、图像、音频和基础字体。请选择 `game` 的上一级，不运行原 EXE。 |
| `--ons` | `月姬 v1.4` | 未打补丁的原版 `0.txt`。不需要 `arc.nsa`、BGM 或旧存档。 |

`vita_asset_pipeline/bundled/` 已包含三份脚本（含 Hawkwin v0.97 中文修正版）和四款字体。不要把中文修正版覆盖到 ONS 的 `0.txt`，也不要用编辑器转换随附脚本的编码或换行。输入版本、摘要或翻译覆盖不符时会停止，不会静默生成中文包。

<a id="trilingual"></a>
## 2. 运行玩家入口

准备 Python 3.11+、Git 及支持 `libvorbis` 的 FFmpeg，确保 `git`、`ffmpeg` 在 PATH 中。在仓库根目录执行：

```powershell
python -m pip install -r vita_asset_pipeline/requirements.txt
python -X utf8 -m vita_asset_pipeline --blueglass "old-game/BlueGlassHD-2.2.1-win" --ons "old-game/月姬 v1.4"
```

无需 VitaSDK、VPK、外部语言包或额外字体目录。输入只读，转换和校验都在本机进行。若目标目录已经存在，使用 `--output "dist/psvita/new-build"` 指向**不存在的新目录**，避免覆盖成品和玩家存档。成功后目录结构如下：

```text
dist/psvita/player-build/
├─ Tsukihime-classic/
│  └─ Tsukihime-classic.pak   ← 只把这一份数据文件复制到掌机
├─ build-report.json          ← languages、容器摘要、回读条目数和七份内置资源摘要
└─ reports/                   ← 校验、剧情编译、Hawkwin 导入和语言目录报告
```

固定容器格式 `TSIPAK01`，包含中文剧情与修正、`locale/en.json`、`locale/ja.json`、字体、图片、音频和资源清单。每个条目写入后按索引和 SHA-256 回读；报告中 `container.verified_entries` 应等于 `data_files`。无需解包，无需另传译文或字体。报告留在电脑上。不要分发生成的游戏 PAK。

- `--engine-dir DIR` 可选：核对受信任的 VPK 与同名 JSON 清单，不会复制或重打 VPK。未指定时 `build-report.json` 的 `engine` 为 `null`，不表示缺少资源。
- `--remake-cursor DIR` 可选：从自备《月姬 R》540p 资源导入动态光标。默认使用引擎内置光标，不需要第三份游戏。

从[同版 Actions 构建](https://github.com/ATSPwang618/oldtsik-vita/actions/workflows/vita-build.yml)获取 `tsukihime-classic-vita-engine` 的 `blueglass-native.vpk` 与 JSON。引擎与 PAK 分开安装。标题画面进入「选项设置 → 操作 → 界面与剧情语言」切换中文、英文和日文；剧情中请先保存并返回标题。各语言剧情存档独立，解锁共享。详见[三语对齐与验证](story-localization.md)。

## 3. 安装到 PS Vita

1. 覆盖安装新版 VPK：本机用 `dist/psvita/blueglass-native-local-fonts.vpk`（与本地 `release/` 完全相同）；使用公开制品的玩家安装 `blueglass-native.vpk`。
2. 只把新版 `Tsukihime-classic.pak` 复制到 `ux0:data/Tsukihime-classic/Tsukihime-classic.pak`。旧散文件包可保留；新版优先读取 PAK，只有 PAK 不存在才回退到散文件。PAK 若损坏，应重新生成或传输，不会静默混用旧资源。
3. 存档、截图缩略图、全局进度和设置统一写到 `ux0:data/Tsukihime-classic/saves/`。更新数据包时只替换资源，不要删除或覆盖 `saves/`。

**从旧版升级：** 退出游戏并备份旧的 `ux0:data/blueglass-native/saves/`。如果新位置还没有存档，把旧的 `saves` 整个**复制**到 `ux0:data/Tsukihime-classic/`（不要套两层 `saves`）。如果新旧位置都有存档，先分别备份，不要直接合并或覆盖。新版不会自动迁移或改写旧目录。只安装了旧版数据包时仍能从 `ux0:data/blueglass-native/` 读取旧资源，但存档依然只写新位置。

Vita 首启或恢复默认设置时使用 `16:9 crop`。如果已保存 4:3 设置，可在「選項設置 → 畫面比例」调整，升级不会覆盖已有设置。

## 4. 维护者构建

Vita 使用原生 GXM、输入、音频与 AvPlayer；Windows 使用 SDL。`sh tools/build-vita.sh --portable-ci` 在配有 VitaSDK、Rust nightly 与 FFmpeg 的环境生成公开引擎和 JSON，不打入脚本、字体、PAK 或存档。项目自带开场 logo、标题视频、气泡和说明书。`sh tools/build-vita.sh` 是维护者本机含字体打包入口，从 `native/local-data/fonts/` 读取处理后的字体，并把同一份 VPK 和清单同步至 `dist/psvita/` 与 `release/`，不作为公开制品上传。详见[构建说明](architecture.md)。构建测试不等于实机验证。
