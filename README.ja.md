# 月姫 Classic · PS Vita / Windows

[简体中文](README.md) · **日本語** · [English](README.en.md)

> **上流プロジェクト：[En-nagakiro/BlueGlassHD](https://github.com/En-nagakiro/BlueGlassHD)。** BlueGlassHD 2.2.1 をベースに、ランタイムを Rust/SDL2 で再実装し、PS Vita 向けに移植しています。En-nagakiro 氏と Blue Glass Engine Contributors に感謝します。メンテナー：ATSPwang618。TYPE-MOON 公式の配布物ではありません。

2000年版『月姫』の月夜のタイトル画面と NVL 形式の全文表示を残しつつ、携帯機向けに文字組みやメニューを調整しています。物理ボタン操作、シナリオチャート、CG・音楽鑑賞に対応しています。Vita 版のタイトル動画は AvPlayer / GXM を使用し、Windows 版でも同じデータパックを読めます。

## PS Vita 実機スクリーンショット

メンテナー提供の PS Vita 実機画像です。起動画面、シナリオ本文や各メニュー、ホーム画面のバブルと LiveArea を掲載しています。

| 起動画面 | タイトルメニュー |
| --- | --- |
| ![起動画面](docs/images/vita-startup.png) | ![タイトルメニュー](docs/images/vita-title-menu.jpg) |

| シナリオ本文 | シナリオメニュー |
| --- | --- |
| ![シナリオ本文](docs/images/vita-reading.jpg) | ![シナリオメニュー](docs/images/vita-story-menu.jpg) |

| シナリオチャート | 設定 |
| --- | --- |
| ![シナリオチャート](docs/images/vita-story-chart.jpg) | ![設定](docs/images/vita-settings.jpg) |

| CG鑑賞 | 音楽鑑賞 |
| --- | --- |
| ![CG鑑賞](docs/images/vita-cg-gallery.jpg) | ![音楽鑑賞](docs/images/vita-music-room.jpg) |

| PS Vita のバブル | LiveArea |
| --- | --- |
| ![PS Vita のバブル](docs/images/vita-home.jpg) | ![LiveArea](docs/images/vita-livearea.jpg) |

## インストール

1. [GitHub Actions](https://github.com/ATSPwang618/oldtsik-vita/actions/workflows/vita-build.yml) の成功したビルドから `tsukihime-classic-vita-engine` をダウンロードします。`blueglass-native.vpk` と同名の JSON が入っています。タイトル動画2本、起動ロゴ4枚、カスタム LiveArea と電子マニュアルは VPK に同梱されています。
2. **BlueGlassHD 2.2.1 Windows 版、Hawkwin v0.97 シナリオ修正パッチ、指定フォントのフォルダー、未適用の ONS 版『月姫』v1.4** の4点をそれぞれ用意して展開します。[データパック作成ガイド（中国語）](docs/user-data-and-release.md)に沿って、リポジトリのルートで `python -m vita_asset_pipeline` を実行します。VitaSDK は不要です。入力はアップロードされず、`Tsukihime-classic.pak` がローカルに生成されます。
3. VPK（バブル名 `Tsukihime-2000`）をインストールします。PAK は展開せず `ux0:data/Tsukihime-classic/Tsukihime-classic.pak` にコピーし、更新時は同じフォルダーの `saves/` を残してください。

## ドキュメントとライセンス

[ドキュメント一覧](docs/README.md) · [互換性と検証範囲](docs/compatibility.md) · [MIT ライセンス](native/LICENSE) · [サードパーティー表記](docs/third-party.md)

ゲームの原本データ、修正パッチ、持ち込みフォント、セーブデータ、私用のフォント同梱版 VPK は配布していません。生成した PAK の再配布はご遠慮ください。実機画像は、全ルート、スリープ復帰や長時間プレイの検証完了を示すものではありません。
