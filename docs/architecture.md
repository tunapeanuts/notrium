# 設計と性能の記録

## 現在の構成

`Vault` が Markdown ファイルの索引と小さな本文を保持し、`Editor` が編集中の行と Undo 履歴を持つ。`main.rs` は起動引数を処理して `App` を起動する。`app/mod.rs` が Vault、Editor、設定とバックアップを組み合わせ、`app/state.rs` が画面選択・操作位置・アニメーションなどのセッション状態を持つ。`app/cache.rs` は Graph、プレビュー、本文、カレンダーなどの派生データを保持し、各データの更新番号や表示条件で再利用を判定する。`app/input.rs` がキー入力による遷移、`app/storage.rs` が保存、`app/runtime.rs` が端末イベントとタイマーを扱う。入力処理とタイマーは端末なしでテストできる。`ui` が各画面を描き、`graph` がメモ同士のリンクから建物の配置を作る。リンクは `vault::note_links` が、`[[メモ]]` と、`.md` を指す Markdown リンク `[表示](メモ.md)` の両方から読む。Markdown リンクのパスはリンクを書いたメモのフォルダから解き、ファイル名だけなら `[[メモ]]` と同じく名前で探す。コードの中のリンクは数えない。編集内容を保存すると通常の `.md` ファイルが更新され、Vault がリンクと更新時刻を反映する。

`App` は `ViewState` と `AppCaches` をそれぞれ一つのフィールドとして所有する。描画器は画面状態を読み、入力処理がそれを更新する。キャッシュの内部は `app/cache.rs` に閉じ、画面側は `App` の取得メソッドから結果を受け取る。`app/tests.rs` には入力・保存・キャッシュ更新の結合テストを置く。

Editor のキーは `keymap.rs` が、名前の付いた動作（`line_start`、`save` など）への対応表として持つ。表は `normal`、`visual`、`insert` と、どのモードでも効く Ctrl と Alt のキーの `global` の 4 つで、ビジュアルモードはノーマルモードの移動のキーも使う。`config.rs` が利用者の `~/.config/notrium/config.toml` を読み、標準の表に重ねる。`editor/input.rs` は表で引いた動作を実行し、保存や画面の切り替えのようなアプリの動作は `EditorAction` として `App` に返す。ヘルプと Editor 下部の案内は、表からキーの表記を引いて表示する。`Editor` の動作の実行は `editor/input.rs`、`:table` は `editor/table.rs`、エディタ横のメモのツリーは `app/files.rs` と `ui/files.rs`、貼り付け（bracketed paste）は `editor/paste.rs`、数式の記号変換と二次元組版はそれぞれ `ui/math/symbols.rs` と `ui/math/block.rs` に分けた。Mermaid の図は `ui/mermaid.rs` が種類を見分ける。フローチャートと状態遷移図は `ui/mermaid/flowchart.rs`、クラス図と ER 図は `ui/mermaid/classes.rs` が箱と線に読み、`ui/mermaid/layered.rs` が Sugiyama の方法で並べる（層への順位付け、交差を減らす並べ替え、つながる先の中央への位置の均し、横へずれる線ごとのトラック）。シーケンス図は `ui/mermaid/sequence.rs` が描く。どれも `ui/mermaid/canvas.rs` の格子に描き、線は交わる所で罫線をつなぐ。プレビューの幅に収まらなければ、箱の中の語を狭く折り直し、横向きの図は縦向きに組み直す。それでも収まらない図はコードのまま表示し、見出しに必要な幅を出す。大きなテスト群は各モジュールの `tests.rs` に置き、動作と画面描画を同じモジュールの公開範囲で検証する。

Graph は `graph.rs` に公開モデルと組み立て、`graph/links.rs` にリンク解決、`graph/topology.rs` に建物への分割、`graph/placement.rs` に街の配置を置く。建物の正面、単独のメモの柱、町の地図の点字図案、凡例に出す名前は、yozakura-gallery の `ui/` にある ui ファイル（ヨーロッパ風の `european.rs` と日本風の `japanese.rs`）が持つ。yozakura-gallery のビルドスクリプトがそのフォルダの場所を伝え（`DEP_YOZAKURA_GALLERY_UI`）、notrium の `build.rs` が 2 つのファイルを `graph_ui.rs` のモジュールとして取り込む。利用者が設定フォルダの `ui/*.rs` に置いた ui も、テーマと同じ仕組みでビルドして読み込み（後述）、`UiId::Plugin(n)` で指す。どの ui で描くかは、Vault の `.notrium/ui` に保存した選択（Graph の `u`、起動時だけなら `--ui`）が決め、選んでいなければテーマの `ARCHITECTURE` が決める。建物の形とメモの置き場所はどの ui でも同じである。街の画面は `ui/plan.rs` が描画をまとめ、`ui/plan/layout.rs` が表示領域への配置を持つ。描画用の配置と Vault の索引を別の責務として扱う。

