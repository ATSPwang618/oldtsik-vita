# 月姬 Classic · PS Vita / Windows

**简体中文** · [日本語](README.ja.md) · [English](README.en.md)

> **上游项目：[En-nagakiro/BlueGlassHD](https://github.com/En-nagakiro/BlueGlassHD)。** 本项目在 BlueGlassHD 2.2.1 的基础上进行二次开发，以 Rust/SDL2 重写运行时并适配 PS Vita。感谢 En-nagakiro 与 Blue Glass Engine Contributors。维护者：ATSPwang618。本项目不是 TYPE-MOON 的官方发行版。

保留《月姬》2000 年版的月夜标题与 NVL 全文阅读，重排掌机字体和菜单，支持实体按键、物语图谱、绘画与音乐鉴赏。Vita 版以 AvPlayer / GXM 处理标题背景视频；Windows 版也可读取同一份数据包。

## PS Vita 实机截图

以下为维护者提供的 PS Vita 实机截图，展示开场、剧情阅读、各功能界面，以及系统主屏幕上的气泡和 LiveArea。

| 开场 | 标题菜单 |
| --- | --- |
| ![开场](docs/images/vita-startup.png) | ![标题菜单](docs/images/vita-title-menu.jpg) |

| 剧情阅读 | 物语选单 |
| --- | --- |
| ![剧情阅读](docs/images/vita-reading.jpg) | ![物语选单](docs/images/vita-story-menu.jpg) |

| 物语图谱 | 选项设置 |
| --- | --- |
| ![物语图谱](docs/images/vita-story-chart.jpg) | ![选项设置](docs/images/vita-settings.jpg) |

| 绘画鉴赏 | 音乐鉴赏 |
| --- | --- |
| ![绘画鉴赏](docs/images/vita-cg-gallery.jpg) | ![音乐鉴赏](docs/images/vita-music-room.jpg) |

| PS Vita 气泡 | LiveArea |
| --- | --- |
| ![PS Vita 气泡](docs/images/vita-home.jpg) | ![LiveArea](docs/images/vita-livearea.jpg) |

## 安装

1. 从 [GitHub Actions 构建](https://github.com/ATSPwang618/oldtsik-vita/actions/workflows/vita-build.yml)的成功运行中取得 `tsukihime-classic-vita-engine`，内有 `blueglass-native.vpk` 和同名 JSON。两段标题视频、四张开场 logo、LiveArea 气泡与电子说明书已包含在 VPK 中。
2. 自备并解压四份输入：**BlueGlassHD 2.2.1 Windows 版、Hawkwin v0.97 剧情文本修正补丁、指定字体目录、未打补丁的 ONS《月姬》v1.4**。在仓库根目录按[生成数据包指南](docs/user-data-and-release.md)运行 `python -m vita_asset_pipeline`。无需 VitaSDK；流水线在本地生成一个 `Tsukihime-classic.pak`，不上传原始文件。
3. 安装 VPK（气泡名 `Tsukihime-2000`）。只把 PAK 复制到 `ux0:data/Tsukihime-classic/Tsukihime-classic.pak`，不要解压。更新时保留同目录下的 `saves/`。

## 文档与授权

[文档索引](docs/README.md) · [兼容范围与验证记录](docs/compatibility.md) · [MIT 许可证](native/LICENSE) · [第三方声明](docs/third-party.md)

仓库不提供原版游戏数据、剧情补丁、玩家字体、存档或含本地字体的自用 VPK。请勿再分发生成的 PAK。截图不代表全部剧情、休眠恢复与长时间运行都已通过实机测试。
