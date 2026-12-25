# 月姬 Classic · PS Vita / Windows

**简体中文** · [日本語](README.ja.md) · [English](README.en.md)

> **上游项目：[En-nagakiro/BlueGlassHD](https://github.com/En-nagakiro/BlueGlassHD)。** 本项目在 BlueGlassHD 2.2.1 的基础上进行二次开发，以 Rust 重写运行时，PS Vita 使用原生 GXM，Windows 保留 SDL2。感谢 En-nagakiro 与 Blue Glass Engine Contributors。维护者：ATSPwang618。本项目不是 TYPE-MOON 的官方发行版。

保留《月姬》2000 年版的月夜标题与 NVL 全文阅读，重排掌机字体和菜单，支持实体按键、物语图谱、绘画与音乐鉴赏。Vita 版以 AvPlayer / GXM 处理标题背景视频；Windows 版也可读取同一份数据包。

> 原生后端迁移：Vita 默认构建已去除 SDL 依赖，实际游戏 ELF 接入 GXM、原生输入/音频与 AvPlayer。当前截图是此前版本的实机资料，**不作为新原生后端实机、性能或休眠验收证据**。Windows 继续使用 SDL2。详见 [迁移记录](docs/native-gxm-migration.md)。

## PS Vita 实机截图

以下为维护者提供的 PS Vita 实机截图，展示开场、剧情阅读、各功能界面，以及系统主屏幕上的气泡和 LiveArea。

<table width="100%">
  <tr>
    <th width="50%" align="center">开场</th>
    <th width="50%" align="center">标题菜单</th>
  </tr>
  <tr>
    <td width="50%" align="center">
      <a href="docs/images/vita-startup.png"><img src="docs/images/previews/vita-startup.jpg" alt="开场" width="480" height="272" loading="lazy"></a>
    </td>
    <td width="50%" align="center">
      <a href="docs/images/vita-title-menu.jpg"><img src="docs/images/previews/vita-title-menu.jpg" alt="标题菜单" width="480" height="272" loading="lazy"></a>
    </td>
  </tr>
  <tr>
    <th width="50%" align="center">剧情阅读</th>
    <th width="50%" align="center">物语选单</th>
  </tr>
  <tr>
    <td width="50%" align="center">
      <a href="docs/images/vita-reading.jpg"><img src="docs/images/previews/vita-reading.jpg" alt="剧情阅读" width="480" height="272" loading="lazy"></a>
    </td>
    <td width="50%" align="center">
      <a href="docs/images/vita-story-menu.jpg"><img src="docs/images/previews/vita-story-menu.jpg" alt="物语选单" width="480" height="272" loading="lazy"></a>
    </td>
  </tr>
  <tr>
    <th width="50%" align="center">物语图谱</th>
    <th width="50%" align="center">选项设置</th>
  </tr>
  <tr>
    <td width="50%" align="center">
      <a href="docs/images/vita-story-chart.jpg"><img src="docs/images/previews/vita-story-chart.jpg" alt="物语图谱" width="480" height="272" loading="lazy"></a>
    </td>
    <td width="50%" align="center">
      <a href="docs/images/vita-settings.jpg"><img src="docs/images/previews/vita-settings.jpg" alt="选项设置" width="480" height="272" loading="lazy"></a>
    </td>
  </tr>
  <tr>
    <th width="50%" align="center">绘画鉴赏</th>
    <th width="50%" align="center">音乐鉴赏</th>
  </tr>
  <tr>
    <td width="50%" align="center">
      <a href="docs/images/vita-cg-gallery.jpg"><img src="docs/images/previews/vita-cg-gallery.jpg" alt="绘画鉴赏" width="480" height="272" loading="lazy"></a>
    </td>
    <td width="50%" align="center">
      <a href="docs/images/vita-music-room.jpg"><img src="docs/images/previews/vita-music-room.jpg" alt="音乐鉴赏" width="480" height="272" loading="lazy"></a>
    </td>
  </tr>
  <tr>
    <th width="50%" align="center">PS Vita 气泡</th>
    <th width="50%" align="center">LiveArea</th>
  </tr>
  <tr>
    <td width="50%" align="center">
      <a href="docs/images/vita-home.jpg"><img src="docs/images/previews/vita-home.jpg" alt="PS Vita 气泡" width="480" height="272" loading="lazy"></a>
    </td>
    <td width="50%" align="center">
      <a href="docs/images/vita-livearea.jpg"><img src="docs/images/previews/vita-livearea.jpg" alt="LiveArea" width="480" height="272" loading="lazy"></a>
    </td>
  </tr>
</table>

## 安装

[PSVitaAlive 商店页面](https://vegettosan.github.io/PSVitaAlive/app.html?title_id=BGHD00001)

1. 从 [GitHub Actions 构建](https://github.com/ATSPwang618/oldtsik-vita/actions/workflows/vita-build.yml)的成功运行中取得 `tsukihime-classic-vita-engine`，内有 `blueglass-native.vpk` 和同名 JSON。两段标题视频、四张开场 logo、LiveArea 气泡与电子说明书已包含在 VPK 中。
2. 自备并解压两个目录：**BlueGlassHD 2.2.1 Windows 版**和**未打补丁的 ONS《月姬》v1.4**。下载完整仓库后，在根目录运行下方命令（[详细步骤](docs/user-data-and-release.md)）。
3. 安装 VPK（气泡名 `Tsukihime-2000`）。只把 PAK 复制到 `ux0:data/Tsukihime-classic/Tsukihime-classic.pak`，不要解压。更新时保留同目录下的 `saves/`。

**默认生成中／英／日三语包。** 仓库内置 Hawkwin v0.97 中文修正版、英文和日文脚本及四款字体。请在标题画面的「选项设置 → 操作」中切换界面与剧情语言，各语言存档独立。

```powershell
python -m pip install -r vita_asset_pipeline/requirements.txt
python -X utf8 -m vita_asset_pipeline --blueglass "old-game/BlueGlassHD-2.2.1-win" --ons "old-game/月姬 v1.4"
```

`dist/psvita/player-build/Tsukihime-classic/Tsukihime-classic.pak`

## 文档与授权

[文档索引](docs/README.md) · [VitaDeck 实时日志](docs/vitadeck-logging.md) · [兼容范围与验证记录](docs/compatibility.md) · [MIT 许可证](native/LICENSE) · [第三方声明](docs/third-party.md)

本仓库不提供两份完整游戏、玩家存档、生成的 PAK 或含本地字体的自用 VPK。脚本与字体的权利归各自权利人所有，不适用引擎 MIT 许可。请勿再分发生成的 PAK。截图不代表全部剧情、休眠恢复与长时间运行都已通过实机测试。
