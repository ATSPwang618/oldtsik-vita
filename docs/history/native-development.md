# BlueGlass Native — 开发中，尚未完成全功能重写

> 历史记录：保留当时的实现与验证上下文。历史命令、路径和未上传的本地证据不属于现行公开入口；以[当前文档索引](../README.md)为准。

目标：Rust 原生剧情核心 + PC/Vita 薄平台层 + 960×544 掌机 UI，保留 BlueGlassHD 功能。**当前不是完整可发布移植，也未在 Vita 上安装或运行。**

## PS Vita 发行与用户自备数据

生成 `Tsukihime-classic/` 并安装 Vita VPK 的四输入流程见 [四输入操作指南](../user-data-and-release.md)。不随项目分发 `old-game/` 原始文件、剧情、美术、音乐或本机字体。

## 本地 Windows 预览

在当前目录结构下运行：
`D:/AI-CODEX/oldtsik-vita/dist/windows/Play-BlueGlass-Native.cmd`

启动器使用独立的 `native/player-data/` 保存原生数据，不读写原 Windows 包存档。`native/local-data/` 为用户自己的游戏数据，经离线转换生成；不可与公开引擎包一起再分发。现有 Windows 版本及原版游戏均保持不动。

键盘：方向键导航；Enter/Z 确认、Escape/X 返回（可在设置互换）；Tab 对应 Start；Q/E 对应 L/R；A 自动；S 快进；H 历史；F5/F9 快捷存读档。实体 Vita 映射已编译，但未真机验证。

剧情内按 Start（Windows：Tab）打开八项物语菜单；快捷存档／读档在各自页面底栏（方向键下移或触碰），Windows 也保留 F5／F9。正文不显示常驻操作字样与页码；菜单按键图标随 ×／○ 确认设置互换。

画廊已改为场景分组：共 150 组、186 张差分，支持分类与整体收集统计。画廊内 L/R（Q/E）切分类；看图时左右连续切图、上下选择当前场景差分、L/R 跳场景、确认或 H 隐藏/显示操作栏、返回恢复原分类和焦点。触屏/鼠标也可选择分类、分页、缩略图及差分。

流程图已保留 54 节点、56 连线，并适配为全屏局部关系图与三页节点详情：上下切节点，左右沿分支移动，确认查看详情，L/R 切路线筛选或详情页，H/Triangle 定位当前。详情中可查看梗概、登场人物、入口与预设变量、完整前后关联；跳转须再确认，锁定或缺失节点不能启动。当前节点与章节标题会随原生存档/回退恢复。

人物与结局页已保留五位人物的肖像、原版上限/阈值和九个结局状态。游戏内菜单的“人物与结局”显示本周目好感；标题附加页只显示全局结局，不泄露旧周目的残留数值。L/R 切人物与结局总览，方向键选择，确认查看结局或图谱详情；“全部解锁”不冒充实际通关数。缺失肖像会显示导入提示，进度功能仍可使用。

## 构建

从项目根目录运行 `python -m vita_asset_pipeline` 生成数据，Vita 及 Windows 构建入口分别是 `tools/build-vita.sh` 和 `tools/build-windows.sh`。构建脚本在 Linux 或 WSL 下运行，依赖见根目录文档。

### 首次启动与缺包诊断

