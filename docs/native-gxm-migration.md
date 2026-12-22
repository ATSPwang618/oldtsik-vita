# Vita 原生 GXM 迁移设计与验收

## 最新实机反馈（2026-12-20）：已可进入，补齐UI卡顿日志

用户确认上一份双缓冲/投影修复包不再黑屏、可以进入游戏；这证明该用户这次观察下显示入口恢复，不扩大为音频、所有场景、性能或休眠全部通过。用户也定位了两个VitaDeck实例导致的接收混淆；随后要求记录尚未覆盖的UI切换卡顿。

已补齐原生版默认限频采样：不用profile-ui文件，记录50ms以上完成帧及Page/tab/slot切换，每秒最多一条摘要，保留最慢帧四阶段耗时、事件数与原页面上下文，休眠边界排除。仅详细均值窗口继续可选。见 [VitaDeck日志](vitadeck-logging.md) 和 [性能字段/复测](vita-ui-performance.md)。这是可观察性增强，**不声称已优化卡顿**；新日志版仍待用户实机复测。证据在本地 `native/validation/native-gxm/ui-stall-logging-20261220/`。

## 前次实机问题定位（2026-12-20，历史）：黑屏／爆音

首次用户实机报告出现黑屏和爆音，不能沿用下文历史本地验收作为硬件正确性结论。已定位并为两处缺陷补充红绿测试：原生音频输出过早复用PCM（改为驱动持有的双缓冲），以及复用GXP对应投影矩阵的Z平移符号错误（改为+1）。补充少量GXM缓冲采样与音频首次非零输出诊断；日志通过异步队列，不阻塞UI传输。详见 [实机问题与复测方法](vita-native-hardware-troubleshooting.md)。候选构建和回归记录在本地 `native/validation/native-gxm/hardware-black-audio-20261220/`。**这两处修正尚无新实机通过证据；若仍异常继续排查，不能隐藏该反馈。**

修复候选VPK现已同步dist/release，SHA256 `9b19e1c26ce6748e94f1fd5d05aaca82874acdd51850c5cf427f9fe77786be1d`，仅eboot变化；原生177/兼容163/Python52及相关本地检查通过。**新包尚待实机复测，不能沿用旧包的本地“结项”来判定问题解决。**

## 前次本地迁移结项（2026-12-20，历史）：本地完成不代表实机通过

Vita 默认构建和 CI 已选择 `--no-default-features --features native-video --bin blueglass-native`，实际的既有 App/VM/UI 使用直接 GXM、原生系统输入/触摸/生命周期、原生音频和 AvPlayer；不再是仅能构建的 probe。Windows 仍选择 `media` / SDL。下面各阶段的“尚未接线”“默认未切换”“正式包未改”均是当时的历史记录，不能作为当前状态。

### 已完成的发行接线

- `tools/build-vita.sh` 在打包前对真正 `blueglass-native.elf` 执行 `verify-native-gxm.py --game`；SDK 前检不再要求 SDL，Vita 的 `media` feature 被拒绝。已移除旧 Vita SDL 下载/补丁/视频/生命周期入口，桌面所需实现保留在 `platform/desktop.c` 及 SDL 后端。
- 视频运行失败与缺少可选视频均记录告警并回退原静态画面，失败变体不逐帧重试；Close 失败仍安全保留固件回调所有者。缺少可选月姬 R 等待图标时保留原来的无素材光标。
- 缺数据恢复页无需玩家字体/PAK，也不会为了显示恢复页提前占用音频端口；真实音频在首个音频命令时初始化，失败明确上报。
- 已在独立目录用四项原始输入重新生成 TSIPAK01，剧情和 Hawkwin 覆盖内容相同、source_id 不变；现有玩家 PAK/存档不改，不要求玩家重制数据包。新包缺少非四输入的可选 R 光标时正常回退。
- VPK 增补全部锁定 Rust 依赖及原生平台库许可。独立复制的流水线从自己的静态许可清单验证引擎，不依赖开发者源码目录。
- 干净源码、不含 old-game/私有字体/玩家数据的公开 CI 路径已在本地 SDK 构建；这不是 GitHub Actions 远端执行证据。

### 最终本地检查

- 最终19组命令均返回0：原生 Rust/doc 套件176通过，旧 SDL 参考配置163通过，Python52项，以及C边界/ASan/UBSan、资源/系统/音视频专项、两个Clippy配置、fmt、真实游戏ARM和Windows SDL交叉构建。套件存在重叠，不能相加作为独立测试总数；有条件素材测试另行明确执行。
- 旧PAK与四输入新PAK，各35个真实App严格对照样本（包括18页面、正文、宽高比、6设置页和7动画采样），沿用逐通道阈值3，超阈值像素为0；这仍是CPU参考光栅，不是GXM实机画面。
- 实际游戏ELF为3,386,168 bytes，无禁止后端接口；VPK中的eboot与对应SELF相同；再次按正式打包入口在独立目录重建，VPK逐字节相同。干净公开构建与当前120份生产源码/构建/流水线/许可文件逐字节核对相同（不含文档更新、测试夹具与工作流YAML；CI工作流另有契约检查）。
- 本地Git镜像main已保护性同步，20条旧Vita SDL路径备份后移除；未自动提交、推送或部署。源码主工作区仍不是Git checkout。

### 当前唯一自用配置

`dist/psvita/blueglass-native-local-fonts.vpk` 与 `release/blueglass-native-local-fonts.vpk` 已更新为相同原生包；气泡为 **Tsukihime-2000** / `BGHD00001`。SHA256：

```text
3830c57ef6f07a96d2ed21f19709589b89cd3b763a814f2b8ba48614d4a3fb16
```

包内包含既定四份字体、四张 logo、两段无声首页视频、气泡/说明书及许可，不包含剧情/游戏 PAK、玩家存档或固件模块。之前可用包保存在本地验证归档而不是作为第二种正式包发行。

### 证据及必须保留的边界

最新发行/四输入/干净构建与逐项审计证据在本地 `native/validation/native-gxm/release/`（`verification.json`、`completion-audit.md`、`NEXT.md`）；最终重复检查位于其 `final-audit/`。这些目录含本地验证产物，被 Git 忽略，不随源码发布。按阶段的验证记录保留原时间和范围，不把早期探针结果改写为实际游戏验收。

**本次原生版本没有新的 Vita3K 或实机执行证据。** 画面/字体/颜色、实体按键与触摸、视频播放与循环、音频听感与延迟、实机存读档、挂起恢复、帧率/内存/长时间稳定性均待用户实机验收。旧 README 实机截图是 SDL 时期历史展示，不是本次原生版本的验收。

GXM 仍有保守 finish 屏障；主机批次/分配检查不证明帧率提高。音频解码库的所有内部堆分配不受一个全局限额约束；若固件音频输出调用永久不返回，等待工作线程退出可能受阻。本地模拟失败检查不构成这些设备行为的证明。未推送、未部署、不自动提交。

---

## 阶段历史（下列状态仅在各阶段当时有效）

## 已批准范围

