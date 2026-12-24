# 設計と性能の記録

## 現在の構成

notrium の中心には 2 つの型がある。`Vault` は Markdown ファイルの索引と小さな本文を保持し、`Editor` は編集中の行と Undo 履歴を持つ。`main.rs` が起動引数を処理して `App` を起動すると、`app/mod.rs` がこの 2 つに設定とバックアップを組み合わせる。

`App` の仕事は `app/` の中で分かれている。画面選択、操作位置、アニメーションなどのセッション状態は `app/state.rs` が持つ。`app/cache.rs` は Graph、プレビュー、本文、カレンダーなどの派生データを保持し、各データの更新番号や表示条件から再利用できるかを判定する。キー入力による遷移は `app/input.rs`、保存は `app/storage.rs`、端末イベントとタイマーは `app/runtime.rs` が扱う。このうち入力処理とタイマーは端末なしでテストできる。

画面は `ui` が描き、`graph` はメモ同士のリンクから建物の配置を作る。リンクは `vault::note_links` が `[[メモ]]` と、`.md` を指す Markdown リンク `[表示](メモ.md)` の両方から読む。Markdown リンクのパスはリンクを書いたメモのフォルダから解くが、ファイル名だけなら `[[メモ]]` と同じく名前で探す。コードの中のリンクは数えない。編集内容を保存すると通常の `.md` ファイルが更新され、Vault がリンクと更新時刻を反映する。

`App` は `ViewState` と `AppCaches` をそれぞれ一つのフィールドとして所有する。画面状態を更新するのは入力処理で、描画器はそれを読むだけである。キャッシュの内部も `app/cache.rs` に閉じているので、画面側は `App` の取得メソッドから結果を受け取る。入力、保存、キャッシュ更新の結合テストは `app/tests.rs` に置く。

Editor のキーは、名前の付いた動作（`line_start`、`save` など）への対応表として `keymap.rs` が持つ。表は `normal`、`visual`、`insert` と、どのモードでも効く Ctrl と Alt のキーの `global` の 4 つで、ビジュアルモードはノーマルモードの移動のキーも使う。`config.rs` は利用者の `~/.config/notrium/config.toml` を読んで標準の表に重ねる。`editor/input.rs` は表で引いた動作を実行するが、保存や画面の切り替えのようなアプリの動作は自分では行わず、`EditorAction` として `App` に返す。ヘルプと Editor 下部の案内も表からキーの表記を引くので、設定したとおりのキーが表示される。

Editor の周辺の機能は次のように分けた。`:table` は `editor/table.rs`、貼り付け（bracketed paste）は `editor/paste.rs`、エディタ横のメモのツリーは `app/files.rs` と `ui/files.rs` にある。数式は記号変換を `ui/math/symbols.rs`、二次元組版を `ui/math/block.rs` が受け持つ。

Mermaid の図は `ui/mermaid.rs` が種類を見分ける。フローチャートと状態遷移図は `ui/mermaid/flowchart.rs` が、クラス図と ER 図は `ui/mermaid/classes.rs` が箱と線に読み、`ui/mermaid/layered.rs` が Sugiyama の方法で並べる（層への順位付け、交差を減らす並べ替え、つながる先の中央への位置の均し、横へずれる線ごとのトラック）。シーケンス図は `ui/mermaid/sequence.rs` が描く。どれも描く先は `ui/mermaid/canvas.rs` の格子で、線が交わる所では罫線をつなぐ。図がプレビューの幅に収まらなければ、箱の中の語を狭く折り直し、横向きの図は縦向きに組み直す。それでも収まらない図はコードのまま表示し、見出しに必要な幅を出す。

大きなテスト群は各モジュールの `tests.rs` に置き、動作と画面描画を同じモジュールの公開範囲で検証する。

Graph は `graph.rs` に公開モデルと組み立て、`graph/links.rs` にリンク解決、`graph/topology.rs` に建物への分割、`graph/placement.rs` に街の配置を置く。街の画面は `ui/plan.rs` が描画をまとめ、`ui/plan/layout.rs` が表示領域への配置を持つ。描画用の配置と Vault の索引は別の責務として扱う。

建物の正面、単独のメモの柱、町の地図の点字図案、凡例に出す名前は ui ファイルが持つ。ui ファイルは yozakura-gallery の `ui/` にあり、ヨーロッパ風の `european.rs` と日本風の `japanese.rs` の 2 つを notrium に組み込んでいる。組み込むときは、yozakura-gallery のビルドスクリプトがそのフォルダの場所を伝え（`DEP_YOZAKURA_GALLERY_UI`）、notrium の `build.rs` が 2 つのファイルを `graph_ui.rs` のモジュールとして取り込む。利用者が設定フォルダの `ui/*.rs` に置いた ui もテーマと同じ仕組みでビルドして読み込み（後述）、`UiId::Plugin(n)` で指す。

