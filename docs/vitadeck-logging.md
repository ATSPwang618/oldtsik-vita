# VitaDeck 实时日志

## 使用方法

本项目采用两个本地参考项目（月姬 R 和少女前线）的控制台链路，独立实现，不修改参考仓库：

```text
Rust 启动/错误 + 原生GXM/音视频诊断 + 限频UI慢帧 → 有界后台队列 → sceClibPrintf
                                             ↓
                                      CatLog → VitaDeck
```

1. 在 Vita 上按你使用的工具版本配置好 CatLog，在电脑上打开 VitaDeck 的日志接收。插件配置、网络条件以对应工具说明为准，本项目不会安装插件、修改 IP 或 `tai/config.txt`，VPK 也不携带插件。
2. 安装本次新版 VPK，打开 `Tsukihime-2000`。**只更新 VPK，无需重新生成或传输 PAK；存档路径和格式不变。**
3. 在 VitaDeck 接收端筛选 **`[TSUKIHIME-2000]`**。普通启动无需开关或额外标记文件。

示例（数字为本次进程启动后的毫秒数，并非固定值）：

```text
[TSUKIHIME-2000] 0 INFO BOOT version=0.1.0 console=VitaDeck/CatLog
[TSUKIHIME-2000] 240 INFO DATA ready root=ux0:data/Tsukihime-classic saves=ux0:data/Tsukihime-classic/saves
[TSUKIHIME-2000] 17000 INFO UI ready
[TSUKIHIME-2000] 18000 INFO UI page Title -> Settings
```

覆盖启动版本、默认频率请求/返回码/读回（`CLOCK boot`、`CLOCK resume`）、数据目录及预检错误、开场图错误、页面切换、可选音频失败、原生 AvPlayer 标题视频激活/回退信息、Rust 顶层错误和 panic、正常退出队列统计。不输出逐句剧情、按键轨迹、存档内容或逐帧日志。主机 Windows/Linux 保持原有控制台行为，不自动启动此后台会话。日志可能含数据文件路径和错误信息，公开分享前请检查。

## 性能和失败边界

- 队列固定最多 128 条，单条不超过 896 字节，保留完整 UTF-8 字符；控制字符替换为空格，长记录明确标记 `[truncated]`。百分号按普通文字输出。
- 生产者使用 `try_lock`，满队列、锁竞争或已经停止时丢弃记录并计数；不会等待控制台写入。后台每 8 ms 空闲轮询，只有它调用 `sceClibPrintf`。线程栈配置 64 KiB，队列约 116 KiB，另有线程和分配器开销；这些是配置，不是实机测得的内存或时延。
- INFO/WARN/ERROR 才进入队列，DEBUG/TRACE 不转发。正常退出前打印 accepted/completed/dropped/write_failures 的**排空前快照**，Vita 对排空及线程终止采用150 ms等待预算，并在内核线程终止后join；不会把队列done当作pthread/TLS清理完成。超时不取消线程，主入口使用内核进程退出而非继续进入libc atexit。主机std::join的最终平台TLS清理可能超预算，返回值会标记超时。接收阻塞不无限等待；失败不会改用主线程同步输出或写盘。
- worker 创建失败时关闭日志但继续启动游戏；没有 CatLog、未接收、休眠、崩溃或断电时不保证送达，没有确认、重传和落盘。panic 只作尽力记录，硬件异常和进程强退可能丢失尾部记录。
- Vita 原生构建直接使用原生控制台出口，不依赖 SDL 日志回调。桌面 SDL 桥接仅在对应测试/配置使用；不劫持全局 stdout/stderr。

## 开发验证

```sh
cargo test --manifest-path native/Cargo.toml --locked --test diagnostic_log
cargo test --manifest-path native/Cargo.toml --locked --features test-input --test diagnostic_log
```

第一组使用内存/故障夹具验证 UTF-8、截断、控制字符、队列溢出、并发、阻塞接收端及有限退出。第二组额外通过真实 SDL 日志入口检查桥接和恢复。无需游戏资源，不访问真实存档。Vita 交叉构建检查 ABI/链接，不代表已经验证实机 CatLog → VitaDeck 的网络接收或性能；仍需在已配置的实机环境检查 `BOOT`、切换页面和 `EXIT`。

## UI 切换和卡顿记录（2026-12-20）

**Vita 默认启用，不需要创建 `profile-ui`。** 启动后会有：

```text
PERF UI auto=on revision=ui-stall-v1 threshold_ms=50 rate_limit_ms=1000 ...
```

- `PERF UI SWITCH`：页面、设置标签或存档分页改变；普通方向键选中项变化不单独刷日志。
- `PERF UI STALL`：一个已完成的活动帧总耗时超过50ms。包含该段慢帧数、切换数、最慢帧的前后页面/标签/分页、总耗时、update/render/present/pace四阶段耗时和最重阶段。
- 第一个事件立即记录；后续最多每秒一条摘要。限频期间的次数和**最慢样本**会保留，下一正常帧到达期限也会输出，不会因恢复流畅就永远不报告。退出或休眠边界另排空已有摘要，不把休眠时长记成卡顿。摘要不是每一帧的完整轨迹。
- `queue_dropped` 和 `sink_failures` 是本地队列丢弃/控制台调用失败累计数，不是网络收件确认。原有页面日志仍保留，但现在在该帧完成后输出；此前“状态变页即打印”不能证明新页面绘制没有卡顿。
- 只使用既有异步控制台队列，不改接收端、不逐帧写日志、不写文件。活动帧多做少量单调时钟读取和固定大小的统计；这不是已实机测得零开销的承诺。

需要更密集的每3秒均值/最大值窗口时，仍可手动使用 `ux0:data/Tsukihime-classic/profile-ui` 空文件开关。**默认关闭的是详细窗口，不是上述自动慢帧记录。** 原生后端不会伪造 SDL 工作计数或 GPU 计时。字段解释和复测步骤见 [UI 性能文档](vita-ui-performance.md)。

接收前先启动一份实际使用的VitaDeck日志服务，排除多实例占用/查看不同窗口，确认筛选包含 `[TSUKIHIME-2000]` 或 `PERF UI`。传输断连、队列溢出、固件阻塞、崩溃或断电仍可能丢失记录；没有已完成帧的永久卡死，不能凭此采样声称已捕获全部原因。


### 上一轮默认采样包（历史记录）

`ui-stall-v1` 本地VPK已同步 `dist/psvita/blueglass-native-local-fonts.vpk` 与 `release/blueglass-native-local-fonts.vpk`。SHA256：`b0973135257202d41904c2122364bde04f87123575bac059e04f64d91c8548f4`，33,097,110 bytes。新旧包只有eboot.bin变化，PAK/存档不动。原生187、兼容173、Python52及定向计时/输出/限频测试、交叉构建通过；套件重叠不累加。该版本尚无新实机采样结果，不把诊断增强写成性能修复。


### 剧情异常与字体优化候选（2026-12-20）

`BOOT ... revision=story-perf-v2` 区分本轮引擎；`PERF UI` 的 `ui-stall-v1` 仍是同一采样算法。修正保留日志线程句柄与Vita的线程退出等待，原生文字测量与绘制图集分离、字体输入采用有界LRU预读。新增文本失败参数及页面/VM next_pc上下文，不输出完整剧情。

**首个 `Invalid/oversized plain text run` 尚未在主机复现，不能把本轮候选包称为完整修复所有剧情崩溃。** 本地结果与实机复测步骤见[调查说明](story-crash-performance.md)。数据PAK、玩家存档与字体样式均不需要替换。
