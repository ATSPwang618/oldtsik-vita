# Tsukihime Classic 双输入资源流水线

完整保留此模块及其 `bundled/`、`alignment/` 和 `ui/`。从上一级目录执行，准备 Python 3.11+、Git 及支持 `libvorbis` 的 FFmpeg。

```powershell
python -m pip install -r vita_asset_pipeline/requirements.txt
python -X utf8 -m vita_asset_pipeline --blueglass "old-game/BlueGlassHD-2.2.1-win" --ons "old-game/月姬 v1.4"
```

只需 BlueGlassHD Windows 2.2.1 和未打补丁的 ONS 月姬 v1.4。输出为 `dist/psvita/player-build/Tsukihime-classic/Tsukihime-classic.pak`，目标已存在时请指定新的 `--output`。`--engine-dir` 仅用于可选引擎核验。安装时另取同版 VPK，不需要再复制字体、脚本或报告。

| 模块 | 作用 |
| --- | --- |
| `cli`、`bundled/sha256.json` | 校验两份游戏来源与三份脚本、四款字体，隔离构建并在全部检查通过后交付。 |
| `story`、`hawkwin` | 编译中文程序，比较原版 0.txt 和内置修正版，不改动玩家输入。 |
| `localization`、`story_alignment`、`catalogue` | 以修正后的中文为基准，根据已复核映射生成英文和日文，验证控制标记、选项目标与界面词表。 |
| `assets`、`title`、`transition_masks` | 转换美术、音频、字体和转场；`remake_cursor` 可选。 |
| `validation`、`pak` | 核对资源引用和音频，写入单文件 TSIPAK01 并逐项回读。 |
| `vpk`、`title_video` | 独立的引擎封装和演示素材检查，不把玩家数据放进公开 VPK。 |

脚本及字体的权利归相应权利人所有，不适用引擎的 MIT 许可。请勿再分发成品 PAK。详见[生成与安装](../docs/user-data-and-release.md)。