描画器は Editor の表示行数と幅、Graph の階数を戻り値で返す。実行ループが描画後に `App` へ反映し、描画器が画面状態を書き換えない。編集欄は長い行を欄の幅で折り返す。単語の前や漢字の前後で折り、句読点で行を始めない。色分けして折り返した行は、メモ、編集番号、テーマ、行、幅をキーに、最大 256 行分を再利用する。スクロール位置は、カーソルの表示行が欄に収まるように、折り返し後の行数で決める。コードブロックの判定と語数も編集番号が変わるまで再利用する。既存の Graph とプレビューのキャッシュも継続して使う。

Home では更新順とフォルダ件数を `Vault` にキャッシュし、総語数は保存時に更新する。Calendar は選択フォルダと Vault の更新番号で日付索引を再利用する。Graph のリンクとバックリンクは同じ `LinkIndex` で一度解決し、リンク変更時だけ再構築する。これにより、画面を描くたびの全ノート走査と並べ替えを避ける。索引の更新は `Vault` の作成・保存・削除処理が担う。

Vault が保持する本文は最大 8 MiB。収まらないメモは、リンク、語数、冒頭の抜粋と検索候補を絞るフィルタだけを持ち、開くときにファイルから本文を読む。検索はフィルタで候補を絞った後、実際の本文で照合するため結果は正確である。共通語が多い検索ではディスクの読み込みが発生する。

## 計測

無視設定の `perf_smoke_thousand_notes` テストは一時的な Vault を作り、Ratatui の TestBackend で各画面を 100×30 セル、10 フレームずつ描く。下表はこの環境での release ビルド、`--no-motion`、短いメモ 10,000 件、20 件ごとに循環する WikiLink を使った実測値。検索は本文と題名を含む。値は操作ごとの平均値で、性能保証値ではない。

| 操作 | 初回計測 | 今回 |
| --- | ---: | ---: |
| 10,000 件の Vault を開く | 48.6 ms | 54.3 ms |
| 本文と題名を検索する | 1.00 ms | 0.97 ms |
| Home の 1 フレーム | 9.14 ms | 2.12 ms |
| 短いメモの Editor の 1 フレーム | 3.79 ms | 0.25 ms |
| Graph の 1 フレーム | 19.48 ms | 2.01 ms |

大きな Vault の測定では、1,000 件それぞれに約 64 KiB の本文を入れた。約 64 MiB の本文に対し、Vault に保持した本文は 8.33 MiB、計測時の常駐メモリは約 12.6 MiB。全メモに共通する語の本文検索は約 10.9 ms。512 KiB の長い1行を含むメモでは、Editor はプレビューなしで約 0.32 ms、プレビューありで約 4.94 ms / フレームだった。

```bash
NOTRIUM_BENCH_NOTES=10000 cargo test --release --offline perf_smoke_thousand_notes -- --ignored --nocapture
NOTRIUM_BENCH_NOTES=1000 NOTRIUM_BENCH_EACH_KB=64 cargo test --release --offline perf_smoke_thousand_notes -- --ignored --nocapture
NOTRIUM_BENCH_LONG_LINE_KB=512 NOTRIUM_BENCH_PREVIEW=0 cargo test --release --offline perf_smoke_thousand_notes -- --ignored --nocapture
```

Graph の計測では `NOTRIUM_BENCH_LINKS=cycle|none|chain|hub` でリンクの形を変えられる。出力はリンク索引と街の構築時間、各画面の初回描画とその後9フレームの平均を分けて表示する。例えば次は孤立ノートが多い Vault の負荷を見る。

```bash
NOTRIUM_BENCH_NOTES=10000 NOTRIUM_BENCH_LINKS=none cargo test --release --offline perf_smoke_thousand_notes -- --ignored --nocapture
```

今回の配置処理変更を同じマシンで各1回測ったところ、1万件の街の構築は `cycle` で約39 msから約26 ms、`none` で約108 msから約45 msになった。街を開いた後の1フレームはどちらも約1 ms未満だった。候補の建物と空き区画の集合を使い回し、孤立ノートの配置では候補が必要数に満たない領域を先に数だけで判定した。Graph の静止画18枚は変更前とセル単位で一致した。これらは TestBackend での参考値であり、実端末の描画時間や実 Vault のノート分布は含まない。