どの ui で描くかは Vault の `.notrium/ui` に保存した選択（Graph の `u`、起動時だけなら `--ui`）で決まり、選んでいなければテーマの `ARCHITECTURE` に従う。ただし、建物の形とメモの置き場所はどの ui でも同じである。

描画器は画面状態を書き換えない。Editor の表示行数と幅、Graph の階数は描画器が戻り値で返し、実行ループが描画後に `App` へ反映する。

編集欄は長い行を欄の幅で折り返す。折る場所は単語の前や漢字の前後で、句読点で行を始めることはない。スクロール位置は折り返し後の行数で決め、カーソルの表示行が欄に収まるようにする。色分けして折り返した行は、メモ、編集番号、テーマ、行、幅をキーに最大 256 行分を再利用する。コードブロックの判定と語数も編集番号が変わるまで再利用し、既存の Graph とプレビューのキャッシュも継続して使う。

画面を描くたびに全ノートを走査したり並べ替えたりしないように、索引もキャッシュする。Home の更新順とフォルダ件数は `Vault` がキャッシュし、総語数は保存時に更新する。Calendar は選択フォルダと Vault の更新番号で日付索引を再利用する。Graph のリンクとバックリンクは同じ `LinkIndex` で一度に解決し、リンクが変わったときだけ再構築する。これらの索引の更新は `Vault` の作成、保存、削除の処理が担う。

Vault が保持する本文は最大 8 MiB である。収まらないメモについては、リンク、語数、冒頭の抜粋と検索候補を絞るフィルタだけを持ち、開くときにファイルから本文を読む。検索はフィルタで候補を絞った後に実際の本文で照合するため、結果は正確である。その代わり、共通語が多い検索ではディスクの読み込みが発生する。

## 計測

計測には、通常は無視される `perf_smoke_thousand_notes` テストを使う。このテストは一時的な Vault を作り、Ratatui の TestBackend で各画面を 100×30 セルで 10 フレームずつ描く。下表は release ビルドを `--no-motion` で動かしたこの環境での実測値で、短いメモ 10,000 件を 20 件ごとに循環する WikiLink でつないだ Vault を使った。検索は本文と題名を対象にしている。値は操作ごとの平均であり、性能を保証するものではない。

| 操作 | 初回計測 | 今回 |
| --- | ---: | ---: |
| 10,000 件の Vault を開く | 48.6 ms | 54.3 ms |
| 本文と題名を検索する | 1.00 ms | 0.97 ms |
| Home の 1 フレーム | 9.14 ms | 2.12 ms |
| 短いメモの Editor の 1 フレーム | 3.79 ms | 0.25 ms |
| Graph の 1 フレーム | 19.48 ms | 2.01 ms |

大きな Vault の測定では、1,000 件のメモそれぞれに約 64 KiB の本文を入れた。約 64 MiB の本文に対して Vault が保持した本文は 8.33 MiB で、計測時の常駐メモリは約 12.6 MiB だった。全メモに共通する語の本文検索には約 10.9 ms かかった。また、512 KiB の長い1行を含むメモでは、Editor の 1 フレームはプレビューなしで約 0.32 ms、プレビューありで約 4.94 ms だった。

```bash
NOTRIUM_BENCH_NOTES=10000 cargo test --release --offline perf_smoke_thousand_notes -- --ignored --nocapture
NOTRIUM_BENCH_NOTES=1000 NOTRIUM_BENCH_EACH_KB=64 cargo test --release --offline perf_smoke_thousand_notes -- --ignored --nocapture
NOTRIUM_BENCH_LONG_LINE_KB=512 NOTRIUM_BENCH_PREVIEW=0 cargo test --release --offline perf_smoke_thousand_notes -- --ignored --nocapture
```

Graph の計測では `NOTRIUM_BENCH_LINKS=cycle|none|chain|hub` でリンクの形を変えられる。出力ではリンク索引と街の構築時間を分け、各画面の時間も初回描画とその後9フレームの平均に分けて表示する。例えば、孤立ノートが多い Vault の負荷は次のように見る。

```bash
NOTRIUM_BENCH_NOTES=10000 NOTRIUM_BENCH_LINKS=none cargo test --release --offline perf_smoke_thousand_notes -- --ignored --nocapture
```

配置処理の変更では、候補の建物と空き区画の集合を使い回し、孤立ノートの配置では候補が必要数に満たない領域を先に数だけで判定するようにした。変更の前後を同じマシンで各1回測ったところ、1万件の街の構築は `cycle` で約39 msから約26 ms、`none` で約108 msから約45 msになった。街を開いた後の1フレームはどちらも約1 ms未満で、Graph の静止画18枚は変更前とセル単位で一致した。ただし、これらは TestBackend での参考値であり、実端末の描画時間や実 Vault のノート分布は含まない。

