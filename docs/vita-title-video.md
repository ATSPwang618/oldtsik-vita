# Vita 首页动态背景：AvPlayer → GXM

本次仅扩展首页背景，不替换标题按钮、华康金文体 W3-1、其他 UI 或标题音乐 08。参考仓库 `D:/AI-CODEX/tsik-vita/` 只用于阅读其解码器所有权和 GXM 提交方式，没有修改它。

## 使用和回退

- 普通首页循环 `native/thanks/普通标题.mp4`。
- 原有月蚀解锁条件满足后循环 `native/thanks/月蚀场景.mp4`；不修改通关记录或解锁规则。
- 使用现有「界面动画」开关。关闭动画或应用失焦时停止视频；回到首页/恢复焦点后按需重新打开。
- 离开首页、打开确认弹窗、退出应用时释放视频。确认弹窗仍使用现有 UI 截帧，不继续后台解码。
- 文件缺失、格式/分配/解码/渲染错误，或启动/输出帧等待超过 5 秒时，回到原有静态/轻量程序背景。失败的变体在本次启动内不反复重试。
- Windows 保持原有静态/轻量程序背景，不启用 CPU 软件视频播放；本次的 AvPlayer/GXM 视频功能仅用于 Vita。
- 视频为无声文件，不打开音频输出、不接管原生音频混音器，保留首页音乐 08。

## 资源与包体

本地构建前用 `vita_asset_pipeline.title_video` 和 FFprobe 只读检查两个视频：960×540、H.264 Main / Level 3.1、YUV420P、24 fps、limited BT.709、仅一个视频流、单文件不超过 16 MiB/60 秒。当前两个源文件各约 15.04 秒，原字节打包，不进行二次压制。

VPK 中新增：

```text
thanks/title-normal.mp4
thanks/title-eclipse.mp4
```

公开无字体 VPK 和本机自用 VPK 都自带两段视频、四张 logo、项目气泡和电子说明书。四张 logo 仍按原来的各 1 秒淡入、2 秒停留、1 秒淡出。公开构建不读取玩家数据和自备字体目录；自用字体包不上传。

不把视频复制到 `Tsukihime-classic` 数据目录，不重新生成数据包，不迁移或改写存档。只生成一份自用 VPK，再原样同步到 `release/`。

## 原生渲染和生命周期（2026-12-20）

Vita 正式构建改用直接 VitaSDK GXM，不再依赖 SDL、vita2d 或 vitaGL。AvPlayer 回调分配/文件读取由 `native/platform/system/video.c` 持有，限制 24MiB/96 槽；解码帧必须落在仍受控的 GPU 映射分配中。帧借用期间固定分配，释放回调延迟到 GXM 完成采样后执行；播放器 Close 失败会保留回调所有者，防止释放后使用。

GXM 直接以 YUV420P2/BT.709 描述符采样到自有纹理，使用 540 行有效画面输出到 960×544，不在 CPU 转换/上传整幅视频。`PaintOp::Video` 在 UI 清屏后、按钮前进入原来的离屏快照及过渡合成，不能绕过合成器直接覆盖屏幕。无新帧时复用自有缓存；离开首页或失焦会停止解码。

```sh
sh tools/test-native-video.sh       # SDK 类型 + 主机模拟调用、ASan/UBSan
sh tools/build-native-game.sh       # 实际游戏 ELF 及 --game 无 SDL 检查
sh tools/build-vita.sh              # 唯一自用 VPK；同字节同步 release
sh tools/build-vita.sh --portable-ci # 独立 CI 无字体制品；不进入自用发行目录
```

本次已完成主机模拟所有权/失败路径及实际 App 的 CPU 视频合成检查，并交叉链接实际游戏 ELF。**尚未执行新原生后端的 Vita3K、实机播放、颜色、性能或休眠验收。** 下文为旧 SDL 版本历史证据，不能沿用为新原生后端的运行验证。新包不会要求重新生成玩家 PAK；Windows 仍为 SDL 静态/轻量背景。

## 2026-12-18：Vita3K 首帧假超时修复与隔离验证

用户报告主界面只有静态图。已核对真实安装 eboot、两份 MP4 均与上一版 VPK 字节一致，且 `motion=true`，不是缺资源或动画开关未开启。

在项目 `native/validation/vita3k-video-diagnosis/` 中复制用户给出的 Vita3K 0.2.1.4087、固件和游戏素材，创建独立模拟器与全新测试存档。没有修改真实模拟器配置、安装或存档。

增加阶段诊断后复现日志为 `stage=get-frame callback_line=0 owner_line=326 bytes=12069010`，启动即回退。原因是 `bg_movie_draw` 先读取 `now`，`sceAvPlayerStart` 创建解码资源花费一段时间后，`start_movie` 把更晚的时间记为 `last_frame`；当首帧尚未到达，`now-last_frame` 在无符号整数中回绕成极大值，误判超过 5 秒。修复是在 Start 返回后重新读取 `now`。回归测试令模拟 Start 耗时 37 ms、首帧延后，普通时钟与 `UINT32_MAX` 回绕两种情况均先确认失败再修复通过。

最终 VPK 的 eboot 已在上述隔离实例实际运行：

- 普通标题和月蚀标题均输出 `frame=960x544` 的 AvPlayer/GXM 视频帧。
- 均观测到多次 `pts=15083->83` 的循环边界。
- 两种标题分别抓取间隔截图，顶部 960×380 的背景像素有明显差异，不依赖按钮闪烁来判断动画。
- 普通标题进入选项设置，再返回首页后重新出现 `Title video active`。
- 月蚀解锁只修改独立副本里的测试全局进度，未改用户真实通关记录。
- 保留阶段名、返回码、回调错误行及分配字节等失败日志，避免以后只看到无原因的静态回退。

截图/日志与完整性报告位于忽略的 `native/validation/vita3k-video-diagnosis/`，不进入 VPK。动画关闭/后台恢复等本轮未完成独立的模拟器画面验收，仍保留主机回归覆盖，不把它们混写为实测通过。

**尚需真机验证：** 循环接缝、YUV 排列/色彩、长时间稳定性、前后台恢复、反复进入退出首页、菜单响应，以及帧率/内存峰值/功耗。Vita3K 的硬解和 GXM 行为不能代替真机，不宣称零性能影响。
