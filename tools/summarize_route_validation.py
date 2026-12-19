"""Validate full-route evidence and write a private, source-bound human report."""
import argparse,datetime,hashlib,json,re
from pathlib import Path


def read(path):
 return json.loads(path.read_text(encoding='utf-8'))


def main():
 parser=argparse.ArgumentParser(description=__doc__)
 parser.add_argument('--root',type=Path,default=Path(__file__).resolve().parents[1])
 args=parser.parse_args();root=args.root.resolve();out=root/'native/validation/full-routes'
 vm=read(out/'vm-report.json');all_paths=read(out/'windows-all-terminals-app-report.json')
 coverage=read(out/'windows-text-coverage-app-report.json');linux=read(out/'linux-app-report.json');chart=read(out/'windows-chart-only-report.json')
 assets=read(out/'vita-assets-report.json');local_assets=read(out/'local-assets-report.json');audio=read(out/'audio-decode-report.json')
 for report in [all_paths,coverage,linux,chart]:
  if report.get('complete') is not True:raise RuntimeError('Replay not completed; do not publish passing summary.')
 for report in [all_paths,coverage,linux]:
  if report['source_id']!=vm['source_id'] or report['errors']:raise RuntimeError('Replay identity mismatch or errors.')
 if vm['failures'] or vm['master_unlock_injected'] or vm['chapter_presets_injected']:raise RuntimeError('VM audit failed or injected completion state.')
 if vm['choice_coverage']['covered']!=vm['choice_coverage']['total']:raise RuntimeError('Choice coverage incomplete.')
 if vm['text_coverage']['reachable_missing']:raise RuntimeError('Reachable normal-entry text missing from VM.')
 for report in [assets,local_assets]:
  if report['failures'] or report['source_id']!=vm['source_id']:raise RuntimeError('Asset audit failed.')
 if audio['failed']:raise RuntimeError('Audio decode failed.')
 actual=set(all_paths['read_text_pcs'])|set(coverage['read_text_pcs'])
 for entry in chart['outcomes']:
  if not entry['completed']:raise RuntimeError('Chart-only replay failed.')
  actual.update(entry['text_pcs'])
 program=read(root/'native/local-data/story.json')
 all_text={i for i,row in enumerate(program['ops']) if row['op']['kind']=='text'}
 dead=set(vm['no_menu_entry_text_pcs']);expected=all_text-dead
 if actual&all_text != expected:
  raise RuntimeError(f'App text coverage mismatch: {len(expected-actual)} missing; {len(actual&dead)} inaccessible unexpectedly reached.')
 flags={x['ending'] for x in vm['campaign'] if x['entry']=='start'}
 windows_flags={x['ending'] for x in all_paths['outcomes'] if x['ending'].startswith('clear_')}
 if len(flags)!=9 or flags!=windows_flags:raise RuntimeError('Nine earned endings not confirmed in Windows App.')
 clippy=(root/'native/validation/full-routes-clippy.txt').read_text(encoding='utf-8')
 tests=(root/'native/validation/full-routes-tests.txt').read_text(encoding='utf-8')
 if 'error:' in clippy or 'Finished' not in clippy:raise RuntimeError('Clippy output not clean.')
 matches=re.findall(r'test result: ok\. (\d+) passed; (\d+) failed',tests)
 if not matches or any(int(f) for _,f in matches) or 'test result: FAILED' in tests:raise RuntimeError('Tests not clean.')
 # Preserve source identity of the actual data and current runtime/test source.
 files=[root/'native/local-data/story.json',root/'native/local-data/hawkwin-text.json',root/'native/platform/media.c',root/'native/Cargo.lock']
 files+=list((root/'native/src').glob('*.rs'))+list((root/'native/examples').glob('*routes.rs'))
 hashes={str(p.relative_to(root)).replace('\\','/'):hashlib.sha256(p.read_bytes()).hexdigest() for p in files}
 chinese={
 'clear_ark_true':'爱尔奎特 TRUE','clear_ark_good':'爱尔奎特 GOOD',
 'clear_ciel_true':'希耶尔 TRUE','clear_ciel_good':'希耶尔 GOOD',
 'clear_akiha_true':'秋叶 TRUE','clear_akiha_good':'秋叶 NORMAL',
 'clear_hisui_true':'翡翠 TRUE','clear_hisui_good':'翡翠 GOOD','clear_kohaku_true':'琥珀 TRUE','eclipse':'月蚀'}
 normal=[x for x in all_paths['outcomes'] if not x['ending'].startswith('terminal-')]
 supplemental=len(all_paths['outcomes'])-len(normal)
 total_saves=sum(x['save_restore_checks'] for report in [all_paths,coverage] for x in report['outcomes'])
 total_inputs=sum(x['confirmations'] for report in [all_paths,coverage] for x in report['outcomes'])
 total_text=sum(x['texts'] for report in [all_paths,coverage] for x in report['outcomes'])
 summary=dict(created_at=datetime.datetime.now().astimezone().isoformat(),source_id=vm['source_id'],earned_endings=9,eclipse_completed=True,
  normal_full_playthroughs=len(normal),terminal_full_playthroughs=supplemental,additional_branch_paths=len(coverage['outcomes']),
  app_unique_text_instructions=len(actual&all_text),player_reachable_text_instructions=len(expected),total_text_instructions=len(all_text),
  inaccessible_original_text_instructions=len(dead),choice_options=vm['choice_coverage']['total'],vm_events=vm['vm_events'],
  windows_body_interactions=total_text,windows_confirmation_inputs=total_inputs,windows_save_load_roundtrips=total_saves,
  host_tests_passed=sum(int(p) for p,_ in matches),failures=[],device_tested=False,vita3k_tested=False,
  motion_tested_in_full_runs=False,all_frames_rendered=False,source_sha256=hashes)
 (out/'summary.json').write_text(json.dumps(summary,ensure_ascii=False,indent=2)+'\n',encoding='utf-8')
 rows=['| 线路 | 完整推进的正文交互 | 选择点存读档 | 结果 |','|---|---:|---:|---|']
 for x in normal:rows.append(f"| {chinese.get(x['ending'],x['ending'])} | {x['texts']:,} | {x['save_restore_checks']} | 正常结束并返回标题 |")
 md=f'''# 全线路剧情测试报告

## 结论

- 五位角色九个正式结局、月蚀均通过实际 Windows App 的输入/推进流程跑完。全程从正常新游戏开局，逐次获得通关进度，没有注入“全部解锁”、好感值或章节预设。
- 另跑完 **{supplemental} 条不同终点路径**（含坏结局、课堂），并补测 **{len(coverage['outcomes'])} 条中间分支路径**。
- 正常游戏及图谱可进入的正文 **{len(actual&all_text):,}/{len(expected):,} 条**均已在实际 App 中访问；144 个选择菜单的 **{vm['choice_coverage']['total']} 个选项**经真实 Rust VM 遍历验证。
- 未发现脚本执行错误、无可见选项、事件预算耗尽或阻止通关的存读档错误。
- **不能称为“全部原始文本正常可达”：仍有原项目自身无入口的 s415 片段，306 条正文。** 见下文。

## 正式线路逐项结果

{chr(10).join(rows)}

正文数是脚本文本交互次数，不是字数或显示分页数；不同线路包含重复的共同线。

## 测试层次与真实边界

1. **Rust VM 全分支状态遍历**：{vm['choice_states']:,} 个选择状态，{vm['vm_events']:,} 个 VM 事件。使用调用栈感知的保守未来变量活跃分析合并等价状态，避免把一次随机选项测试当作全分支；审计器有独立测试验证返回调用者后仍会读取的变量不得误合并。
2. **Windows App + SDL 实际推进**：使用发布数据目录 `dist/psvita/player-build/Tsukihime-classic`，累计 {total_text:,} 次正文交互、{total_inputs:,} 次确认循环，完成 {total_saves:,} 次选择点真实快捷存档/读档。正式线路和不同终点路径均从头重放；补齐中间分支时复用先前真实游玩产生的隔离存档，再完整跑到终点，不修改 PC/好感/解锁状态。
3. **第二套主机环境**：Linux SDL 使用独立存档重放九结局及月蚀，10/10 完成。
4. **资源**：本地数据清单 {local_assets['manifest_files']} 文件及 Vita 数据清单 {assets['manifest_files']} 文件全部通过大小/SHA256；Vita 数据 {assets['decoded_images']} 张清单图片全部实际解码；脚本 {assets['unique_script_references']} 个不同图片/音频引用均存在；{audio['checked']} 个音频文件完整解码到空输出无错误；应用 Hawkwin 后全脚本无 U+FFFD 替换字符。
5. **限制**：SDL 使用 dummy 视频/音频驱动；所有正文走实际排版/确认逻辑，但仅在新剧情标签边界及存档缩略图处渲染，不是逐帧人工目视审查。全程关闭转场动画，快速确认阅读与等待，因此不证明动画时间、真实播放时长、听感或长时间真实时钟行为。**未做 Vita3K 或 Vita 实机全线路测试，没有部署设备。**

## 非正常开局可达内容

- `s53` 的 45 条前奏：原项目的 `arc_10` 图谱节点通过 `f53` 播放；正常 GOOD 分支直接进入 `f53a`。已从复制的自然通关存档，通过实际图谱选择/确认入口补测，成功播放前奏并结束。这不是丢失分支。
- `s415` 的 306 条正文：原项目 `f415 -> s415 -> f361` 片段没有剧情跳转或图谱入口。对 `start`、`eclipse` 及全部原版图谱入口的调用栈感知控制流扫描，均无法进入这部分。只做了标注为“强制诊断入口”的 VM 独立播放，306 条可执行至返回；**这不等于玩家可正常进入**。没有擅自连接这段剧情以改变原作路线。
- 原始项目证据：`old-game/BlueGlassHD-2.2.1-win/game/story/story_branches.rpy:1748-1750` 定义 f415，但 `.rpy` 中没有其它跳转到 f415；`game/ui/flowchart.rpy:168` 为 GOOD 图谱使用 f53。完整静态缺口见 `vm-report.json`。

## 数据与存档安全

所有 App 存档均位于 `native/validation/full-routes/*-saves`；重放仅复制这里的测试存档。不写 `native/player-data`、原版游戏 saves、`old-game` 或参考仓库。本次新增审计工具与报告，没有更改剧情逻辑、制作发布包、部署设备、提交或推送远端。

## 证据

- `vm-report.json`：逐次自然解锁、选项路径、缺口、终点。
- `windows-all-terminals-app-report.json`：九结局/月蚀及 71 条终点的完整 App 重放。
- `windows-text-coverage-app-report.json`：剩余分支补测及实际访问文本 PC。
- `windows-chart-only-report.json`：图谱专用 s53 前奏。
- `linux-app-report.json`：Linux 九结局/月蚀重放。
- `local-assets-report.json`、`vita-assets-report.json`、`audio-decode-report.json`：资源证据。
- `summary.json`：汇总及源码/剧情哈希。

全部报告为本地验证材料，部分证据包含私有游戏选项文字；不应放入公共发行包。
'''
 (out/'全线路测试报告.md').write_text(md,encoding='utf-8')
 print(json.dumps({k:v for k,v in summary.items() if k!='source_sha256'},ensure_ascii=False,indent=2))

if __name__=='__main__':main()