索引キャッシュの追加後、同じ10,000件の `cycle` Vault では、Home の継続フレームが約1.45 msから約1.08 ms、Graph の建物詳細の継続フレームが約0.56 msから約0.11 msになった。いずれも単発測定で、描画サイズは100×30セル。初回フレームは索引の構築を含むため、継続フレームとは分けて見る。

このテストは描画と検索を測り、Linux では `/proc/self/status` の常駐メモリ量も表示する。端末への転送と実際のキー入力の遅延は含まない。表示したメモリ量は、Vault の読み込み直後のプロセス全体の値である。実際に使う Vault でも確認が必要。

## テーマの追加

テーマは `App` が選び、Vault 内の `.notrium/theme` に保存する。テーマごとの名前、ヘッダーのロゴ、配色、Graph を描く ui の名前、Home の背景、Editor の線画は、テーマのファイルから取り、`theme::Theme` にまとめる。notrium に入っている 8 つのテーマは、yozakura-gallery の `themes/` にあるテーマファイルである。yozakura-gallery のビルドスクリプトが `links` のメタデータでそのフォルダの場所を伝え（`DEP_YOZAKURA_GALLERY_THEMES`）、notrium の `build.rs` がそこから 8 つのファイルを `theme/builtin.rs` のモジュールとして取り込む。日本のテーマ（`midnight-tokyo`、`mount-fuji`、`yozakura`、`kiyomizu`）は Graph を日本風の ui で描く。`mont-saint-michel` はモンサンミッシェルの海辺、`edinburgh` は丘の上から見た日没直後のエディンバラ城と町の屋根、`venice` は大運河とサルーテ聖堂、`dubrovnik` は東の丘から見下ろした旧市街と港、`midnight-tokyo` は高層ビルの上階から見た真夜中の東京タワーと街、`mount-fuji` は新倉山浅間公園から見た春の富士山と桜と五重塔、`yozakura` は橋の上からお堀の先を見通した夜桜と、両岸の堤防に並ぶ祭りの屋台、遠くの東京タワー、`kiyomizu` は斜めから見たライトアップの夜の清水の本堂と舞台、その下の紅葉と遠くの街の灯りを背景に使う。Home の背景はテーマのファイルが最終色で描き、`theme::keep_painted` で記録したセルは色変換の対象から外す。Editor の淡い線画も最終色で描き、`theme::keep_painted_colors` で前景色だけを残すので、ページの地にはパレットが掛かる。最終的な Ratatui の描画バッファをテーマの色へ変換するため、色の切り替えで Markdown の組版や Graph の計算はやり直さない。`Ctrl+T` で順に切り替え、`--theme` で起動時だけ上書きできる。風景の時計は notrium を起動した時刻の 0 時からの秒数から始まり、`edinburgh` の時計塔はこれを時刻として読む。各テーマの描き方は、yozakura-gallery の [テーマの描き方](https://github.com/tunapeanuts/yozakura-gallery/blob/main/docs/techniques.ja.md) にある。

テーマを増やす場合は、yozakura-gallery の `themes/` にテーマファイルを加え、notrium の `build.rs` の `BUILT_IN` にその名前を加える。そのうえで `src/theme.rs` の `ThemeId` に値を加えて `ThemeId::ALL` に並べ、`theme/builtin.rs` でそのファイルから作った `Theme` を `ThemeId::theme` で返す。名前、ロゴ、配色、建築様式、背景はこのファイルから取るので、ほかの場所に分岐を足す必要はない。画面の配置は共通である。配置まで変わるテーマを作る際は、各所に分岐を増やすより画面描画器を分けるのがよい。現状は各描画器が石の色定数を使い、描画後に色を変換しているため、配色を完全に独立させるには描画器へ意味ごとの色を直接渡す設計に移す必要がある。yozakura-gallery 側の変更が notrium に届くのは、`Cargo.lock` が指す yozakura-gallery のコミットを `cargo update -p yozakura-gallery` で進めたときである。

利用者が自分のテーマを足す仕組みは `theme/plugin.rs` にある。起動時に設定フォルダの `themes/*.rs` を探し、ファイルごとに `~/.cache/notrium/themes/crates/<名前>` へ専用のクレート（cdylib）を書き出して、利用者の Cargo でビルドする。クレートの `src/lib.rs` は `theme/plugin/glue.rs`、`src/theme.rs` はテーマのファイルの後ろに `theme/plugin/tail.rs` を足したものである。`tail.rs` は既定値のモジュールを `*` で取り込むので、ファイルが宣言しなかった `MARK` などは既定値に、宣言したものはファイルの値に解決される。ビルドしたライブラリは、ABI の版数、glue、tail、マニフェスト、ファイルの中身から求めた FNV-1a のキーを名前に含めて `lib/` に置き、同じキーのライブラリがあればビルドせずに libloading で読み込む。ライブラリとのあいだは C の呼び出し規約で、数値、文字列、セル（文字と 0xRRGGBB の 2 色）だけをやり取りするので、notrium と異なるコンパイラや Ratatui でビルドされていても動く。ライブラリは描画中の panic を `catch_unwind` で受け止めてメッセージを返し、notrium はそのテーマに以後描かせず、実行ループがメッセージをステータス行に出す。読み込んだテーマは `Theme` に包んで `ThemeId::Plugin(n)` で指し、`ThemeId::every` が組み込みのテーマの後に並べる。Home の背景は `keep_painted` で最終色として扱い、Editor の線画は `keep_painted_colors` で前景色だけを最終色として残すので、ページの地にはパレットが掛かる。実際にビルドして読み込む確認は Cargo とネットワークが要るので、無視指定のテスト `builds_the_sample_theme` に置き、`cargo test builds_the_sample_theme -- --ignored` で走らせる。テーマを書く人向けの説明は `docs/themes.md` と `docs/themes.ja.md` にある。

ファイルを探し、クレートを書き出してビルドし、ライブラリを開くまでは、テーマと ui で共通なので `plugin.rs` にまとめ、何を作るか（名前、フォルダ、ABI、glue、tail、足りない項目の検査）を `Recipe` で渡す。利用者の ui は `graph_ui/plugin.rs` が扱い、クレートの `src/ui.rs` は ui のファイルの後ろに `graph_ui/plugin/tail.rs` を足したものである。ui のファイルは gallery と同じく項目をすべて書くので、tail は既定値を持たない。名前と町の通りの人や木は読み込むときに一度だけ受け取り、地図の小さな建物は初めて描くときに受け取って覚えておく。どちらも `#` と `.` の行で、決められた大きさに収まっていなければ使わない。近くから見た建物は、1 回の呼び出しでまとめて頼む。ライブラリは notrium と同じ大きさのキャンバスに、同じ位置のペンで ui の関数を notrium と同じ順に呼んで描き、セルごとの点字の点、その色、影の色を返す。notrium はそれを自分のキャンバスに点と影として重ねるので、地面の線のように notrium が先に描いたものとも、組み込みの ui で描いた場合と同じセルになる。panic したときや使えない小さな建物を返したときは、ステータス行に伝え、その部分をヨーロッパ風で描く。組み込みのヨーロッパ風の ui を利用者の ui としてビルドし、近くから見た建物を組み込みのものと点単位で比べる確認は、無視指定のテスト `builds_a_ui_of_ones_own` に置いた。

yozakura-gallery のテーマと ui を名前で取り込む `--add-theme` と `--add-ui` は `plugin/gallery.rs` にある。gallery を取ってくるのは Cargo に任せる。`~/.cache/notrium/gallery` に yozakura-gallery だけに依存するクレートを書き出し、`cargo update -p yozakura-gallery` で最新にしてから、`cargo metadata` が返す yozakura-gallery の `manifest_path` から、Cargo が手元に置いた gallery のフォルダを得る。gallery はテーマを `themes/`、ui を `ui/` に置いていて、設定フォルダの中のフォルダと名前が同じなので、`Recipe` のフォルダ名でそのまま引く。名前を指定されたら、そのファイルを設定フォルダに置き（中身の違う同じ名前のファイルは `NAME.rs.old` に移す）、起動時と同じ `build` でビルドする。ファイルごとのクレートの `Cargo.lock` は最初にビルドした時点の gallery を指したままになるので、`build` はビルドし直す前に `cargo update -p yozakura-gallery` を 1 回だけ試す（`CARGO_NET_RETRY=0`）。ネットワークがなければすぐに失敗し、手元の gallery のままビルドする。実際に gallery を取ってくる確認は、無視指定のテスト `fetches_the_gallery` に置いた。

## 現在の制約

- 初回起動ではリンクと検索フィルタを作るため、ファイルを一度読む。短いメモ 10,000 件の起動計測は初回計測より約 6 ms 増えた。
- 8 MiB を超える Vault で、検索語が多数の本文に含まれる場合は該当ファイルを読み直す。検索結果の正確さを保った上で、実際の Vault で遅さが出るなら検索索引を強化する。
- 色分けキャッシュは編集番号が変わると全行を破棄する。非常に長いメモを毎キー編集する用途では、行単位の変更検知を検討する。
