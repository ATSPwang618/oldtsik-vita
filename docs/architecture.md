# 项目架构与构建

本项目基于 [BlueGlassHD](https://github.com/En-nagakiro/BlueGlassHD) 二次开发。引擎、转换工具和玩家数据分别维护。

| 目录 | 职责 |
| --- | --- |
| `native/src/` | Rust 剧情 VM、存读档、资源解析和掌机 UI；Vita 与 Windows 共用主要逻辑。 |
| `native/platform/` | Windows SDL2 桥接；Vita 原生 GXM/system/audio/video、PAK 读取及 LiveArea 素材。 |
| `native/thanks/` | 项目提供的两段标题视频和四张开场图。 |
| `vita_asset_pipeline/` | 双输入导入、剧本编译、补丁对齐、媒体转换与 PAK 生成。 |
| `tools/`、`tests/`、`native/tests/` | 构建入口、开发审计和回归测试。 |
| `.github/workflows/` | 构建公开 VPK 与 JSON 清单，作为 Actions 制品上传，不自动发 GitHub Release。 |

本地自用的资源、依赖缓存、验证记录和制品目录不进 Git，也不是公开工作流的输入。有关安装、双输入和本机含字体构建，见[资源生成和安装](user-data-and-release.md)。

## 从干净检出验证

安装 [Python 依赖](../vita_asset_pipeline/requirements.txt)并将 FFmpeg 放入 PATH。以下测试不需要玩家数据：

```sh
python -m unittest discover -s tests -p 'test_*.py'
cargo fmt --manifest-path native/Cargo.toml --all --check
cargo test --manifest-path native/Cargo.toml --locked --test core --test ui_polish_model --test diagnostic_log --test frame_profile
sh tools/test-native-runtime.sh
sh tools/test-native-audio.sh
sh tools/test-native-video.sh
```

全量 Rust 集成测试和 `tools/verify-host.sh` 中的原版对照**另需隔离的本地数据及参考验证记录**，不能在裸克隆上直接当作公开测试运行。Windows 开发构建入口是 `tools/build-windows.sh`，使用已准备的 MinGW/SDL2 依赖；Vita 公开构建入口是 `sh tools/build-vita.sh --portable-ci`，环境与依赖以 [CI 工作流](../.github/workflows/vita-build.yml)为准。编译、封包检查和模拟器验证均不等于实机验收。

## CI SDK 路径检查

当前固定的官方 full 镜像将 SDK 安装在 `/usr/local/vitasdk`，工作流的 `VITASDK` 必须与之匹配；不要套用本地 WSL 的 `/opt/vitasdk`。原失败运行在依赖安装阶段检测了错误目录，随后报 `vdpm: package client is not executable: /opt/vitasdk/libexec/vdpm/pacman`，尚未执行项目编译。

`tools/check-vita-sdk.sh` 检查工具链、FreeType/libpng 静态依赖及 GXM、AvPlayer、Audio、输入、触摸、生命周期等原生导入库；不再读取 SDL 版本或下载/修补 SDL。构建前清除主机 `PKG_CONFIG_PATH`，固定 full 镜像不在失败时临时运行 `vdpm`。实际游戏 ELF 必须经 `verify-native-gxm.py --game` 检查后才能封装 VPK；它不是探针检查，也不代表实机验收。

默认 Vita 构建使用 `--no-default-features --features native-video --bin blueglass-native`；Windows 继续使用 `media`。SDK/包结构测试为 `python -m unittest discover -s tests -p test_vita_ci.py`。云端 Actions 尚需推送后实际运行，本地成功不能替代远端状态。迁移证据见[原生后端记录](native-gxm-migration.md)。