Vita 最终完全移除 SDL2/SDL_image/SDL_ttf/SDL_mixer，Windows 保留现有 SDL 后端；共用 Rust VM、菜单和布局、输入语义、存档与 TSIPAK01 数据包协议。不重新设计 UI、不重新分发游戏数据、不承诺未经实机测量的帧率。

这不是把现有 SDL GXM 驱动改名：Vita 原生分支必须直接调用 VitaSDK GXM，不链接 SDL、vitaGL 或 vita2d 运行库。允许成熟的图片、字体、音频解码库以及小型 C FFI，Rust 负责可测试的批次与资源调度。

## 阶段 1：独立、可验证的绘制核心（已落地的基础切片）

- Rust CPU 命令编码：顶点、同状态相邻合批、矩形/圆角、纹理、精确矩形裁剪、颜色及透明度；有界容量，拒绝 NaN/无效尺寸，失败时不产生半个图元。
- C VitaSDK FFI：GXM 初始化、环形缓冲、显示队列、显示缓冲、着色器注册、RGBA 纹理、离屏目标、批次绘制及生命周期清理。
- 验证程序不读玩家数据、不写存档，使用程序生成的棋盘纹理和几何图元；仅交叉构建独立 ELF，不替换当前游戏 VPK，不创建第二个发行 VPK。
- 初始 GPU 生命周期采用保守的提交前 finish 屏障，确保复用顶点和读写纹理安全。它是正确性基线，不是最终流水线性能方案；不能声称此版本已经提速。
- 嵌入两份 SDL 2.32.8 上游公开 GXP 着色器，保留其 zlib 许可与来源/哈希。这是着色器资产复用，不是 SDL 运行时依赖；不使用或分发 Sony 着色器编译模块。

## 后续阶段（阶段 1 完成不等于完成移植）

2. 直接读取现有 PAK、PNG 解码与 FreeType 字形图集；实现现有字体回退、字距、baseline、轮廓和渐淡。实测 atlas 内存与上传次数。
3. 对接现有 `platform::Media` 渲染 ABI，迁移全部 UI、转场目标及恢复语义。按页比较独立数据截图，确保标题/正文/画廊/图谱/设置/存读档无功能删减。
4. 迁移按键/触摸/计时、资源流、音频解码混音及输出、VitaDeck、444/222/222/111 MHz 时钟请求与生命周期；Windows 不受影响。
5. 迁移 AvPlayer 纹理帧所有权和同步；通过异常与恢复测试后再减少同步。完成所有功能才切换游戏默认后端、CI 和正式 VPK 构建，移除 Vita 对 SDL 的旧构建入口。

## 最终验收门槛

- Vita 游戏 ELF 符号和依赖不含 SDL/Mix/TTF/IMG 接口；构建不下载或补丁化 SDL 渲染源码。
- 四输入流水线、原 PAK、全局进度、玩家存档和所有字体选择兼容；原始输入与已有存档保持不动。
- 主机批次和裁剪测试、资源所有权/失败路径、已有 VM/存档/UI 测试通过；构建通过不能替代显示/音频/触控验证。
- 实机确认画面、音频、按键、触摸、休眠、长时间运行和内存；性能比较固定场景、存储、频率与采样条件，不把 Vita3K 时间当实机成绩。
- 保留当前可用 VPK，未经用户要求不推送、不部署。阶段进展与未完成项明确记录。

## 阶段 1 本地验证入口与当前状态

```sh
sh tools/test-native-gxm.sh
sh tools/build-native-gxm-probe.sh
```

独立编译入口为 `native-gxm` Cargo feature 和 `native-gxm-probe` binary。它与 `media` feature 互斥，避免把 SDL 绘制器偷偷链接进去。输出到独立缓存 `~/.cache/oldtsik-native-gxm-vita/`，检查报告在 `native/validation/native-gxm/elf-verification.json`；不生成 VPK，不改 `dist/` 或 `release/`。host 可以测试命令契约，但不会初始化 GXM。

当前图元编码包括：RGBA 颜色、白像素填充、纹理、alpha/replace/add 混合、nearest/linear 过滤、精确矩形 clip/UV 插值、与既有 moonlit 面板一致的圆角条带。仅相邻且纹理/混合/过滤完全兼容时合批，不重排透明图层。最多 8192 quads/帧，64 个纹理槽，纹理与离屏深度内存合计预算 32 MiB（还需另计显示缓冲、驱动上下文、顶点/索引和CPU缓存）。

探针只绘制程序生成的棋盘图、离屏贴图和现有面板几何，最多运行 600 帧，×可提前结束。它不是游戏主界面，也未显示实际金陵/华康字体。没有自动部署或在设备上执行，因此画面、显示队列、色彩和驱动兼容仍需实机确认。

资源测试使用真正 VitaSDK 头文件声明和假的主机 SDK 函数，在 ASan/UBSan 下逐个注入初始化错误，检查释放、重复打开、过期纹理、预算、读写反馈环及失败后关闭 scene。此测试只证明代码路径/所有权约束，不模拟 GPU。设备退出遇到显示队列/屏幕解绑失败时保留一个有界设备实例到进程退出，不冒险释放仍被 scanout 引用的内存。

**阶段 1 完成也不切换游戏默认后端。** 正式游戏 VPK 仍为原 SDL 版本；下一阶段首先实现 PAK/PNG 与字形图集，再接现有 UI ABI，音频和 AvPlayer 未迁移前不能宣称去 SDL 已完成。

本轮本地结果：8 项绘制编码测试、C FFI 边界测试、69 个初始化失败点和 12 个纹理失败点的资源回收测试通过；包含新编码测试的原有媒体后端全量 Rust 回归 111 项、Python 45 项通过。探针 ARM ELF 的符号检查无 SDL 系列或 GL wrapper；这些不等于实机画面或性能验收。现有 `dist/psvita` 和 `release` 自用 VPK 的 SHA-256 前后保持不变。


## 阶段 2：独立资源与字体链路（2026-12-19）

本阶段实现的是 **原生资源服务与独立探针**，不是已经能替代正式游戏的后端。正式构建、Windows SDL 后端、现有 UI 与 VPK 均不切换。无部署、无实机帧率结论。

### 已落地的服务

