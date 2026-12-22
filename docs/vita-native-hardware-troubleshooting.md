# 原生 Vita 首次实机：黑屏与爆音排查（2026-12-20）

> 后续用户已确认双缓冲/投影修复包不再黑屏、可以进入游戏。尚未明确确认爆音是否全部消失，不扩大为音频/性能验收。用户定位到两个VitaDeck实例的接收混淆后，正在补齐默认UI慢帧日志；当前日志包与字段见 [日志说明](vitadeck-logging.md)。下文保留首次故障/修复包的历史证据与原哈希，不代表当前最新包。

## 用户报告与证据边界

用户在实际 PSVita 安装后报告黑屏、爆音。日志出现 `UI ready`、多次 `TITLE native video loop` 以及恢复后的重新打开。这说明那些时点实际App/AvPlayer取帧控制流仍在工作，不证明屏幕已经正确呈现，也不能单凭日志传输连接断开就认定游戏崩溃。上一次本地迁移检查没有执行物理GPU/音频设备，这份实机报告使实际运行状态成为**已知异常，待修复包复测**，不能继续沿用“仅剩一般验收”的描述。

频率日志显示代码请求444/222/222/111、读取500/222/222/166；四个setter返回0不等于频率已按请求生效。外部时钟策略是需要用户确认的环境信息，但没有证据表明它造成本次黑屏/爆音，本次不以改频率或要求卸载插件代替修复。

## 定位到的两处实现缺陷

### 1. PCM接受与播放完成不是一回事

原来的 `VitaOutput.write` 直接把worker同一块混音scratch指针传入 `sceAudioOutOutput`。接受返回后worker立即覆写这块内存，音频端口可能仍在读取，缺少独立的硬件持有期；最后drain时scratch生命周期也没有由输出驱动自行保证。

现在真实输出驱动持有两块64字节对齐的独立PCM缓冲，逐次交替；caller可以立即复用scratch，而刚被接受的slot保持不变，最终close/drain发生时两个slot仍然存活。每块512帧/48kHz/S16立体声，不改变解码/混音/音量规则，不通过静音掩盖问题。

`native/tests/native_audio_output.rs` 直接包含生产Rust驱动，以“延后读取前一块”的原生ABI模拟器检查32次提交、两地址交替和最终drain。旧实现确实失败，修复后通过。旧的Output测试立即复制PCM，C端口mock也立即返回，二者不能暴露这个持有期错误。该专项现加入 `tools/test-native-audio.sh`。

### 2. GPU投影矩阵未匹配所复用GXP的上游ABI

C GXM提交原先使用负Z平移，和复用的SDL 2.32.8着色器对应的正Z平移不一致。现将 `matrix[14]` 从-1修正为+1，恢复同一orthographic near=0/far=1约定，不修改UI布局/字体/顶点风格。

`tests/native_gxm_device_mock.c` 新增对实际提交uniform的门槛，旧实现失败、修复后通过。此前CPU光栅对照只检查绘制命令和文字纹理，不执行该GXP/uniform，不能将其通过当作投影正确的证据。此缺陷是黑屏的具体候选原因，**仍需实机确认是否完全解决显示问题**；不把矩阵回归通过描述为已经复现实机屏幕。

## 新增少量运行诊断

通过既有VitaDeck异步日志队列输出，不在渲染线程直接访问传输：

- `AUDIO native output ... owned_buffers=2`：实际原生音频端口与双缓冲驱动已打开。
- `AUDIO first PCM accepted peak_s16=... owned_buffers=2`：首次接受非零混音输出，峰值只打印一次，不是听感证明。
- `GXM present=... framebuffer_grid=32 nonblack=... peak_rgb=... projection_z=+1`：第1/60/600次提交前finish后只读采样GPU帧缓冲的32个点。不是每帧读回、不是截图写盘，也不证明显示面板/scanout成功。首帧淡入alpha为0时全黑正常；后续logo/标题若仍全黑值得继续调查。
- 既有 `TITLE ... active/loop` 仍仅证明播放器和合成调用路径，没有被重新定义为显示成功。

## 修复包复测步骤

1. 先降低主机音量。仅更新同一TITLE_ID的修复VPK，**不删除或重建Tsukihime-classic数据包，不动saves**。
2. 从完整退出后重新启动，记录四张logo是否可见、标题按钮/视频是否可见、音乐是否正常；不要只截取AvPlayer部分日志。
3. 请保留从BOOT开始到首页稳定后的完整日志，检查上述新标记以区分旧安装包与修复包。没有标记也可能是接收器启动过晚，不直接推断未安装。
4. 低音量测试音乐开关、进出设置和正文，记录爆音是否消失；能显示后再检查视频开关及静态背景。
5. 如仍黑屏，提供GXM第60/600次采样、开场logo可见性、按钮声音和是否响应；这些将区分GPU缓冲、离屏合成和最终屏幕呈现的问题。不要因一个候选修复失败而清理玩家档或反复重制数据包。

本地证据保存在忽略目录 `native/validation/native-gxm/hardware-black-audio-20261220/`，包含原日志摘录、修改前字节、上游只读参考、红绿测试、构建和发行哈希。新包需实机复测，不作“已解决全部实机问题”或性能提升承诺。没有自动推送或设备部署。

## 本地修复包与验证记录

两处同一自用VPK已更新：`dist/psvita/blueglass-native-local-fonts.vpk`、`release/blueglass-native-local-fonts.vpk`。33,093,821 bytes，SHA256：

```text
9b19e1c26ce6748e94f1fd5d05aaca82874acdd51850c5cf427f9fe77786be1d
```

新旧69个包内条目只有eboot.bin变化；全部字体、视频、logo、LiveArea、说明书及许可保持原字节。15组本地检查返回0：原生Rust/doc177通过、旧参考163通过、Python52通过，35个实际App像素样本在原阈值内，C ASan/UBSan、音视频/系统专项、Clippy、fmt和Vita/Windows交叉构建通过。套件有重叠，不相加作为独立测试数；这些都不是修复后实机通过证据。

原生游戏ELF SHA256：`29e7e7fbec56aeb968ac42f071f31698b2b37dc4f4777b93f6c2e8369c56bc2b`。仍为真实App而非probe，无禁止SDL/GL包装接口。JSON sidecar标记 `hardware_retest_required=true`；前包已本地备份。未推送、未部署，等待用户实机复测。