その後に索引キャッシュを追加すると、同じ10,000件の `cycle` Vault で Home の継続フレームが約1.45 msから約1.08 ms、Graph の建物詳細の継続フレームが約0.56 msから約0.11 msになった。いずれも 100×30 セルでの単発測定である。初回フレームは索引の構築を含むため、継続フレームとは分けて見る。

このテストが測るのは描画と検索で、端末への転送と実際のキー入力の遅延は含まない。Linux では `/proc/self/status` の常駐メモリ量も表示するが、これは Vault を読み込んだ直後のプロセス全体の値である。したがって、実際に使う Vault でも確認が必要である。

## テーマの追加

テーマは `App` が選び、Vault 内の `.notrium/theme` に保存する。`Ctrl+T` で順に切り替え、`--theme` で起動時だけ上書きできる。テーマごとの名前、ヘッダーのロゴ、配色、Graph を描く ui の名前、Home の背景、Editor の線画はテーマのファイルから取り、`theme::Theme` にまとめる。

notrium に入っている 8 つのテーマは yozakura-gallery の `themes/` にあるテーマファイルである。yozakura-gallery のビルドスクリプトが `links` のメタデータでそのフォルダの場所を伝え（`DEP_YOZAKURA_GALLERY_THEMES`）、notrium の `build.rs` がそこから 8 つのファイルを `theme/builtin.rs` のモジュールとして取り込む。それぞれの背景は次のとおりで、日本の 4 つは Graph を日本風の ui で描く。

- `mont-saint-michel`：モン・サン＝ミシェルの海辺
- `edinburgh`：丘の上から見た日没直後のエディンバラ城と町の屋根
- `venice`：大運河とサルーテ聖堂
- `dubrovnik`：東の丘から見下ろした旧市街と港
- `midnight-tokyo`（日本）：高層ビルの上階から見た真夜中の東京タワーと街
- `mount-fuji`（日本）：新倉山浅間公園から見た春の富士山と桜と五重塔
- `yozakura`（日本）：橋の上からお堀の先を見通した夜桜と、両岸の堤防に並ぶ祭りの屋台、遠くの東京タワー
- `kiyomizu`（日本）：斜めから見たライトアップの夜の清水の本堂と舞台、その下の紅葉と遠くの街の灯り

テーマの色は、最終的な Ratatui の描画バッファを変換して付ける。そのため、色を切り替えても Markdown の組版や Graph の計算はやり直さない。ただし、Home の背景はテーマのファイルが最終色で描くので、`theme::keep_painted` で記録したセルを変換の対象から外す。Editor の淡い線画も最終色で描くが、こちらは `theme::keep_painted_colors` で前景色だけを残すので、ページの地にはパレットが掛かる。