- `pak::Data::stream` 对现有 `Tsukihime-classic.pak` 条目提供独立的只读 seek 游标；限制在条目内，不解包、不接触存档。不新增数据格式。
- 直接调用 libpng 解码 RGBA PNG，压缩输入上限 16 MiB、解码输出上限 32 MiB、单边上限 4096；先检查尺寸再分配 Rust 输出。
- FreeType 通过有界回调读取字体，不把整份中文 TTF 常驻复制到内存。提供 Unicode 覆盖查询、逐字符回退、advance/kerning、baseline/ink extent、字距与 0–4 px 描边。字号支持 8–96 px。
- 字体 ID 与现行资源一致：正文/UI 优先 `jinling-bold.ttf`，次选 `jinling-fine.ttf`；标题使用 `jinwen-title*.ttf`。Vita 优先读取 `app0:fonts` 中自用 VPK 的四个本地字体；无该文件时读取用户数据包。回退按字符进行，不因一个缺字替换整行字体。最终没有字形时使用可读字体的 `.notdef`。
- 图集按字体/字号/描边/字符分别缓存。页内追加、1 px 透明隔离边，不覆盖已编码字形；显式报告容量不足。本阶段初版尚无跨帧淘汰；下文补充了整帧作用域回收。仍不能据此把探针当作完整正文或游戏后端交付。
- GXM 支持经过边界验证的纹理区域更新；更新/释放前先等待 GPU，拒绝目标纹理、白像素、过期 ID、错误长度与越界请求。每个脏页合并为一次区域上传，不逐字上传。
- `TextCache` 在字体/描边准备与所有上传成功之后才向帧追加文字命令。描边先于填充，字形按 baseline 定位；颜色和 50% 淡化使用顶点色/alpha，不另建字形。相邻兼容字形沿用既有 encoder 合批规则。字体按原生像素栅格化并使用 nearest 采样；不代表已经完成与旧 SDL_ttf 的逐像素比较。

默认探针图集为 512×512、最多 4 页：CPU alpha 最大约 1 MiB，GPU RGBA 最大约 4 MiB，单次全页 RGBA 暂存最多 1 MiB。另计 PNG 输入/输出、FreeType 内部分配、字体/指标缓存和 GXM 显示资源；这些不是全进程实测峰值。现有 32 MiB 纹理/离屏深度预算仍然生效。初版保守 finish 同步尚未优化，不据此宣称更快。

### 构建、测试与本地检查

在有 VitaSDK、FreeType/libpng 开发包与既有 Rust 工具链的 Linux/WSL 环境中：

```sh
# 合成原创字体/PNG、PAK、图集、CPU命令与 C sanitizer 测试
sh tools/test-native-gxm.sh

# 不读游戏资源的几何探针（保持独立入口）
sh tools/build-native-gxm-probe.sh

# 加入 libpng/FreeType 的只读资源探针；仍只构建 ELF，不打包/部署
sh tools/build-native-gxm-probe.sh --assets

# 可选真实用户数据检查：仅读取，无存档访问，无画面/GPU验证
BG_NATIVE_ASSET_ROOT=/path/to/Tsukihime-classic \
cargo test --manifest-path native/Cargo.toml --locked --features native-assets \
  --test native_assets local_player_assets -- --ignored --nocapture
```

`native-assets` 是资源服务 feature，可单独在 Linux 主机测试。`native-gxm,native-assets` 生成资源探针，始终不启用 `media`。不要使用 `--all-features`：原生 GXM 与 SDL `media` 是刻意互斥的。新资源测试绑定暂未适配 Windows pkg-config；正常 Windows 游戏仍使用既有 SDL 构建，不受这个可选 feature 影响。

资源探针默认从 `ux0:data/Tsukihime-classic` **只读**加载 `gui/title.png` 和现有字体，也可通过进程首个参数指定目录。仅用于检验 PNG、标题/UI 字形、baseline/描边、50% 前文淡化和缓存日志，依旧是程序化测试布局，无游戏剧情、音频或视频。缺少资源会明确记录错误并退出，不把纯几何显示伪称为资源验证成功。此轮没有在设备上启动它。

资源探针 ELF 缓存与几何探针共用独立的原生构建缓存；两种模式需重新执行对应构建，不能假定同名缓存 ELF 一直是上一种模式。阶段报告分别位于 `native/validation/native-gxm/` 与其 `assets/` 子目录，文件大小/哈希仅描述对应检查时的输出。

本地只读 PAK 检查已验证标题 face=7、正文 face=4，960×544 的标题 PNG 可解码；四种字号与描边共栅格化 272 个键、使用两页图集，重复相同文字时没有额外字体读取或栅格化。该结果仅证明本地 CPU 资源链路，不是实机字形显示、全部汉字覆盖、全剧情或性能验收。公开测试仅带本项目原创几何 TTF/PNG，不带用户金陵/华康字体或游戏资源。

### 下一阶段门槛

整帧 atlas 回收已补齐，下一步完成现有 `platform::Media` 绘制 ABI 适配和 UI/转场/文字截图对照，再迁移音频、触控/按键、生命周期、时钟/VitaDeck 与 AvPlayer。所有功能和实机验收完成前，保留现有可用 VPK，不切换默认后端与 CI，也不删除旧 SDL 游戏链路。


## 阶段 2 补充：整帧字形回收与编码作用域

`TextCache::encode_frame` 新增受约束的完整帧编码入口，`ReadyTextFrame` 持有可变缓存借用直到提交/释放。上一帧 guard 存在时不能再借用同一缓存编码或回收；编译失败测试约束此条件。低层 `draw` 保留用于无回收的测试/适配，但一个缓存实例不能混用 scoped/unscoped 两条路径，避免外部 `Encoder` 仍引用缓存时被回收。不要把 guard 的顶点/批次复制为可长期重放的缓存；持久 UI 应缓存布局或独立离屏纹理，而不是含 atlas UV 的旧文字命令。

仅当 atlas 因页/条目容量耗尽，才丢弃**整份尚未提交**的帧命令，清空 CPU 字形键和页布局，然后从同一个只读 UI 快照重建一次。GPU 图集纹理保留、按页全量更新，不增加第二套纹理；`ngxm_texture_update` 的 finish 屏障保护前一帧仍在 GPU 上的读取。当前帧可见集合本身超限时，第二次失败明确返回错误，不无限重试、不显示半帧。字号超限、图片或上传错误、命令容量等不触发无关缓存回收。

重建闭包只编码画面，**不可**轮询输入、推进 VM/时钟、修改存档、播放音频或推进动画状态，因为容量重试时它可能执行两次。输入/动画更新先发生一次，再以固定快照编码。帧内文字/几何错误会被锁存，即使上层忽略某个 `Result`，该帧也不会被发布。

有界顶点/批次 Vec 在 guard 释放后回收供下一帧使用，避免每帧新建约 800 KiB 命令缓冲。CPU atlas 页数不超过配置上限；GPU 保留历史最高页数（同样不超过上限），因此日志中的当帧 CPU 页数不代表 GPU 只保留了这些页。

本地验证覆盖：300 帧合成字形压力、多次整帧重建、容量超限最多重试一次、几何重放不重复、错误锁存、上传失败保留脏页、命令缓冲复用、禁止混用接口，以及上一帧借用未释放的编译失败测试。另以用户本地 PAK 的真实标题/正文字体做 240 帧 **CPU** 压力检查：标题 face=7、正文 face=4，128×128、3 页测试预算下回收 29 次，最多创建 3 张图集纹理；该小尺寸预算刻意制造回收压力，非正式游戏参数和 GPU 性能成绩。原生探针已改用这条整帧入口，仍只构建独立 ELF，不替换现有 VPK。

### 现行 UI 接口对接盘点（尚未接线）

