# Vita 首页动态背景：AvPlayer → GXM

本次仅扩展首页背景，不替换标题按钮、华康金文体 W3-1、其他 UI 或标题音乐 08。参考仓库 `D:/AI-CODEX/tsik-vita/` 只用于阅读其解码器所有权和 GXM 提交方式，没有修改它。

## 使用和回退

- 普通首页循环 `native/thanks/普通标题.mp4`。
- 原有月蚀解锁条件满足后循环 `native/thanks/月蚀场景.mp4`；不修改通关记录或解锁规则。
- 使用现有「界面动画」开关。关闭动画或应用失焦时停止视频；回到首页/恢复焦点后按需重新打开。
- 离开首页、打开确认弹窗、退出应用时释放视频。确认弹窗仍使用现有 UI 截帧，不继续后台解码。
- 文件缺失、格式/分配/解码/渲染错误，或启动/输出帧等待超过 5 秒时，回到原有静态/轻量程序背景。失败的变体在本次启动内不反复重试。
- Windows 保持原有静态/轻量程序背景，不启用 CPU 软件视频播放；本次的 AvPlayer/GXM 视频功能仅用于 Vita。
- 视频为无声文件，不打开音频输出、不接管 SDL_mixer，保留首页音乐 08。

## 资源与包体

本地构建前用 `vita_asset_pipeline.title_video` 和 FFprobe 只读检查两个视频：960×540、H.264 Main / Level 3.1、YUV420P、24 fps、limited BT.709、仅一个视频流、单文件不超过 16 MiB/60 秒。当前两个源文件各约 15.04 秒，原字节打包，不进行二次压制。

VPK 中新增：

```text
thanks/title-normal.mp4
thanks/title-eclipse.mp4
```

公开无字体 VPK 和本机自用 VPK 都自带两段视频、四张 logo、项目气泡和电子说明书。四张 logo 仍按原来的各 1 秒淡入、2 秒停留、1 秒淡出。公开构建不读取玩家数据和自备字体目录；自用字体包不上传。

不把视频复制到 `Tsukihime-classic` 数据目录，不重新生成数据包，不迁移或改写存档。只生成一份自用 VPK，再原样同步到 `release/`。

## 渲染和生命周期

1. `native/platform/title_video.c` 使用 SceAvPlayer 硬件解码。READY 事件回调只置原子标志，UI 线程逐帧检查，不等待 READY 的睡眠循环。
2. 采用只读文件回调和 `sceIoPread`，不把整段视频加载到 RAM。只选择视频流，拒绝带音轨的替换素材。
3. 解码器最多申请 5 个输出帧缓冲。通用和解码纹理分配合计上限 24 MiB、最多 96 个分配记录；计入对齐开销。纹理使用 1 MiB 对齐的物理连续非缓存内存，并映射到 GXM。
4. 每次获得新帧，验证其指针位于仍被拥有的 GPU 映射分配中，然后建立 `YVU420P2_CSC1` 描述符。GXM 直接采样 YUV，不在 CPU 上转 RGB，也不调用 SDL 的 CPU YUV 上传接口。
5. 解码帧裁取已知的 960×540 有效图像，输出到一个独立 960×544 的 RGBA 背景缓存。其余 UI 帧复用该缓存。解码器可报告 540 或宏块补齐的 544 高度，均裁取前 540 行。
6. 为适配 SDL 驱动，另有一张使用 GXM 原生支持的 ABGR8888 格式的约 2 MiB 代理纹理（避免 SDL 为不支持的 RGBA8888 创建无驱动数据的包装纹理）；缓存也约 2 MiB。两者额外于 24 MiB 解码分配上限，总增量并不是零，SDL GXM 还会为渲染目标申请深度/模板缓冲等驱动资源，实际峰值需在设备测量。仅在获得新帧时更新缓存；20 ms 的取帧检查上限不等于强制 50 fps 解码。
7. 提交后 `SDL_RenderFlush` + `sceGxmFinish`，确认 GPU 采样完成，再恢复代理纹理原始描述符，之后才允许解码器回收帧。缓存避免每个 UI 帧都等待解码帧采样。
8. 正常 Close 成功后才释放回调所有者、剩余分配、文件和模块。Close 失败时禁用整个视频功能并保留一份有界所有者直到进程结束，不冒险释放仍可能被线程访问的内存。

## Vita 原生后台/休眠通知

SDL 2.32.8 的 Vita 事件泵本身不产生完整的 SDL 前后台事件，因此 `native/platform/lifecycle.c` 在 UI 线程注册 ScePower callback，每次输入轮询先 `sceKernelCheckCallback`，再检查原生覆盖层及休眠请求。callback 只锁存通知位，不关闭播放器、不执行 GPU 操作。原生状态转换优先于按键，复用既有的 15/16 暂停/恢复路径。

如果系统冻结 UI 线程前未能处理暂停通知，恢复通知会先补发一个停止 tick，再发恢复 tick，防止继续使用休眠前的视频帧。`_sceAppMgrGetAppState` 的 SDK 头文件未明确 version 契约；目前用 baseline 0 并仅在调用成功时读取覆盖层结果，失败时仍使用 power callback/休眠请求检测。通知时机、权限和该覆盖层查询仍需在真机确认，不宣称能够保证在系统冻结前完成清理。

## 为什么需要固定 SDL 源码

既有项目使用 SDL2 Vita GXM 渲染，并非 OpenGL。`tools/prepare-vita-gxm.py` 获取 SDL **2.32.8** 官方源包并核对 SHA-256：

```text
0ca83e9c9b31e18288c7ec811108e58bac1f1bb5ec6577ad386830eac51c787e
```

只编译该版本 GXM 驱动，并附加 `native/platform/title_gxm.inc`。所有内部类型从同一版本源码声明获得，不猜测 SDL 私有结构偏移；不改已安装的 VitaSDK/SDL 静态库。SDK 头文件版本不匹配时明确停止构建，升级 SDL 时需重新核对内部 ABI。Vita 的 `__VITA__` 定义关闭 SDL dynapi，和 SDK 静态链接约定保持一致。

源码缓存位于忽略的 `native/vendor-cache/`；展开缓存默认位于 Linux 用户缓存目录，可用 `BG_GXM_SOURCE_CACHE` 覆盖。每次展开前验证源包哈希，跳过无关的 Android 符号链接，拒绝路径逃逸。SDL 原始 zlib 许可保存在 `native/platform/SDL-LICENSE.txt`。

## 本地命令与验证边界

```sh
# 自用包；额外需要 FFprobe。输入可用 BG_TITLE_VIDEOS_DIR 切换。
sh tools/build-vita.sh

# 公开无字体引擎；内置项目界面素材，构建时需 FFprobe。
sh tools/build-vita.sh --portable-ci

# 主机模拟的解码器生命周期/分配/失败/文件读取测试（ASan + UBSan）
sh tools/test-title-video.sh

python3 -m unittest discover -s tests -p 'test_*.py'
```

模拟测试覆盖 READY 锁存、有符号高位句柄、帧缓存复用、变体切换、缺帧超时、失败后不反复初始化、失败 Close 保留所有者、内存预算、540/544 高度和越界读取；另外编译真实 `title_gxm.inc` 对接模拟类型，检查原生格式/包装纹理保护、裁切、失败时描述符恢复及 GPU finish 顺序；模拟 GXM 调用不证明纹理输出正确，也不能验证 SDL 内部 ABI。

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
