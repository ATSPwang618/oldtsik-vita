# 月姫 Classic · PS Vita / Windows

[简体中文](README.md) · **日本語** · [English](README.en.md)

> **上流プロジェクト：[En-nagakiro/BlueGlassHD](https://github.com/En-nagakiro/BlueGlassHD)。** BlueGlassHD 2.2.1 をベースに、ランタイムを Rust（PS Vita はネイティブ GXM、Windows は SDL2）で再実装し、PS Vita 向けに移植しています。En-nagakiro 氏と Blue Glass Engine Contributors に感謝します。メンテナー：ATSPwang618。TYPE-MOON 公式の配布物ではありません。

2000年版『月姫』の月夜のタイトル画面と NVL 形式の全文表示を残しつつ、携帯機向けに文字組みやメニューを調整しています。物理ボタン操作、シナリオチャート、CG・音楽鑑賞に対応しています。Vita 版のタイトル動画は AvPlayer / GXM を使用し、Windows 版でも同じデータパックを読めます。

> ネイティブ移行：Vita は SDL を使わず、GXM・ネイティブ入力/音声・AvPlayer を使用します。掲載画像は旧版の実機資料であり、**新バックエンドの実機・性能・スリープ検証を示すものではありません**。Windows は SDL2 を継続します。[移行記録](docs/native-gxm-migration.md)。

## PS Vita 実機スクリーンショット

メンテナー提供の PS Vita 実機画像です。起動画面、シナリオ本文や各メニュー、ホーム画面のバブルと LiveArea を掲載しています。

<table width="100%">
  <tr>
    <th width="50%" align="center">起動画面</th>
    <th width="50%" align="center">タイトルメニュー</th>
  </tr>
  <tr>
    <td width="50%" align="center">
      <a href="docs/images/vita-startup.png"><img src="docs/images/previews/vita-startup.jpg" alt="起動画面" width="480" height="272" loading="lazy"></a>
    </td>
    <td width="50%" align="center">
      <a href="docs/images/vita-title-menu.jpg"><img src="docs/images/previews/vita-title-menu.jpg" alt="タイトルメニュー" width="480" height="272" loading="lazy"></a>
    </td>
  </tr>
  <tr>
    <th width="50%" align="center">シナリオ本文</th>
    <th width="50%" align="center">シナリオメニュー</th>
  </tr>
  <tr>
    <td width="50%" align="center">
      <a href="docs/images/vita-reading.jpg"><img src="docs/images/previews/vita-reading.jpg" alt="シナリオ本文" width="480" height="272" loading="lazy"></a>
    </td>
    <td width="50%" align="center">
      <a href="docs/images/vita-story-menu.jpg"><img src="docs/images/previews/vita-story-menu.jpg" alt="シナリオメニュー" width="480" height="272" loading="lazy"></a>
    </td>
  </tr>
  <tr>
    <th width="50%" align="center">シナリオチャート</th>
    <th width="50%" align="center">設定</th>
  </tr>
  <tr>
    <td width="50%" align="center">
      <a href="docs/images/vita-story-chart.jpg"><img src="docs/images/previews/vita-story-chart.jpg" alt="シナリオチャート" width="480" height="272" loading="lazy"></a>
    </td>
    <td width="50%" align="center">
      <a href="docs/images/vita-settings.jpg"><img src="docs/images/previews/vita-settings.jpg" alt="設定" width="480" height="272" loading="lazy"></a>
    </td>
  </tr>
  <tr>
    <th width="50%" align="center">CG鑑賞</th>
    <th width="50%" align="center">音楽鑑賞</th>
  </tr>
  <tr>
    <td width="50%" align="center">
      <a href="docs/images/vita-cg-gallery.jpg"><img src="docs/images/previews/vita-cg-gallery.jpg" alt="CG鑑賞" width="480" height="272" loading="lazy"></a>
    </td>
    <td width="50%" align="center">
      <a href="docs/images/vita-music-room.jpg"><img src="docs/images/previews/vita-music-room.jpg" alt="音楽鑑賞" width="480" height="272" loading="lazy"></a>
    </td>
  </tr>
  <tr>
    <th width="50%" align="center">PS Vita のバブル</th>
    <th width="50%" align="center">LiveArea</th>
  </tr>
  <tr>
    <td width="50%" align="center">
      <a href="docs/images/vita-home.jpg"><img src="docs/images/previews/vita-home.jpg" alt="PS Vita のバブル" width="480" height="272" loading="lazy"></a>
    </td>
    <td width="50%" align="center">
      <a href="docs/images/vita-livearea.jpg"><img src="docs/images/previews/vita-livearea.jpg" alt="LiveArea" width="480" height="272" loading="lazy"></a>
    </td>
  </tr>
</table>

## インストール

[PSVitaAlive ストアページ](https://vegettosan.github.io/PSVitaAlive/app.html?title_id=BGHD00001)

1. [GitHub Actions](https://github.com/ATSPwang618/oldtsik-vita/actions/workflows/vita-build.yml) の成功したビルドから `tsukihime-classic-vita-engine` をダウンロードします。`blueglass-native.vpk` と同名の JSON が入っています。タイトル動画2本、起動ロゴ4枚、カスタム LiveArea と電子マニュアルは VPK に同梱されています。
2. **Windows 版 BlueGlassHD 2.2.1** と **パッチ未適用の ONS 版『月姫』v1.4** の2点を展開します。リポジトリ一式を取得し、ルートで次のコマンドを実行します（[作成ガイド・中国語](docs/user-data-and-release.md)）。
3. VPK（バブル名 `Tsukihime-2000`）をインストールします。PAK は展開せず `ux0:data/Tsukihime-classic/Tsukihime-classic.pak` にコピーし、更新時は同じフォルダーの `saves/` を残してください。

**中国語・英語・日本語の3言語版が標準です。** Hawkwin v0.97 修正版の中国語、英語と日本語のシナリオ、フォント4種を同梱しています。タイトル画面の設定から表示とシナリオの言語を切り替えます。セーブデータは言語ごとに独立しています。

```powershell
python -m pip install -r vita_asset_pipeline/requirements.txt
python -X utf8 -m vita_asset_pipeline --blueglass "old-game/BlueGlassHD-2.2.1-win" --ons "old-game/月姬 v1.4"
```

`dist/psvita/player-build/Tsukihime-classic/Tsukihime-classic.pak`

## ドキュメントとライセンス

[ドキュメント一覧](docs/README.md) · [VitaDeck ログ（中国語）](docs/vitadeck-logging.md) · [互換性と検証範囲](docs/compatibility.md) · [MIT ライセンス](native/LICENSE) · [サードパーティー表記](docs/third-party.md)

ゲーム本体、セーブデータ、生成済み PAK、私用のフォント同梱版 VPK は配布していません。スクリプトとフォントはエンジンの MIT ライセンスの対象外です。生成した PAK は再配布しないでください。実機画像は全ルートや長時間動作の検証完了を示すものではありません。