| 现行接口 | 原生链路接入点 / 注意事项 |
| --- | --- |
| `clear` / `rect` / `line` / `clip` | `Encoder` 的 clear 色、fill、set_clip；旧 SDL 水平线包含末端像素，不能直接漏掉一个像素 |
| `text` | 旧入口是文字顶端坐标，转为该首选字体 ascent 后的 baseline；不能直接当 baseline 用 |
| `baseline_text` / `text_midline` | 原生 FreeType baseline 和 ink 上下界；旧 midline 使用字体坐标，需注意 Y 轴方向、负数取整与无墨迹空格 |
| `width` / `story_width` | 逐字符回退与 kerning/advance 要与最终绘制完全一致；现有 SDL_ttf 尾端墨迹宽度差异仍需对照 |
| `story_glyph` / `reading_veil` / `wait_cursor` | 单字顶端/描边/alpha、正文遮罩和动态光标资源分别适配，不能把 UI 字距硬套给正文排版 |
| `image` / filters / shake | 原生 PNG 纹理、缩放/视口/色彩处理；图片缓存与效果 shader 仍需补齐 |
| `ui_begin/end` / `transition_*` | 离屏目标与模态/全页快照；不跨帧重放已回收 atlas 的文字 UV |
| `present` / audio / title movie / input | 属于后续平台与多媒体迁移，不以静默空实现伪装成功 |

本轮未修改上述正式 `platform::Media` 实现，不改变窗口版行为。独立验证证据位于 `native/validation/native-gxm/frames/`；它不是实机显示、长期全剧情或性能验收。


## 阶段 3 第一片：Media 基础绘制适配（2026-12-19）

`native/src/native_assets/ui.rs` 的 `NativeUi` 是现有 `Media` 绘制参数到 scoped native commands 的适配器，不是第二套 UI 风格，也不是已经替换了整个 `platform::Media`。这轮只把独立资源探针接入适配器；`App`、菜单、VM、Windows 和正式 Vita 构建入口仍不切换。

### 已实现的对应语义

- `clear`：以 replace 混合覆盖整面，忽略当前 clip，但保留 clip 供后续绘制；不重排或删除其他图元。
- `rect`、`line`、`rounded`、`clip`：复用 encoder 的几何和相邻合批；SDL 水平线包含终点，所以 `line(w)` 实际覆盖 `abs(w)+1` 像素；负 w 按旧接口反向绘制，不把有效线段误判为负矩形。圆角仍是已有 moonlit 面板的条带算法，不增加 blur 或额外背景目标。
- `text` 是顶端坐标，先换算为首选字体的 ascent，再走 baseline；`baseline_text` 保持传入基线；`text_midline` 转换向上/向下坐标约定，并保留 C 的整数除法规则。
- 常规 UI face 0/1 仍映射金陵；标题 face 7 使用华康备用体。`title_highlight` 使用现有深蓝描边和暖金填充，不重做按钮。
- `story_glyph` 接受原始正文偏好字体 ID、单个 Unicode scalar、基线、描边和 alpha；不对正文强套 UI face 映射。`story_width` 与该单字的绘制布局一致。正文行分割、字距、行距仍由既有阅读排版负责。
- 图片 `image` 支持原接口 mode 0/1/2（stretch / contain / cover），保留中间尺寸和居中的整数截断。纹理由调用者保持所有权到 `ReadyTextFrame` 提交完成，不在适配器里凭空延长生命周期或启动异步加载。
- 适配接口字号按旧 `open_font` 限制钳制到 8–63；独立 FreeType 原始接口仍支持 8–96。颜色、纹理、模式、负尺寸等错误显式返回并锁存，不能因为忽略一次 `Result` 就提交半帧。

### 测量偏差修复与主机差分证据

最初将 `advance` 相加当作 UI 宽度，对本地字体的少数英文组合少算了 1 px。复现后对照旧 SDL_ttf 宽度规则，补上负左边距的起点补偿和最后一个字形超出 advance 的墨迹范围；度量和实际绘制使用同一组位置。普通带 tracking 的原生正文/字形 API 保持独立，没有全局改变所有文本布局。

新增 `native-overhang.ttf` 是本项目原创几何测试字体的衍生文件，仅改变 A 的 advance/bearing；不含用户字体。它刻意制造负边距与重叠，使错误能够在公开测试中复现，而不是依赖本地商业字体。

```sh
# 无 SDL 原生编码测试、C ASan/UBSan 和编译期生命周期约束
sh tools/test-native-gxm.sh

# Linux/WSL 主机差分：只有作为旧参考的 Media 链路使用 SDL
# 该 feature 组合不包含 native-gxm，不用于 Vita ELF 构建
sh tools/test-native-ui-compat.sh

# 可选：只读用户自备数据，检查本地华康/金陵指标
BG_NATIVE_ASSET_ROOT=/path/to/Tsukihime-classic sh tools/test-native-ui-compat.sh

# 严格逐通道门槛：目前会在故意重叠的 AV 测试上失败，见下方限制
sh tools/test-native-ui-compat.sh --strict-pixels
```

主机差分使用**未修改的现行 SDL Media**，不是两份共享同一测量函数的相互比较：98 个合成字体宽度案例（含旧字号钳制）、11 个顶端/基线/标题/正文栅格化案例。原生侧将真实 FreeType atlas 与已编码四边形送入一个测试用 CPU nearest 采样器；旧侧使用 SDL 软件驱动输出临时 PNG，然后比较。测试 PNG/字体都在独立临时目录，结束清理，不读取或写入玩家存档。

这组案例的可见轮廓/坐标检查通过；8 个不涉及多字重叠的案例，通道误差至多 3。**其余 3 个刻意重叠 AV 案例未通过严格通道一致性**：旧 SDL_ttf 的 caption 表面以 OR 合并重叠 alpha，新逐字 quad 使用 source-over；本地记录的最大通道差为 42、42、38。普通检查明确输出差异，`--strict-pixels` 将它升级为失败。不得将普通检查通过表述为逐像素通过，也不能据此完成最终 UI 验收。必须在正式切换前选择并验证兼容合成策略，不通过放宽轮廓测试或删掉失败入口隐藏差异。

可选本地检查完成 48 组真实华康/金陵宽度与 midline 对照，覆盖 18/24/32/48 px、中文标点与英文样例。它不检查全部字形/所有页面，也不代替实际 GPU 和实机画面。

现阶段证据在 `native/validation/native-gxm/ui/`：主机参考源码仅下载到这个忽略目录作为语义核对，不复制到发行源码；记录其来源版本 SDL_ttf 2.22.0 和 SHA-256。原生探针仍仅生成独立 ELF，并执行无 SDL 系列符号检查。

### 仍未接线的部分

正式 `platform::Media` 选择与 App 页面接线、路径到图片的有界缓存、stage 图片滤镜/luma、动态阅读遮罩/光标资源、离屏转场/模态快照、相互重叠 caption 的精确 alpha、完整页面截图对照仍待后续实现。音频、输入/触摸、时钟/生命周期、VitaDeck 和 AvPlayer 保持原计划，不能以空实现标记成功。继续保留现有正式 VPK 与用户数据。


## 持续目标推进：caption 合成修复与帧资源服务（2026-12-19）