風景の時計は notrium を起動した時刻の 0 時からの秒数から始まり、`edinburgh` の時計塔はこれを時刻として読む。各テーマの描き方は yozakura-gallery の [テーマの描き方](https://github.com/tunapeanuts/yozakura-gallery/blob/main/docs/techniques.ja.md) にある。

組み込みのテーマを増やすときは、まず yozakura-gallery の `themes/` にテーマファイルを加え、notrium の `build.rs` の `BUILT_IN` にその名前を加える。次に `src/theme.rs` の `ThemeId` に値を加えて `ThemeId::ALL` に並べ、`theme/builtin.rs` でそのファイルから作った `Theme` を `ThemeId::theme` で返す。名前、ロゴ、配色、建築様式、背景はこのファイルから取るので、ほかの場所に分岐を足す必要はない。なお、yozakura-gallery 側の変更が notrium に届くのは、`Cargo.lock` が指す yozakura-gallery のコミットを `cargo update -p yozakura-gallery` で進めたときである。

画面の配置はすべてのテーマで共通である。配置まで変わるテーマを作るなら、各所に分岐を増やすより画面描画器を分けるのがよい。また、現状は各描画器が石の色定数を使い、描画後に色を変換している。配色を完全に独立させるには、描画器へ意味ごとの色を直接渡す設計に移す必要がある。

利用者が自分のテーマを足す仕組みは `theme/plugin.rs` にある。起動時に設定フォルダの `themes/*.rs` を探し、ファイルごとに `~/.cache/notrium/themes/crates/<名前>` へ専用のクレート（cdylib）を書き出して、利用者の Cargo でビルドする。クレートの `src/lib.rs` は `theme/plugin/glue.rs` で、`src/theme.rs` はテーマのファイルの後ろに `theme/plugin/tail.rs` を足したものである。`tail.rs` は既定値のモジュールを `*` で取り込むので、`MARK` などの項目はファイルが宣言していればその値に、宣言していなければ既定値に解決される。

ビルドしたライブラリは `lib/` に置く。その名前には ABI の版数、glue、tail、マニフェスト、ファイルの中身から求めた FNV-1a のキーを含め、同じキーのライブラリがあればビルドせずに libloading で読み込む。ライブラリとのあいだは C の呼び出し規約で、数値、文字列、セル（文字と 0xRRGGBB の 2 色）だけをやり取りする。このため、notrium と異なるコンパイラや Ratatui でビルドされていても動く。描画中の panic はライブラリが `catch_unwind` で受け止めてメッセージを返す。すると notrium はそのテーマに以後描かせず、実行ループがメッセージをステータス行に出す。

読み込んだテーマは `Theme` に包んで `ThemeId::Plugin(n)` で指し、`ThemeId::every` が組み込みのテーマの後に並べる。Home の背景と Editor の線画の色の扱いは組み込みのテーマと同じである。

実際にビルドして読み込む確認には Cargo とネットワークが要るので、無視指定のテスト `builds_the_sample_theme` に置き、`cargo test builds_the_sample_theme -- --ignored` で走らせる。テーマを書く人向けの説明は `docs/themes.md` と `docs/themes.ja.md` にある。

ファイルを探し、クレートを書き出してビルドし、ライブラリを開くまではテーマと ui で共通なので `plugin.rs` にまとめた。何を作るか（名前、フォルダ、ABI、glue、tail、足りない項目の検査）は `Recipe` で渡す。

利用者の ui は `graph_ui/plugin.rs` が扱い、クレートの `src/ui.rs` は ui のファイルの後ろに `graph_ui/plugin/tail.rs` を足したものである。テーマと違って ui のファイルは gallery と同じく項目をすべて書くので、tail は既定値を持たない。名前と町の通りの人や木は読み込むときに一度だけ受け取り、地図の小さな建物は初めて描くときに受け取って覚えておく。通りの人や木と小さな建物は `#` と `.` の行で表され、決められた大きさに収まっていなければ使わない。

近くから見た建物は 1 回の呼び出しでまとめて頼む。ライブラリは notrium と同じ大きさのキャンバスに、同じ位置のペンで ui の関数を notrium と同じ順に呼んで描き、セルごとの点字の点、その色、影の色を返す。notrium はそれを自分のキャンバスに点と影として重ねる。そのため、地面の線のように notrium が先に描いたものと重なっても、組み込みの ui で描いた場合と同じセルになる。ui が panic したときや使えない小さな建物を返したときは、ステータス行に伝えたうえでその部分をヨーロッパ風で描く。

この仕組みの確認は無視指定のテスト `builds_a_ui_of_ones_own` に置いた。組み込みのヨーロッパ風の ui を利用者の ui としてビルドし、近くから見た建物を組み込みのものと点単位で比べる。

yozakura-gallery のテーマと ui を名前で取り込む `--add-theme` と `--add-ui` は `plugin/gallery.rs` にある。gallery を取ってくるのは Cargo に任せる。まず `~/.cache/notrium/gallery` に yozakura-gallery だけに依存するクレートを書き出し、`cargo update -p yozakura-gallery` で最新にする。次に `cargo metadata` が返す yozakura-gallery の `manifest_path` から、Cargo が手元に置いた gallery のフォルダを得る。gallery はテーマを `themes/`、ui を `ui/` に置いていて、設定フォルダの中のフォルダと名前が同じなので、`Recipe` のフォルダ名でそのまま引ける。

名前を指定されたら、そのファイルを設定フォルダに置き（中身の違う同じ名前のファイルは `NAME.rs.old` に移す）、起動時と同じ `build` でビルドする。ただし、ファイルごとのクレートの `Cargo.lock` は最初にビルドした時点の gallery を指したままになる。そこで `build` は、ビルドし直す前に `cargo update -p yozakura-gallery` を 1 回だけ試す（`CARGO_NET_RETRY=0`）。ネットワークがなければこれはすぐに失敗し、手元の gallery のままビルドする。実際に gallery を取ってくる確認は無視指定のテスト `fetches_the_gallery` に置いた。

## 現在の制約

- 初回起動ではリンクと検索フィルタを作るためにファイルを一度読む。このため、短いメモ 10,000 件の起動計測は初回計測より約 6 ms 増えた。
- 8 MiB を超える Vault では、検索語が多数の本文に含まれる場合に該当ファイルを読み直す。実際の Vault で遅さが出るなら、検索結果の正確さを保ったまま検索索引を強化する。
- 色分けキャッシュは編集番号が変わると全行を破棄する。非常に長いメモを毎キー編集する用途では、行単位の変更検知を検討する。
