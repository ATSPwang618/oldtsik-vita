# 项目架构与构建

本项目基于 [BlueGlassHD](https://github.com/En-nagakiro/BlueGlassHD) 二次开发。引擎、转换工具和玩家数据分别维护。

| 目录 | 职责 |
| --- | --- |
| `native/src/` | Rust 剧情 VM、存读档、资源解析和掌机 UI；Vita 与 Windows 共用主要逻辑。 |
| `native/platform/` | SDL2 媒体桥接、PAK 读取、Vita 生命周期、AvPlayer / GXM 和 LiveArea 素材。 |
| `native/thanks/` | 项目提供的两段标题视频和四张开场图。 |
| `vita_asset_pipeline/` | 四输入导入、剧本编译、补丁对齐、媒体转换与 PAK 生成。 |
| `tools/`、`tests/`、`native/tests/` | 构建入口、开发审计和回归测试。 |
| `.github/workflows/` | 构建公开 VPK 与 JSON 清单，作为 Actions 制品上传，不自动发 GitHub Release。 |

本地自用的资源、依赖缓存、验证记录和制品目录不进 Git，也不是公开工作流的输入。有关安装、四输入和本机含字体构建，见[资源生成和安装](user-data-and-release.md)。

## 从干净检出验证

安装 [Python 依赖](../vita_asset_pipeline/requirements.txt)并将 FFmpeg 放入 PATH。以下测试不需要玩家数据：

```sh
python -m unittest discover -s tests -p 'test_*.py'
cargo fmt --manifest-path native/Cargo.toml --all --check
cargo test --manifest-path native/Cargo.toml --locked --test core --test ui_polish_model
sh tools/test-title-video.sh
```

全量 Rust 集成测试和 `tools/verify-host.sh` 中的原版对照**另需隔离的本地数据及参考验证记录**，不能在裸克隆上直接当作公开测试运行。Windows 开发构建入口是 `tools/build-windows.sh`，使用已准备的 MinGW/SDL2 依赖；Vita 公开构建入口是 `sh tools/build-vita.sh --portable-ci`，环境与依赖以 [CI 工作流](../.github/workflows/vita-build.yml)为准。编译、封包检查和模拟器验证均不等于实机验收。

## CI SDK 路径检查

当前固定的官方 full 镜像将 SDK 安装在 `/usr/local/vitasdk`，工作流的 `VITASDK` 必须与之匹配；不要套用本地 WSL 的 `/opt/vitasdk`。原失败运行在依赖安装阶段检测了错误目录，随后报 `vdpm: package client is not executable: /opt/vitasdk/libexec/vdpm/pacman`，尚未执行项目编译。

`tools/check-vita-sdk.sh` 会检查 SDK 工具、目标平台 SDL 和静态链接依赖，以及 GXM 所需的 SDL 2.32.8 ABI。固定 full 镜像已有依赖，不在失败时临时运行 `vdpm` 改变依赖版本。检查会清除主机 `PKG_CONFIG_PATH` 的干扰。容器内路径与本机路径可不同，不能用本机交叉构建成功代替远端 Actions 结果。

维护检查：`python -m unittest discover -s tests -p test_vita_ci.py`。POSIX 夹具覆盖正确环境、错误根目录、错误 SDL 版本与缺失依赖；无需玩家数据。