本节为当前状态。上文“严格门槛失败”及 `ui/strict-pixels-known-gap.txt` 是修复前的历史证据，不代表仍保留跳过分支。当前测试对所有 11 个合成字形栅格案例执行相同的逐通道阈值（3），包括原先失败的重叠 AV；`--strict-pixels` 和普通入口现都执行该严格检查。

### 重叠 caption 覆盖图

- `native_assets/composite.rs` 只在同一旧 caption 表面／字体运行内，将实际相交的字形覆盖图按位 OR 合并。不同回退字体运行继续作为独立图层。只影响 UI caption 合成，不改变独立正文单字的逐字叠加语义。
- 非相交字形继续使用原字形 quads，不为每行文字无条件创建整行贴图。相交组按 atlas 的 `side-2` 分片，单次 alpha 暂存不超过一页，不申请与任意长字符串等宽的大位图。
- 合成键包含字体、字号、描边、字符／相对位置与分片坐标；累计键预算 256 KiB，与字形共用原有 8192 条目和页面上限。容量耗尽沿用整帧回收，不覆盖活跃命令引用。
- 原来的重叠用例从最大通道差 42/42/38 变为通过原严格阈值；未删除用例、未放宽字形轮廓或颜色阈值。
- 增补本地用户字体 12 个全文栅格对照（仍只读原始 PAK/字体），所有通道沿用阈值 3；观察到的软件混合量化差仅 1 级。截图的零／非零支撑点可能因 1→0 的软件量化不同，故这组新增真实字体案例的严格依据为每像素 RGB，而不是把最终截图误当未经混合的原始覆盖图。原有 11 个合成轮廓检查保持不变。

### 图片缓存、滤镜及共同帧所有权

`images.rs` 提供 `ImageCache` / `FrameImages`：

- 直接从原 PAK 或 loose 数据读取 PNG，不解包、不改变数据格式。`Data::logical_name` 将现有 `@tsipak/...` 和数据根目录路径映射到相同逻辑名，拒绝越界、存档命名空间和非法路径；项目内置资源使用不可由玩家路径伪造的私有键。
- 纹理按路径＋ambient/mono 滤镜缓存，复用当前 C 的逐通道整数运算和阅读 luma 采样公式；CPU 处理一次后上传，不逐帧回读 GPU。正常图片/图标使用旧默认 nearest，阅读遮罩明确使用 linear。
- 按与 GXM 相同的行跨度／内存块对齐估计驻留字节，最多 40 张图。预算由调用者指定且不超过 32 MiB；同时受设备共享纹理／深度预算约束。缓存预算不含 PNG 解码暂存、字体页、显示/离屏目标；最终正式 Media 接线仍须给这些资源统一预留余量。
- 当前帧用过的图片都被 pin；LRU 只能释放未 pin 条目。当前可见集合超过预算时明确失败，不能把已编码图片提前释放。加载、解码、上传失败不产生有效驻留条目。

`paint.rs` 的 `Painter` 组合 Fonts、TextCache 与 ImageCache；`ReadyPaintFrame` 同时持有文字页和图片帧借用，直到提交/释放，不只是保留裸纹理 ID。文字回收重放时图片继续被 pin，滤镜状态在成功编码后才提交。资源错误即使被调用者忽略也会锁存，不能发布半帧。新增编译失败测试约束跨帧重借用。

`builtin.rs` / PaintFrame 补齐旧 UI 的项目按键图标、程序生成阅读遮罩和唱片贴图；动态等待光标沿用数据包已有的 210×182 atlas、105 帧索引、turning 行偏移和透明度。缺失可选光标返回 false，让既有阅读 UI 继续绘制其原有小光标后备，而不是要求重新生成包。四个 logo、视频、字体和 LiveArea 的发行结构尚未变动。

### 差分测试范围

主机原 SDL 参考后端未修改；测试中加入 6 个奇数目标尺寸图片缩放／透明度案例，以及可选的真实 960×544 标题图片＋ambient/mono 三个完整画面案例。

图片 nearest 采样恰好落在两 texel 等距边界时，SDL 软件固定点相位和浮点采样可能取不同一侧。测试不删除这些像素，不放宽 RGB 阈值，而是只在**精确整数 texel 边界**检查有限的等距相邻候选；非边界始终只有一个候选。原字形像素门槛不采用此候选处理。这个 CPU 合约检查不证明 GXM 实际插值或图像缩放的实机输出，最终仍须实机/实际 GPU 页面验收。

### 仍是完整目标的一部分，尚未完成

这些是可被正式 Media 使用的服务，且资源探针已经调用，但 **App/Media 正式接线、UI 离屏/转场、原生输入和音频、生命周期/时钟/VitaDeck、AvPlayer、游戏 ELF 无 SDL、CI 切换与唯一 VPK 交付仍然未完成**。不将本节完成等同整个目标完成，不覆盖当前可用包。下一项优先推进正式 Media 的绘制状态与离屏生命周期接线，不再以继续扩展几何探针作为主任务。

当前证据集中于 `native/validation/native-gxm/composite/`；先前各目录为有范围的历史检查。没有设备部署或实机性能测量。


### 后续实际推进：剧情离屏目标服务（尚未 App 接线）

`native_assets/scenes.rs` 的 `Scenes<SceneDevice>` 已实现明确的 old/new 离屏目标所有权和延迟分配，Vita 实现直接使用 GXM Device，不依赖 SDL。捕获立即提交，调用者必须持有 ReadyPaintFrame 到捕获返回；转场后续只采样已捕获像素，不保留会回收的 atlas UV。失败的重新捕获会使该目标失效，不能误显示上次成功的旧帧。

按现行 C 实现对齐：dissolve 的 `255*p` 截断；coverage mask 等 alpha 条带合并；4:3 中央区域与四周边框分别合成；scroll 使用主画面位移范围但不以侧柱替代原画；shake 只要求 incoming 目标，并保持裁剪 UV。无穷/NaN 和超范围 scroll 在提交前报错。`release` 可在离开剧情转场时销毁二目标，避免与之后三张 UI canvas/history/from 同时常驻。所有目标仍计入 GXM 32MiB 共享纹理/深度预算，不声称现阶段图像24MiB＋所有UI/剧情目标能同时驻留。

该服务已有初始化/失败后失效/条带/4:3/scroll/shake 命令检查，但**尚未被正式 Media/App 调用**，没有转场实机或全页面验收。下一项是 UI 三目标状态与 App 命令记录适配，然后接原生输入/音频/视频；不能把这些服务或探针视为最终完成。


### UI 三目标服务补充

`canvas.rs` 增加 UiCanvas 的 canvas/history/from 延迟分配与完成帧交换；模态底图、头尾不重复的 Content 带内滑移、Pause/Resume、Dialog dissolve、GalleryOpen/GalleryClose 的已有 alpha 规则均按原 C 分支编码。捕获失败不允许 end 发布；历史目标写失败使 history 失效。画廊需要调用者提供在当前帧仍被 pin 的 artwork view/geometry，没有资源时明确失败，不用无声退化代替功能。

