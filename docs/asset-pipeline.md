# Tsukihime Classic Vita 资源流水线

可把整个 `vita_asset_pipeline/` 复制到另一位置，从它的上一级运行。需要 Python 3.11+、Git、包含 `libvorbis` 的 FFmpeg，以及同版本的 VPK 和 JSON 清单（本机自用包或项目构建工作流的无字体包，数据构建无需 VitaSDK）。

```powershell
python -m pip install -r vita_asset_pipeline/requirements.txt
python -m vita_asset_pipeline --blueglass "BlueGlassHD-2.2.1-win" --hawkwin "Hawkwin 补丁目录" --fonts "自备字体目录" --ons "月姬 v1.4" --engine-dir "release" --output "dist/psvita/player-build"
```

输出目录必须尚不存在。成功后其中有 `Tsukihime-classic/Tsukihime-classic.pak`、构建报告和数据校验清单。只复制 PAK，不需要解压。该步骤只验证 `--engine-dir` 中的引擎，不另行封包或复制 VPK；安装时用已验证的 VPK。新公开 VPK 自带首页视频、开场 logo、气泡和说明书，不是第五份玩家输入。源目录只读，流水线不生成存档。玩家存档由新版引擎在运行时写入 `ux0:data/Tsukihime-classic/saves/`；更新资源时请保留该子目录。完整安装步骤见同项目的 [资源生成和安装](user-data-and-release.md)。

| 模块 | 用途 |
| --- | --- |
| `cli`、`__main__` | 四输入预检、分步骤生成、隔离校验和交付。 |
| `story`、`hawkwin` | 原生剧本编译、文本修正覆盖。 |
| `assets`、`title`、`transition_masks` | 美术、音频、字体和转场资源转换。 |
| `validation`、`vpk` | 数据引用闭包与 VPK 白名单。 |
| `title_video` | 维护者打包 VPK 时检查项目视频，不参与玩家数据转换。 |
| `pak` | 写出 TSIPAK01 单文件容器（资源不做二次压缩）。 |
| `remake_cursor` | 可选：通过 `--remake-cursor` 从自备《月姬 R》数据导入光标。 |