把四输入流程产出的 `Tsukihime-classic.pak` 放到 `ux0:data/Tsukihime-classic/`，不解压，不要多套一层目录。新版一律将存档与设置保存在 `ux0:data/Tsukihime-classic/saves/`。新目录没有 PAK 或 `story.json` 时仍可读取 `ux0:data/blueglass-native/` 的旧资源。旧目录中的存档不会自动迁移，请参考 [升级说明](../user-data-and-release.md#3-安装到-ps-vita)。缺少启动所需的文件、遮罩格式错误或剧本/补丁无法读取时，会显示不依赖游戏字体和音频的诊断页。补齐后按 **×**（PC：Enter）或点 **Retry** 重新检查，按 **○**（PC：Esc）或点 **Exit** 退出。该页不会重置存档；若报告 `global.json` 或 `preferences.json` 出错，先备份文件并核对数据版本，不要覆盖玩家进度。首次启动只检查基本入口，不等于资源完整性已验证；进入游戏后可在「附加鑑賞 → 資源管理」校验完整资源清单。 按确认启动校验，按返回可取消，再按返回离开。完成后按 L/R 查看异常列表。校验只读，不会自动改动文件；列表显示缺文件、大小不符、SHA-256 不符或读取失败。

讀檔頁會區分「空存檔位」與「無法讀取」。讀檔、繼續遊戲或快捷讀檔遇到壞檔時會顯示原因並停留在原界面，不會自動刪檔或改用其他存檔；請從讀檔頁選擇其他存檔，或先備份壞檔再手動處理。

### Hawkwin v0.97 文本修正（本地数据）

- 四输入流水线对照两份 `0.txt`，只导入能可靠对齐的正文和选项文字；未匹配项写入交付目录的 `reports/hawkwin-import-report.json`。不会迁移 ONS 控制流或写回原文件。
- 开机时从游戏数据目录自动加载。Vita 将补丁文件单独复制到 `ux0:data/Tsukihime-classic/hawkwin-text.json`，与 `story.json` 同级。移出该文件即可恢复未补丁文本；已保存页仍保留存档时的文字。旧存档可读，原生故事的指令位置、标签、分支、选择记录键和存档身份均不变。v2 文本覆盖层需配合同轮新版引擎；新版引擎仍支持 v1。若换了剧本数据，需针对该版本重新生成补丁。
- 自用 VPK 含用户的气泡、LiveArea 和两页电子说明书，另含四款既有字体。正篇、补丁文本和标题画面仍属于独立游戏数据，不进入 VPK。工程内默认打包素材位于 `D:/AI-CODEX/oldtsik-vita/native/platform/livearea/`。保留引擎的 `BGHD00001`，不沿用素材包自带的 `KNIF00542`。气泡图片保留原始透明像素，包检查会有一条提示，尚未真机验收。
- 主菜单是截图中的两行四列。方向键移动，确认打开；L / R 或点下方「附加鑑賞」仍可进人物与结局、月蝕、帮助和数据管理等入口。

Windows 依赖使用官方固定版本 MinGW SDL 包，下载来源和 SHA256 记录于 `validation/windows-dependencies.json`。需要时运行 `../tools/fetch_windows_deps.py`。Rust 依赖锁定在 Cargo.lock。

本地 `tools/build-vita.sh` 只封装 `dist/psvita/blueglass-native-local-fonts.vpk`，并同步同一文件及清单到 `release/`；`python -m vita_asset_pipeline` 只在 `dist/psvita/player-build/` 中生成数据与报告，不复制安装包。新版默认数据目录为 `ux0:data/Tsukihime-classic/`。**未自动部署/安装；包结构通过不等于能在设备正确运行。**

## 验证证据

2026-12-18 原生「保留老月姬外观，细化动效」已落地：标题文字菜单、细框、字形与坐标不变（Windows静态截图逐像素一致）；焦点140ms，分类只在内容区160ms/最多5px过渡，标题和单底栏不重影。NVL新句180ms轻淡入/2px归位，上一段渐淡至50%，翻屏220ms只处理文字透明度；正文坐标、分页、等待和存档格式不变。快进/关闭演出不播放文字动效，读档/回溯/存档缩略图显示稳定文本。画廊开闭改为原图短淡入，不做缩略图飞行放大。

证据：`validation/classic-native-report.json`、`classic-native-final-host.txt`、`classic-native-windows-preview/`、`classic-native-vita.txt`。本轮91项主机测试及Windows测试/启动检查通过；没有重跑此前的全线路审计，没有Vita3K/实机验证。网页稿仍在 `docs/design/moonlit-glass` 供对照，原生实现不复制它的控件样式或示例正文。

2026-12-17 新增完整剧情验证，结果和边界以 `validation/full-routes/全线路测试报告.md` 为准：

- Windows 实际 App 从正常开局完成五人物九结局及月蚀，另验证 71 条终点路径与 97 条补充分支；Vita 发行数据的 62,580 条玩家可达正文均已访问。
- 全 144 处选择菜单的 326 个选项经真实 VM 验证；3,106 次实际 App 选择点存读档通过。
- 306 条 `s415` 原始正文没有正常剧情或图谱入口，只做独立诊断，不计入正常通关覆盖。
- 使用 dummy SDL 音视频、关闭转场并快速确认；不代表 Vita3K/实机、音频听感、演出时序或逐帧人工验收。
- 重跑方法见 `docs/full-route-validation.md`；审计只写 `native/validation/full-routes`，不要用玩家存档做测试。

- `validation/core-tests.txt`：Linux 主机 Rust 核心、真实脚本、状态恢复及 SDL 事件测试。
- `validation/windows-*-tests.txt`：交叉构建后在 Windows 实际执行的核心与集成测试。
- `validation/windows-smoke.stdout.txt` / `windows-smoke.stderr.txt`：Windows 原生应用实际运行，软件/dummy 渲染与 dummy 音频，不能证明音频输出。
- `validation/route-traversal.json`：648 个有界 VM 场景，不是穷举完整剧情。
- `validation/reference-comparison.json`：隔离运行真实 RenPy 后与原生比较 f21→首个选择的 187 个文本边界，没有对应字段差异；仅限文本、场景状态及 29 个局部变量，不包含像素/声音/时序。
- `validation/affection-data-comparison.json`：原版五人物、九结局、上限/阈值与十个肖像文件的只读对照。
- `validation/affection-policy-comparison.json`：实际隔离 RenPy 帮助函数及原版肖像/进度条表达式对照（71 组状态、142 行、710 个人物状态）；不是屏幕像素或全路线/真机验证。
- `validation/chart-comparison.json`：原版全节点、连线、双语详情及标签映射的只读对照。
- `validation/chart-policy-comparison.json`：隔离实际 RenPy 函数与 Rust 的 130 组状态 / 7020 次节点解锁 / 123 次标签回调对照；不是全剧情/像素/音频等价。需要重新执行时，先运行 `audit_chart_policy` 示例，再运行 `tools/capture-chart-reference.ps1`；该工具会核对原始帮助函数哈希和存档隔离。
- `validation/gallery-comparison.json`：对原版分类表及分组规则的独立只读对照，186 个条目/150 个场景分组顺序一致；不是原版 UI 像素或真机验证。
- `validation/closure.json`：IR 跳转与资源闭包静态检查，不代表游戏等价。
- `validation/vita-build.txt` / `vpk-check.txt`：Vita 编译、打包及格式检查，不是设备验证。`validation/user-data-release-verification.json`：本轮用户自备数据流水线与发行 VPK 检查汇总。

参考运行器位于 `native/validation/reference-runtime/`，有独立脚本/缓存/存档，图像和音频为指向原素材的目录联接。不要用不检查联接的递归删除操作清理它。

完整已实现/待验证/未完成边界见 `D:/AI-CODEX/oldtsik-vita/docs/compatibility.md`。包括图谱跳转演出对照与真机可读性、画廊真机操作/可读性验收、好感/结局真机可读性、完整双语、演出精确对齐、音频位置恢复、更新/导入流程、许可证审计和真机验收等仍有工作，不能将本开发版宣称为完成版。

## 文件与数据安全

- `tools/audit_source.py` 检查 2350 个参考文件哈希。
- 原生存档与全局进度有版本、校验和及源码身份检查，不兼容 RenPy 存档；没有迁移/覆盖原存档。
- 所有改动只留本地。目录当前不是 Git 仓库；没有提交、远端写入、推送或设备部署。
- 第三方授权边界见 LICENSE、THIRD_PARTY.md。项目提供开场 logo、首页视频、气泡及电子说明书；公开 VPK 不附玩家自备字体或游戏数据包。
掌机多屏阅读：一段内容超过一屏时，确认先补齐当前屏的文字，再翻屏，最后推进剧情。L/R 可浏览同一段的现有画面；方向键左仍是剧情回退。自动阅读不会替你确认手动停顿。图像排版与暂停仍需按原版实跑逐项对照。


### 掌机字体与本机自用 VPK

- 只有主标题画面的菜单与标题相关文字用华康金文体 W3-1；进入各页面后，页名、标签、说明、数字和底栏统一用方正金陵 Bold。新设置的剧情正文默认用方正金陵 Bold；已有设置保留原先的字体选择，可在「設定 → 字體」切换，也可选择方正细金陵 GBK 或原有字体。
- 默认正文为 24 px、字距 2 px、额外行距 16 px（即 40 px 基线间距），当前段较亮、前文淡化。字号、字距、行距、描边与前文淡化均可调整。参考本机《月姬R》实现与截图，未复用其脚本或素材。
- `dist/psvita/blueglass-native-local-fonts.vpk` 是用户要求的本机自用包，包含两款华康金文体 W3 文件以及方正金陵 Bold、方正细金陵 GBK。Vita 运行器优先从 `app0:fonts/` 读取这四个文件；剧情、美术、音频仍须放在独立游戏数据目录。未核实字体再分发许可，不公开分发这份包。
- 本地 `release/blueglass-native-local-fonts.vpk` 与 `dist/psvita/` 中的 VPK 是同一文件的同步副本。无字体包由隔离的公开构建模式生成，包含项目提供的界面素材，不写入本地 `release/`。自用包不含剧情、美术、音频或存档；当前仅做交叉构建及包结构检查，尚未安装到真机。

### 掌机界面细化

- 存读档仍是 25 页、每页 4 槽；卡片缩为 340×146，保留缩略图、章节、时间、分页与原有确认操作。
- 旧设置不会自动覆盖。到「設定 → 字體 → 套用推薦字體：方正金陵 Bold」可只更新正文选项；字体页显示加载状态、实际字体名称和正文预览。无字体引擎包从本机数据的 `fonts/` 加载；自用字体包内置四款字体，不能公开分发。个别缺字仍允许回退。
- 菜单开关、分类、分页、确认框使用短渐变；标题、列表和存档槽使用平滑焦点细线。关闭「畫面 → 演出與界面動畫」可关闭这些动效。预览位于 `validation/ui-polish-final/`，仅为 PC 软件 SDL 截图／逐帧输出，不代表 Vita 真机验证。

### 物語圖譜與音樂鑑賞

物語圖譜採左側路線圖、右側選中節點預覽。四個原版總覽／表線／里線／月蝕與課堂篩選後還可用 L/R 到達個別路線篩選。上下循章節移動、左右切同列路線或相鄰分支，畫布跟隨選中節點；△（鍵盤 H）定位當前劇情。觸控可選縮略圖、點選捲動條位置、或在右欄開啟詳情與跳轉確認。頂部顯示結局數及節點解鎖進度。

音樂鉴賞的左欄是十首原版曲目，右欄有唱片、播放／暫停、停止、上一曲／下一曲、可定位的時間軸及音量。上下選擇焦點，左右切歌（在時間軸或音量上則調整），L/R 在曲目與控制區切換。也可點曲目、控制鍵、時間軸和音量條。兩頁皆使用既有本機遊戲資料，不需重新生成遊戲資料或存檔。

### 实际选择分支对照（2026-12-15）

从隔离参考副本的 `f21` 开始，走到 `f24`，分别选择走廊、食堂、教室三个分支，再到下一次选择。实际 Ren’Py 与原生 VM 对照了 345 / 339 / 383 个文本边界、场景种类/名称/立绘槽位/单色状态、29 个局部变量和两次选择的文本/顺序。三个样本有重叠，不是全路线验证，也不覆盖音频/像素/时序。结果见 `validation/branch-reference-verification.json`。

- 重新捕获：在 PowerShell 运行 `tools/capture-branch-reference.ps1 -ChoiceIndex 0`（再运行 1、2）。只运行已有隔离副本，存档按时间戳分开，不运行原版目录。
- 重放对照：WSL 中在 `native/` 运行 `python3 tools/verify_branch_reference.py`，使用当前每个分支最新的捕获，同时检查四种故意改坏的输入必须失败。已接入 `tools/verify-host.sh`。
- 触屏边缘回溯现已在推进剧情之前处理；右滑按单次触点消费，避免同一长滑动重复回溯或抬手又推进。主机测试直接覆盖了 SDL 点击及 Vita 共用触点状态机，但未在 Vita 真机触屏测试。

### 音频格式与预处理缓存（2026-12-16）

- 原生剧情与音乐室按原版的 WAV → FLAC → OGG → MP3 顺序找同名文件。优先文件存在但解码失败时会报告失败并保留正在播放的旧音频，不会偷偷选择较低优先级文件。
- 预处理工具按同样顺序选源，每个音频名只导入一份；用 `audio/.sources.json` 记录源文件与输出哈希。源文件、优先源格式或输出变化后会重建，单个文件转换失败则保留它的上一份成功输出。残留格式冲突需要用户明确整理，不自动删除；这不是整包事务或掉电安全证明。
- 旧包没有该来源记录时，下一次手动执行完整预处理会重建所选音频。本次没有对现有本地数据包执行全量重转码，只在临时测试目录进行了真实 WAV→OGG 转码、解码与失败保全测试。
- 实际隔离原版辅助函数对照：PowerShell 运行 `tools/capture-audio-reference.ps1`。WSL 在项目根目录运行 `python3 tools/verify_audio_reference.py` 重放对照及四种故意错误输入检查，已接入主机验证脚本。当前是 400 组受控文件可用性/播放调用对照，不代表声音、解码、淡入淡出、全剧情或真机一致。

Windows 导入路径防护验证：PowerShell 运行 `tools/verify-audio-import.ps1`。它仅创建独立夹具，检查输出目录和祖先目录为 junction 时拒绝写入，不执行游戏数据包预处理。`native/validation/audio-junction-*` 下保留了目录联接；清理 validation 时不要使用跟随联接的递归删除。

本轮音频与导入安全的汇总证据为 `native/validation/audio-policy-verification.json`：Linux 70 项 Rust / 18 项 Python 通过；Windows 68 项 Rust 及隔离 smoke 通过，Python 17 项通过、1 项符号链接权限相关跳过，另有实际 junction 防护验证。750 项现有资源哈希一致，未重新导入数据包。Vita 仍仅交叉构建与包检查，不是实机验收；总体移植仍未完成。

### 剧情内音乐鉴赏（2026-12-16）

- 剧情暂停菜单现在保留原有十个入口，并追加画廊、音乐鉴赏、操作说明、关于与资源诊断。用方向键向下滚动可到达，返回后恢复入口焦点。
- 从剧情进入音乐鉴赏会暂停环境音并记住原 BGM／暂停状态；返回后恢复。试听同曲不倒带，原场景没有 BGM 时会停止试听音。标题菜单的音乐鉴赏则按原版保留试听播放。
- 试听期间成功读档会丢弃旧试听快照，以新存档的场景为准；取消或失败读档仍可正常返回原场景。试听快照不写入存档。
- 原版进出函数 48 组受控状态与原生 SDL 路径/暂停查询对照见 `validation/*-music-session-comparison.json`。这是状态对照，不是声音、播放列表队列、淡入淡出曲线或 Vita 真机一致性验收。