`Encoder::append` 支持把已经裁剪的帧图元追加到模态底图之后，预检查同尺寸与容量，保持图层顺序、原 UV 和调用者 clip；不把合成目标的 clip 再次套在原帧坐标上。现有 test_native_canvas 三个状态/滑移/失败用例及新 encoder 原子性测试通过。

以上仍是尚待正式 Media/App 调用的生命周期服务，不是 UI 已全部迁移。下一步必须设计实际调用的命令记录/即时提交边界：现行 UI 绘制通过 `&self Media` 持续发出命令，而 Painter 使用可重放的整帧闭包；需要只记录绘制，不能在重放中再次推进输入/VM/音频。服务调用到 Game ELF 之间的接线仍未实现。


## 持续推进：真实 App/Media 记录与原生绘制服务接线

本节更新当前状态（前文“尚未调用”的描述仅是历史阶段）：`App::native_paint_at(now)` 调用**现有** `render_at` 一次，`Media::capture_paint` 在执行未替换的 SDL 参考绘制时，拥有其真实绘制参数，输出 `PaintTape`。`UiReplay` 将这些参数交给已有 Painter + UiCanvas/Scenes 服务。不是另写一份主界面，也不是重排旧 UI；输入、VM、动画采样、音频、时钟查询均不重放。

**这仍是过渡接线，不是已经独立于 SDL 的游戏。** 现行 App 构造/测量/参考绘制/音频/输入仍经 `media` feature；Vita 默认后端及正式 VPK 没有切换。下一步必须分离 frontend 与 SDL 平台实现，让同一 Media API 可选择完整原生平台，而不能靠这个参考捕获或返回假成功代替最终目标。

### 记录边界与严格布局检查

- PaintTape 拥有字符串/参数，最多 65536 操作、累计 4 MiB 预算（包括 PaintOp 和 String **capacity**，不是只按 len 计数；遮罩960字节另计）。溢出或忽略的资源错误锁存，不能提交一份截断记录。嵌套捕获拒绝，panic/unwind 后通过 guard 清理捕获状态。
- 常规/基线/标题/正文文字、几何、图片/滤镜/clip、按键/光标/遮罩/唱片、UI begin/end 都来自真实 Media callsite。宽度和 midline 查询连同参考值记录，回放时检查原生度量**完全相等**，避免只是复用旧坐标而掩盖字体测量偏差。stage image 也检查 luma 相等。
- UI replay 持有 ReadyPaintFrame 到 canvas捕获/合成返回，画廊 artwork view 从同一 pin guard获取。未接好的 live AvPlayer 帧显式报 unsupported，不吞掉动态背景。普通 UI frame 与 story sequence 的界限显式验证。
- 剧情 transition_begin/new/dissolve/scroll/mask/shake/end/present 改为 typed操作，`render_sequence` 按边界立即捕获old/new并提交，不在延迟回放时调用输入/音频，也不再次等待剧情时间。完整结构预检查在任何屏幕/目标提交前执行，异常序列不能先显示部分帧后才发现 unmatched boundary。它是已采样序列回放服务，不是最终实时平台runloop。

### 新发现并修正的真实描边偏差

真实 App 的标题和设置预览完整页面对照揭示早期合成字形小用例未覆盖的洞内描边差异：旧 SDL_ttf 使用 `FT_Glyph_Stroke`，初版原生桥使用 `FT_Glyph_StrokeBorder(...outside)`。已改为同旧版的完整描边；保留原有11个小用例，并新增真实App页面严格检查，不放宽阈值。标题/设置这项误差由最大30/22降到2。

### 真正的页面与动画证据范围

`native/tests/native_app_capture.rs` 是明确可选的本地数据只读集成检查。它构造真实 App，但存档根是临时独立目录，结束删除自己的测试目录；不读取用户原存档。测试覆盖18个 Page枚举默认状态、全部6个设置页签、注入的完整正文、临时目录生成的存档缩略图、解锁的画廊/Viewer，以及7个真实动画采样帧。默认Page状态中，Reading/Viewer等可能为空；额外populated状态补充只代表这些选择，不代表所有剧情/CG/交互状态均覆盖。

测试用 `support/native_raster.rs` 对编码quads/真实FreeType atlas/已解码图片/UI目标做CPU采样，与同一原App调用的SDL软件屏幕比较。18个默认状态和7个动画帧对比保持原RGB阈值3；实测静止页面最大0–2、动画最大3。nearest等距边界采用与SDL软件参考一致的低侧规则，非边界不加epsilon；这不验证实际GXM硬件边界选择。它不是Vita模拟器，更不是实机帧率/画面验收。附加populated/页签测试严格检查绘制成功和所有原生度量，但尚未逐一做像素断言，不能扩大结果范围。

```sh
# 合成差分 + Media capture正常/错误/预算/panic + 可选真实字体
sh tools/test-native-ui-compat.sh --strict-pixels

# 再检查真实App页面/动画；只读玩家数据，所有存档写入临时测试目录
BG_NATIVE_ASSET_ROOT=/path/to/Tsukihime-classic \
sh tools/test-native-ui-compat.sh --strict-pixels --app-pages
```

### 显式附加图片根和可变缩略图

ImageCache 可配置只读 project根和thumbnail根：`app0:thanks/logo-[1-4].png` 精确白名单，存档根只接受 `slot-NNN.png`；canonical路径必须仍在配置根下且是普通文件，不允许任意app0/存档/外部路径。不能借此读取玩家JSON。切换附加根时释放原private条目并正确扣除驻留字节，避免A根纹理被错误用于B根。

缩略图键包含长度、mtime与显式epoch；提供 `invalidate_thumbnails` 处理相同大小/FAT粗粒度时间内覆盖。最终原生保存成功后必须调用该失效入口（当前独立native保存平台尚未接线）；外部同大小且保留mtime的写入不保证自动检测，不能把metadata检查夸大为内容身份验证。

### 可拥有的 GXM 上下文，为实际 Media 所有权接线准备

原先 Texture 借用 Device，使 Media/Painter很难以普通owned结构同时拥有device和资源。现在 Device是UI线程 `Rc<Context>` lease，Texture拥有同一lease，Device克隆不新开GXM；最后一个纹理先destroy，最后context lease才close。使用 `Rc::ptr_eq` 校验目标所属上下文，不用wrapper对象地址。线程约束仍由Rc保持!Send/!Sync，不引入全局泄漏或unsafe自引用。

新增 `native_device_ownership` 在host以FFI mock测试实际Rust绑定：device clone目标身份、先释放device变量但texture仍存活、最后texture销毁后只关闭一次。C设备资源failpoints仍单独跑。Vita交叉构建继续验证这些真实绑定。

`NativeReplay::open_gxm` 现在可返回普通owned原生绘制服务，使用12MiB图片池，为三张约12MiB color+depth UI目标及最多4MiB RGBA字形页预留余量；UI与剧情模式转换释放另一模式的目标。最终共享32MiB的权威仍是GXM驱动，不把host CPU缓存预算测试当实际峰值测量。

**当前仍待完成：** frontend/原生Media独立选择与原生字体查询/截图读回；原生控制器/触摸/时钟/音频/生命周期/VitaDeck/AvPlayer；最终游戏无SDL ELF、CI切换与唯一VPK交付。当前探针构建成功和真实App CPU回放均不等于这些已完成。


### 存档／截图输出前置能力（仅内存服务，未接最终保存平台）

直接 GXM FFI `ngxm_read_rgba` / Rust `Device::read_rgba` 已补齐：校验尺寸、字节长度、目标所属context/类型；读取前等待GPU，目标行跨度转为紧密RGBA。屏幕在未present时读已完成back，在present后读front，而不是读下一张尚未绘制的back；未画过屏幕时拒绝。仅按明确截图操作调用，绝不增加到每帧UI绘制。

独立libpng增加有界两遍memory encoder，`Png::encode` 可保持透明RGBA往返；`NativeReplay::screenshot_png` 合并readback/encode但不打开任何文件。最终Media保存入口需把它接到明确路径和原子发布，并失效缩略图epoch，当前不以此宣称原生保存已接完。截图C测试用mock种入字节验证读back/front而非GPU栅格化；编码用真实libpng ASan/UBSan和Rust往返测试，不使用玩家存档。

真实App额外补了bg_01a三种aspect的stage绘制与luma精确断言；测试仍只读取玩家PAK，所有存档写入自己新建的临时目录。`native/tests/native_device_ownership.rs` 也验证了Rust读回FFI缓冲和context存活；这些不代替设备像素色序/stride验收。


## 2026-12-19: Actual independent native App graphics (goal remains active)

The shared frontend no longer implies SDL. `media = ["frontend"]` selects the
existing SDL bridge in `native/src/platform/sdl.rs`; `native-frontend =
["frontend", "native-assets"]` selects `native/src/platform/native.rs`.
These backends cannot be combined. `native-gxm` adds the real owned Vita device.
Windows remains `--features media`.

`App::open_with_media` uses a backend factory for the actual existing App and UI.
The native Media receives required `Graphics` and `Services` implementations;
`Media::open_gxm` constructs the owned GXM graphics on Vita. No production fake
input/audio/video implementation is supplied. Native gameplay startup is not yet
connected; invoking the experimental native-frontend executable fails explicitly.
Do not treat this library feature as the finished playable native version.

Native drawing now uses actual App calls, native metrics/luma/image queries and
bounded deferred paint, not the transitional SDL recording oracle. `LiveReplay`
retains outgoing/incoming story target pixels between actual frame submissions,
including flash/live-NVL overlay and explicit present boundaries. It owns no
source handles after a frame finishes. Native save screenshots flush unpresented
story drawing first, use existing atomic save publication and invalidate thumbnail
residency after successful publication. Existing player saves are not migrated.
Errors latch and are checked by real render/transition/intro/checkpoint paths.

### Reproduce the new independent-process differential check

In the configured WSL environment (read-only user-supplied player pack):

```sh
BG_NATIVE_ASSET_ROOT=/path/to/Tsukihime-classic \
    sh tools/test-native-frontend.sh --compare-app
```

Without the optional argument, it runs synthetic native Media/streaming/readback
regressions and inspects that HOST test executable with nm/ldd. The optional run
launches the SDL App oracle and independent native App in separate processes.
Their audio STATE is deliberately silent and their temporary displayed save path
is identical but recreated between phases. This prevents dynamic music state or
random fixture paths from being mistaken for renderer differences. The native
process uses explicit deterministic test-only platform services, not real audio,
controllers or video. Those services never enter a production binary.

Strict RGB threshold remains3:18 page defaults, populated reading, real background
in3 aspect modes,6 settings tabs and7 real animation samples. Test save thumbnail
and unlocked gallery/viewer paths also run but are not comprehensive independent
pixel assertions. The CPU sampler now models SDL software's truncated16.16
nearest step, including non-tie drift on cropped scaling; no production image
geometry or tolerance was changed. Host CPU sampling is NOT GXM emulation.

Latest local evidence and next action:
`native/validation/native-gxm/frontend/{NEXT.md,verification.json}`.
The native frontend ARM library and Windows release cross-build pass; no final
SDL-free Vita GAME ELF has been built. Actual native platform/input/audio/video,
production startup, default/CI switch and one synchronized self-use VPK remain
required. Hardware performance, audio and suspend/resume are separately unverified.


## 2026-12-19: Native system service connected (full goal ACTIVE)

`native/platform/system/runtime.{c,h}` uses direct VitaSDK controller/front touch,
process time, callback-aware delay, power callbacks and app-overlay state. The
fixed-width ABI does not expose SDK structs into Rust. Its sampling-mode and
callback lease is exclusive, restores prior settings on close, unwinds failed
initialization, and safely retains callback user memory if callback teardown
fails rather than risking a use-after-free. This exceptional failure is logged.

`native/src/platform/runtime.rs` owns the driver with a UI-thread-only RAII lease.
It implements the actual input/time half of `NativeServices`, requiring a separate
complete `Multimedia` implementation. `Media::open_vita` connects those system
services directly to the owned GXM graphics; it cannot construct a production
backend with silently omitted audio/video.

Controller actions preserve the existing bit/action mapping, analog thresholds,
350ms initial direction repeat and100ms subsequent interval. Confirm and other
non-direction buttons are edge-only. Touch preserves release-origin taps and
right-swipe consumption. Deadlines wrap correctly. After suspend/foreground
restore it clears contacts and waits for neutral physical input, preventing a
wake/restore button from activating a menu. A missing sample does not synthesize
release; SDK read errors become sticky errors exposed by `Media::check_error`
and actual `App::poll` before a game update.

CPU/GPU/BUS/XBAR requests remain444/222/222/111MHz, applied on native system open
and each resume with full return-code/readback logging. Failure/mismatch warns;
there are no persistent plugin changes or retry spins. The existing GXM bounded
display queue/callback owns vblank pacing, so no unconditional second sleep or
vblank wait is added. This is a pacing design, NOT measured hardware performance.

```sh
sh tools/test-native-runtime.sh
```

This executes production C logic against actual installed VitaSDK declarations
but mocked syscalls under ASan/UBSan, plus Rust input/ownership/error regressions.
The actual native App differential test now also uses the production system
adapter and input mapper with explicit fake host syscalls and test multimedia;
it verifies menu repeat, resume-quarantine and failed-poll propagation through
`App::poll`. The35 strict image cases still pass unchanged threshold3. None of
these tests proves physical Vita controls, actual power suspend or audio/video.

Latest evidence is `native/validation/native-gxm/runtime/verification.json` and
its `NEXT.md`. Native ARM system object and frontend library build without SDL;
Windows SDL release build remains working. A full native multimedia driver,
video-frame graphics interface, production startup/recovery/profiling, final
game ELF noSDL audit, CI/default switch and full VPK closure remain outstanding.
The formal existing VPK is intentionally not replaced yet.


## 2026-12-19: Real native audio path (full goal still ACTIVE)

The opt-in `native-audio` feature connects real streaming audio to the independent
native App platform. It pins Symphonia0.6.1 with only PCM/WAV, FLAC, Ogg/Vorbis and
MP3 enabled; Windows SDL builds do not select this dependency. License notices
and the20new-crate provenance inventory are in `native/licenses/native-audio`.

The decoder reads existing independently seekable PAK slices, never writes or
repackages player assets, and does not cache a complete decoded track. It caps
its own packet PCM queue, stream/metadata buffers and rejects unsupported channel
layouts or changed specifications explicitly. This is not a hard global memory
allocator limit on upstream codec working buffers; aggregate memory and CPU use
remain hardware acceptance items.

A dedicated audio worker mixes music, independent ambient and4SFX voices at
48kHz stereoS16. It implements volume/mute, fades, looping, independent pauses,
focus suspend/restore, seeking and transactional loop restoration. A rational
phase linear resampler handles supported source rates. Seeking MP3 uses bounded
pre-roll plus exact sample discard to restore decoder synthesis state; a2s
synthetic test matches sequential PCM at a1s seek. Ambient seek preserves the
legacy halt/replay semantics (unpause/cancel fade), unlike music seek.

The bounded command/reply queue returns real errors and latches output failure,
command timeouts or an unexpectedly terminated worker. Shutdown joins before
resource destruction. An SDK output/open call which itself never returns can
still prevent join; no unsafe forced thread kill was introduced. Real hardware
output blocking, latency, listening quality, mixing cost and suspend behavior
are explicitly unverified.

`native/platform/system/audio.c` opens a direct VitaSDK main audio port with
512-frame buffers; the worker owns open/write/drain/release. No SDL_mixer is
linked by this path. `NativeMultimedia<V: Video>` wires these audio operations to
the existing native Services contract, but requires a real Video implementation
without a production default stub. Native startup therefore remains deliberately
unswitched until the AvPlayer/GXM video path and full entry are implemented.

```sh
sh tools/test-native-audio.sh
# Optional: read-only local player pack, separate temporary saves, HOST fake output.
BG_NATIVE_ASSET_ROOT=/path/to/Tsukihime-classic \
  cargo test --manifest-path native/Cargo.toml --no-default-features \
  --features native-audio --test native_audio actual_app_uses -- --ignored --nocapture
```

Synthetic WAV/FLAC/OGG/MP3 files are encoded and packed in a temporary fixture;
exact lengths/seek waveforms and mixer/output failure paths are checked. The
actual existing App also decodes its real music08 to nonzero PCM and exercises
pause/focus/seek/stop/title restart using explicit host-only fake hardware and
video. These are not audible Vita tests. The host executable is inspected for
SDL symbols/shared dependencies; the ARM library builds with real codec/output
code, but neither establishes a final standalone game ELF.

Current continuation/evidence: `native/validation/native-gxm/audio/{NEXT.md,
verification.json}`. Still required: real AvPlayer video-frame GXM integration,
production startup/recovery/profiling, complete-game ELF/default/CI checks and
one synchronized self-useVPK. Existing formal packages remain untouched.


### Final audio verification addendum (2026-12-19)
The read-only current player PAK contains30prepared Ogg audio entries. The
optional `every_prepared` test decoded every entry to EOF and compared128 PCM
frames after a45%-duration seek with sequential decoding; all30passed, observed
maximum seek delta0. This exposed a44.1kHz fractional-target bug in se_07: a
nanosecond packet-time roundtrip moved a half-sample target by one frame. The
fix quantizes the target once and computes packet offsets using integer timebase
arithmetic. A synthetic fractional WAV regression is retained. Vorbis seeks also
use bounded overlap pre-roll (at least two maximum8192-sample blocks at the source
rate); MP3 keeps its synthesis pre-roll. Tolerances were not relaxed. This is not
audible/hardware acceptance or a global decoder-memory/performance proof.
Output worker PCM blocks are64-byte aligned; the native C bridge rejects a
misaligned pointer, tested red-first with actual-SDK host mocks. Final state and
sources are recorded in audio/verification.json and source-sha256.json.


## 2026-12-20: Native title video and actual game ELF (goal still ACTIVE)

The opt-in `native-video` feature now connects the real existing Vita App entry to
native GXM/system/audio/AvPlayer. It is not a new probe or a duplicate UI. Existing
startup validation and data recovery are shared via a backend factory; the native
recovery page renders original bitmap text without game data or fonts. Native
CPU-stage profiling is connected and explicitly does not fabricate SDL work
counters, GPU timings or device FPS. The native bridge preserves the192MiB
newlib heap export previously supplied by the SDL bridge.

AvPlayer owns its callback state, bounded allocations and source IO in
`native/platform/system/video.c`. Native UI-thread control uses real VitaSDK
APIs and pthread callback guards, accepts only the known silent960x540/544 title
clips and rejects audio/extra streams. Callback texture memory is GXM mapped and
charged to a24MiB budget. Returned frame spans are verified and pinned; free
callbacks defer unmapping while a Rust `MappedFrame` is in use. Its drop releases
the pin once. Failed player Close/cleanup retains the exclusive callback owner
rather than freeing memory under live firmware callbacks. These paths are tested
with installed SDK declarations and mocked calls, not actual firmware playback.

The native GXM device samples a temporary YUV descriptor using the existing
texture shader and BT709 profile directly into its own RGBA target. It finishes
GPU reads before removing the descriptor and releasing the decoder frame. No
CPU plane conversion/upload/readback is used in this production video path.
The target crops540 active rows to the existing960x544 presentation. `LiveReplay`
retains only this owned target; `PaintOp::Video` is queued at the actual App title
callsite, preserving Clear/UI capture/button ordering and menu transition effects.

Cached-frame polling, variant switch, stop on leaving title and the missing-clip
warning path are implemented. Runtime player/capture errors currently surface as
sticky native service errors; the older SDL player used a logged still-art
fallback on failures. This error-policy difference must be reviewed before the
default rollout; no runtime compatibility conclusion is inferred from compilation.

```sh
# Host production-C SDK mocks/sanitizers + native integration tests.
sh tools/test-native-video.sh
# Actual App/GXM/system/audio/AvPlayer game ELF, not a probe. Does not package.
sh tools/build-native-game.sh
```

The new `verify-native-gxm.py --game` mode requires actual game entry, system,
audio and AvPlayer frame symbols in addition to GXM/resource services and rejects
SDL/IMG/TTF/Mix/vita2d/vitaGL prefixes. The final-name `blueglass-native.elf`
successfully links and passes this static check. No ARM execution, emulator
playback, hardware CSC color, audio listening, FPS or suspend acceptance is claimed.
Windows SDL release cross-build remains working. Tests also retain the optional
assetless reading-cursor fallback instead of queuing an absent image.

Latest evidence: `native/validation/native-gxm/video/{NEXT.md,verification.json,
actual-game-elf.json}`. Full goal is still active: default Vita packaging/CI and
SDK checks still select the old SDL route, cleanup/issuance gates and native
license notices are not yet finished, and no new formalVPK has replaced the
working dist/release package. Players do not need to regenerate their PAK.
