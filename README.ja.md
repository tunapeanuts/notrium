# notrium

ターミナルで動く、ローカルの Markdown エディタです。
画面は古いヨーロッパの建築のように描かれます。

[![Release](https://img.shields.io/github/v/release/tunapeanuts/notrium)](https://github.com/tunapeanuts/notrium/releases/latest)
[![CI](https://github.com/tunapeanuts/notrium/actions/workflows/ci.yml/badge.svg)](https://github.com/tunapeanuts/notrium/actions/workflows/ci.yml)
[![License: MIT OR Apache-2.0](https://img.shields.io/badge/license-MIT%20OR%20Apache--2.0-blue)](#ライセンス)
[![Rust 1.88+](https://img.shields.io/badge/rust-1.88%2B-orange)](https://www.rust-lang.org)

[English](README.md)

![ベネチアのテーマの Home 画面。フォルダとメモの一覧の奥に大運河が見える](docs/images/home-venice.png)

notrium は、メモを選んだフォルダの中に普通の Markdown ファイルとして保存します。
ほかのエディタでもそのまま読めて、Obsidian の Vault もそのまま開けます。
そのフォルダを、書くことに集中できる場所として表示します。
Vim 風のエディタとプレビューを並べ、リンクでつながったメモを小さな町の建物として描き、ページの奥には手描きの風景を置きます。
Rust と [Ratatui](https://ratatui.rs) で書かれています。

## 機能

- **普通のファイル**：メモは入れ子のフォルダに置いた `.md` ファイルです。
  notrium はフォルダを再帰的に読み、編集した内容を同じファイルに書き戻します。
  入力が止まってから約 0.65 秒で自動保存します。
- **Vim 風の編集**：ノーマル、インサート、ビジュアルの各モードで、主な移動と編集の操作、`:` コマンド、Undo が使えます。
  リスト、番号付きリスト、タスク、引用は、VS Code と同じように `Enter` で次の行に続き、`Tab` で項目を一段下げられます。
  ノーマルモードで `Tab` を押すと、Vault のフォルダとメモがページの左にツリーで出ます。
  `:table 3x4` で、3 列 4 行の空の表を挿入できます。
- **GitHub と同じ組み方のプレビュー**：見出し、リスト、タスク、表、注意書き（`> [!NOTE]` など）、ワンキーでコピーできるコードブロック、端末の文字で組んだ TeX の数式（文字は数学用の斜体）、罫線で描いた Mermaid の図（フローチャート、シーケンス図、状態遷移図、クラス図、ER 図、円グラフ）を表示します。
- **リンクと町の形をした Graph**：`[[メモ名]]` のリンクや、`[表示名](メモ名.md)` のような普通の Markdown のリンクで、メモをつなぎます。
  Graph では、リンクでつながったメモのまとまりが 1 つの建物になり、リンクの形に応じてバロック、ゴシック、ロマネスクのいずれかの様式で建ちます（日本のテーマでは日本風の建築になります）。
  リンクのないメモは、通りに立つ人や物になります。
  建物に入ると、メモが扉口や窓、彫像、柱として並び、選んだメモのリンクとバックリンクが横に出ます。
- **検索**：題名のあいまい検索と、全メモの本文の部分一致検索ができます。
  本文で見つかったメモを開くと、その語が最初に出てくる箇所にカーソルが移り、`n` で次の箇所へ進めます。
- **日付のカレンダー**：どのフォルダでも月のカレンダーとして表示できます。
  日付名のメモ（`2026-06-15.md`）に印が付き、メモのない日を選ぶとその日のメモを作ります。
- **ローカルの Git バックアップ**：書き終えて少し経つと、Vault の Markdown を Git にコミットできます。
  push はしません。
- **Obsidian からの取り込み**：Vault を、添付ファイルと `.obsidian` の設定ごと、内容を変えずに新しいフォルダへコピーします。
- **テーマ**：メインのテーマは古いヨーロッパの 4 つの場所で、夕暮れのモン・サン＝ミシェル、日没直後のエディンバラ、薄雲のかかったベネチア、夏の午後のドゥブロヴニクを描いています。
  テーマごとに配色、上部のロゴ、背景の風景が変わります。
  ヨーロッパのほかに、日本の名所として、真夜中の東京、春の富士山、東京の夜桜、紅葉の京都の清水の舞台のテーマもあります。
  設定ファイルの隣に Rust のファイルを 1 つ置けば、自分のテーマも足せます。
  動きはゆっくりで、`--no-motion` で止められます。

## エディタ

![Editor。左に Vault のフォルダとメモのツリー、中央に Markdown の原文、右にそのプレビューが並ぶ](docs/images/editor.png)

## テーマ

テーマは、それぞれある場所のある時刻を描いています。
配色、上部のロゴ、Home の背景の風景、ページの奥の淡い線画がテーマごとに変わります。
メインのテーマは、古いヨーロッパの 4 つの場所です。

<table>
  <tr>
    <td width="50%" align="center"><img src="docs/images/home-mont-saint-michel.png" alt="湾の向こうに見える夕暮れのモン・サン＝ミシェル"><br><code>mont-saint-michel</code>：夕暮れの湾に浮かぶモン・サン＝ミシェル</td>
    <td width="50%" align="center"><img src="docs/images/home-edinburgh.png" alt="日没直後、町の屋根の向こうの岩山でライトアップされたエディンバラ城"><br><code>edinburgh</code>：日没直後、町の屋根の向こうの岩山に建つ城</td>
  </tr>
  <tr>
    <td width="50%" align="center"><img src="docs/images/home-venice.png" alt="サルーテ聖堂の円屋根が見えるベネチアの大運河"><br><code>venice</code>：薄雲のかかった空の下の大運河</td>
    <td width="50%" align="center"><img src="docs/images/home-dubrovnik.png" alt="丘の上から見下ろしたドゥブロヴニクの旧市街と港"><br><code>dubrovnik</code>：夏の午後、丘から見下ろした旧市街と港</td>
  </tr>
</table>

ヨーロッパのほかに、日本の名所のテーマもあります。

<details>
<summary><b>日本</b>：真夜中の東京、春の富士山、夜桜、紅葉の清水</summary>
<br>
<table>
  <tr>
    <td width="50%" align="center"><img src="docs/images/home-midnight-tokyo.png" alt="高いところから見た、オレンジに灯る東京タワーと真夜中の街の明かり"><br><code>midnight-tokyo</code>：高層ビルの上から見た、真夜中の東京タワーと街</td>
    <td width="50%" align="center"><img src="docs/images/home-mount-fuji.png" alt="満開の桜の向こうに雪をかぶった富士山、右に五重塔"><br><code>mount-fuji</code>：春の朝、満開の桜と五重塔の向こうに見える富士山</td>
  </tr>
  <tr>
    <td width="50%" align="center"><img src="docs/images/home-yozakura.png" alt="夜のお堀に咲く満開の桜、両岸に並ぶ祭りの屋台と提灯、遠くにオレンジに灯る東京タワー"><br><code>yozakura</code>：お堀の夜桜。両岸の堤防に祭りの屋台と提灯が並び、遠くに東京タワーが見える</td>
    <td width="50%" align="center"><img src="docs/images/home-kiyomizu.png" alt="ライトアップされた夜の清水の本堂と舞台。下に赤と橙の紅葉、左に金色のもみじ、遠くに街の灯り"><br><code>kiyomizu</code>：ライトアップされた紅葉の夜の清水の舞台。遠くに京都の街の灯りが見える</td>
  </tr>
</table>
</details>

Home と Graph では `t`、どの画面でも `Ctrl+T` を押すと、次のテーマに切り替わります。
選んだテーマは Vault に保存されます。
`--theme` を付けると、その起動のあいだだけテーマを指定できます。
自分のテーマを足すこともできます（[自分のテーマを足す](#自分のテーマを足す)）。

## メモで町をつくる

Graph は Vault を城壁に囲まれた町として描きます。
リンクを書くほど町は育ち、小さな家がやがて大聖堂になります。

![町の地図として描いた Graph。リンクでつながったメモのまとまりが大小さまざまな建物になり、リンクでつながる建物のあいだには小道が通り、リンクのないメモは通りの人や木になる](docs/images/graph-town.png)

リンクのないメモは、通りに立つ人や木、街灯、屋台になります。
2 つのメモをリンクでつなぐと、小さな家が建ちます。
リンクでつながったメモが増えるほど建物は大きくなり、2 件、3〜7 件、8〜16 件、17〜30 件の 4 段階で姿が変わります。
4 件以上になると、リンクの形で建物の様式が決まります。

- **ゴシック**：リンクが鎖のように続くと、尖塔を戴いた背の高い建物になります。
- **バロック**：リンクが 1 つのメモに集まると、円屋根を載せた左右対称の広い建物になります。
- **ロマネスク**：そのどちらでもないと、切妻屋根の低く簡素な建物になります。

30 件を超えるまとまりは、リンクのいちばん少ないところで分かれ、小道でつながった建物の一角になります。

![メモのまとまりが建てられる建物の一覧。リンクのないメモは通りの人や木、2 件なら小さな家になり、そこからロマネスク、ゴシック、バロックの建物がそれぞれ 3 段階に大きくなる](docs/images/graph-grades.png)

建物の上で `Enter` を押すと、中に入れます。
メモは建物の正面の一部になります。
いちばんリンクの多いメモが扉口に、リンクが 2 つ以上のメモが窓に、道の行き止まりにあるメモが壁龕の彫像になります。
選んだメモのリンクとバックリンクは横に表示されます。

| 章を鎖のようにつないだゴシック | 1 つのメモにレシピを集めたバロック |
| --- | --- |
| ![小説の章が窓になった背の高いゴシックの建物。真ん中の章が扉口になる](docs/images/graph-gothic.png) | ![円屋根を載せた広いバロックの建物。レシピは壁龕の彫像に、レシピをまとめたメモは扉口になる](docs/images/graph-baroque.png) |

日本のテーマ（`midnight-tokyo`、`mount-fuji`、`yozakura`、`kiyomizu`）では、町は日本風の建築で建ちます。
リンクの形と建物の形の対応は変わりません。

- **城（Castle）**：リンクが鎖のように続くと、石垣の上に、端の反った軒を何層も重ねた城になります。
- **広間（Hall）**：リンクが 1 つのメモに集まると、中央に反りのある破風を付けた大屋根の広い建物になります。
- **家（House）**：そのどちらでもないと、低く長い屋根の家になります。

建物の中では、いちばんリンクの多いメモが門に、リンクが 2 つ以上のメモが格子窓や窓に、道の行き止まりにあるメモが提灯になります。
リンクのないメモは、礎石の上に立つ柱になります。

Graph で `u` を押すと、どのテーマでも町の建て方を切り替えられます。
テーマに合わせた建て方から、ヨーロッパ風、日本風、自分の ui の順に切り替わり、またテーマに合わせた建て方に戻ります。
選んだ建て方は Vault に保存されます。
`--ui european`、`--ui japanese`、`--ui theme` か、自分の ui の名前を付けると、その起動のあいだだけ指定できます。
建て方はそれぞれ 1 つの ui で、テーマが [yozakura-gallery](https://github.com/tunapeanuts/yozakura-gallery) の `themes/` にある Rust ファイルであるのと同じく、[`ui/`](https://github.com/tunapeanuts/yozakura-gallery/tree/main/ui) にある Rust ファイルです。
自分の ui を足すこともできます（[自分の ui を足す](#自分の-ui-を足す)）。

## インストール

Rust 1.88 以降と、24 ビットカラーに対応したターミナルが必要です。
風景の一部は点字の点で描くので、ターミナルのフォントに点字の文字が含まれている必要があります（多くの等幅フォントに含まれています）。
ターミナルの大きさは 43 × 14 文字以上で動き、60 × 20 文字以上で風景が全体に描かれます。

```bash
cargo install --locked --git https://github.com/tunapeanuts/notrium
```

手元でビルドする場合は次のとおりです。

```bash
git clone https://github.com/tunapeanuts/notrium
cd notrium
cargo install --locked --path .
```

どちらの方法でも、最適化した実行ファイルが `~/.cargo/bin` に入ります。
このフォルダを `PATH` に含めておいてください。

## 使い方

```bash
notrium ~/notes                   # メモのフォルダを開く。なければ作る
notrium ~/notes --theme venice    # 上のテーマのどれかで起動する
notrium ~/notes --ui japanese     # Graph の町を日本風の建築で建てる
notrium ~/notes --no-motion       # 動きを止める
```

画面は Home、Editor、Graph の 3 つで、上部のタブで切り替わります。
どの画面でも `?` を押すと、その画面の操作が表示されます。
Home で `f` を押すと、景色とアニメーションを全画面で鑑賞できます。`f` または `Esc` で Home に戻り、`t` で鑑賞中にテーマを切り替えられます。

| 場所 | 操作 |
| --- | --- |
| Home | `j` `k` 選ぶ、`h` `l` か `Tab` でフォルダとメモの一覧を行き来する、`Enter` 開く、`n` 新しいメモ、`d` メモを削除（先に確認する）、`/` 検索、`r` 最後に編集したメモ、`c` フォルダをカレンダーで表示、`g` Graph、`t` テーマ、`q` 終了 |
| Editor のノーマルモード | `i` `a` `I` `A` `o` `O` 入力を始める、`h` `j` `k` `l` `w` `b` `e` `0` `^` `$` `gg` `G` 移動、`x` `dd` `D` `C` `J` 編集、`v` 選択、`u` Undo、`yy` 行をコピー、`yc` コードブロックをコピー、`Tab` フォルダとメモのツリー |
| Editor のどのモードでも | `Esc` ノーマルモード、`Ctrl+A` `Ctrl+E` 行頭と行末、`Ctrl+S` 保存、`Ctrl+P` プレビュー、`Ctrl+O` Home、`Ctrl+G` Graph、`Ctrl+B` このメモの建物に戻る、`Ctrl+N` 新しいメモ |
| Editor のコマンド | `:w` 保存、`:q` Home、`:wq` 保存して終了、`:delete` メモを削除、`:graph` Graph、`:b` このメモの建物、`:table 3x4` 空の表、`:backup` Git バックアップ |
| Graph | `h` `j` `k` `l` か矢印キーで選ぶ、`H` `J` `K` `L` 建物だけを選ぶ、`Tab` 次の建物、`Enter` 建物に入る、またはメモを開く、`Esc` 外に出る、`u` 町の ui |
| メモのツリー | `j` `k` 選ぶ、`Enter` メモを開く、またはフォルダを開閉する、`h` `l` フォルダを閉じる、開く（`h` は親フォルダへも戻る）、`Tab` か `Esc` で閉じる |
| カレンダー | `h` `l` 前日と翌日、`j` `k` 前週と翌週、`[` `]` 前月と翌月、`T` 今日、`Enter` その日のメモを開く（なければ作る）、`c` メモの一覧に戻す |

Home と Graph では `1`、`2`、`3` でタブを切り替えられます。
`2` を押すと、書いていたメモにカーソルの位置もそのままで戻ります。
コピーには、WSL では `clip.exe`、macOS では `pbcopy`、Linux では `wl-copy`、`xclip`、`xsel` のいずれかを使い、あわせて端末にも OSC 52 で送ります。

### デフォルトの Vault

初回起動時に `~/.config/notrium/config.toml` がなければ作成されます。
環境変数 `XDG_CONFIG_HOME` があれば `$XDG_CONFIG_HOME/notrium/config.toml` を、Windows では `%APPDATA%\notrium\config.toml` を使います。
`notrium` だけで Vault を開くには、ファイルの先頭（キー設定の表より前）に `default_vault` を設定します。

```toml
default_vault = "~/notes"
```

絶対パスと `~/` から始まるパスを指定できます。相対パスは `config.toml` が置かれているディレクトリを基準に解決されます。
起動時に Vault のパスを引数で指定すると、その起動では引数が優先されます。

### キーを変える

Editor のキーも同じ設定ファイルで変えられます。このファイルは、どの Vault を開いても共通です。
表ごとにキーと動作を対応させて書きます。
書かなかったキーは、標準の動作のままです。

```toml
default_vault = "~/defalt_vault_path"   # デフォルトで開くディレクトリ

[keys.insert]            # 入力中
"C-a" = "first_nonblank"
"C-f" = "move_right"

[keys.normal]
"H" = "first_nonblank"
"L" = "line_end"
"g e" = "last_line"      # 続けて押すキーは、空白で区切る
"x" = "none"             # 標準のキーを外す

[keys.global]            # どのモードでも効く Ctrl と Alt のキー
"C-w" = "save"
```

キーは `a`、`A`、`$`、`C-a`（Ctrl）、`A-x`（Alt）、`S-Tab`（Shift）、`Esc`、`Enter`、`Tab`、`Space`、`Backspace`、`Delete`、`Left`、`Right`、`Up`、`Down`、`Home`、`End`、`PageUp`、`PageDown`、`F1` から `F12` のように書きます。
`[keys.visual]` にはビジュアルモードのキーを書きます。
ビジュアルモードでは、ノーマルモードの移動のキーもそのまま使えます。
入力モードのキーは 1 つずつしか書けないので、`j k` のような 2 つのキーで入力モードを抜ける設定はできません。
Home、Graph、メモのツリーのキーは変えられません。
ファイルに使えない書き方があると、起動したときに下のステータス行にその内容が出て、そのキーは元のまま残ります。
`?` で開くヘルプには、設定したとおりのキーが表示されます。

| 場所 | 動作 |
| --- | --- |
| どのモードでも | `move_left` `move_right` `move_up` `move_down` `line_start` `first_nonblank` `line_end` `word_forward` `word_backward` `word_end` `first_line` `last_line` `search_next` `search_previous` `normal_mode`、および `save` `home` `graph` `building` `toggle_preview` `new_note` `delete_note` `files` `help` `search` |
| ノーマルモード | `insert` `append` `append_line_end` `insert_line_start` `open_below` `open_above` `delete_char` `delete_line` `delete_to_line_end` `change_to_line_end` `join_lines` `undo` `copy_line` `copy_code_block` `command_line` `find` `visual` |
| ビジュアルモード | `delete_selection` `copy_selection` `visual` |
| 入力モード | `backspace` `delete_char` `newline` `break_line` `indent` `outdent` |

`search` は、`/` と同じく全部のメモの検索を開きます。
`find` には標準のキーがありません。
Vim の `/` と同じように、語を入力するとこのメモの中でその語へカーソルが移り（検索と同じく大文字と小文字は区別しません）、`n` と `N` で次の箇所へ進み、その語を含むメモの一覧も開きます。

### 自分のテーマを足す

自分のテーマは 1 つの Rust のファイルで、`config.toml` と同じフォルダの `themes` フォルダ（`~/.config/notrium/themes/`）に置きます。
notrium は起動するときに、そこにあるファイルを手元の Rust でビルドして読み込みます。
読み込んだテーマには、`t` や `Ctrl+T` で上のテーマの後に切り替わります。
最初のビルドには 1 分ほどかかることがあり、Ratatui と yozakura-gallery を取得するためにネットワークが必要です。
2 回目からは、ファイルが変わったときだけビルドし直します。
ビルドし直すときは、ネットワークにつながっていれば yozakura-gallery を最新にしてからビルドします。
ファイル名から `.rs` を除いたものがテーマの名前で、`--theme` にもこの名前を渡せます。
ビルドできなかったファイルがあると、ステータス行にその旨と、コンパイラのエラーを書いたログの場所が出ます。

[yozakura-gallery](https://github.com/tunapeanuts/yozakura-gallery) のテーマも同じ形のファイルで、名前を指定して取り込めます。

```bash
notrium --add-theme              # gallery のテーマを一覧する
notrium --add-theme moonlit-bay  # moonlit-bay を themes フォルダに置いてビルドする
```

同じテーマをもう一度取り込むと、gallery の最新版になります。
同じ名前の別のファイルがあった場合は、`NAME.rs.old` として残します。
テーマを探して眺めるアプリも yozakura-gallery にあります。

テーマを書くときは、[docs/themes/moonlit-bay.rs](docs/themes/moonlit-bay.rs) を元にできます。
テーマのファイルに書けるものは [docs/themes.ja.md](docs/themes.ja.md) にまとめてあります。
テーマはプログラムで、Vim のプラグインと同じく notrium と同じ権限で動くので、信頼できるものだけを入れてください。

### 自分の ui を足す

自分の ui（Graph の町の見た目）は 1 つの Rust のファイルで、`config.toml` と同じフォルダの `ui` フォルダ（`~/.config/notrium/ui/`）に置きます。
notrium は、自分のテーマと同じようにこれをビルドして読み込みます。
Graph で `u` を押すと、ヨーロッパ風と日本風の後にこの ui に切り替わります。
ファイル名から `.rs` を除いたものが ui の名前で、`--ui` にもこの名前を渡せます。
テーマの `ARCHITECTURE` でも、この名前を指定できます。
ビルドできなかったファイルがあると、ステータス行にその旨と、コンパイラのエラーを書いたログの場所が出ます。
描いている途中で ui が panic すると、ステータス行にその場所が出て、町はヨーロッパ風で描かれます。
`notrium --add-ui` で yozakura-gallery の ui を一覧でき、`notrium --add-ui NAME` で取り込めます（テーマの `--add-theme` と同じです）。

ui を書くときは、yozakura-gallery の [`european.rs`](https://github.com/tunapeanuts/yozakura-gallery/blob/main/ui/european.rs) か [`japanese.rs`](https://github.com/tunapeanuts/yozakura-gallery/blob/main/ui/japanese.rs) を元にできます。
ui のファイルに書くものは、yozakura-gallery の [ui の作り方](https://github.com/tunapeanuts/yozakura-gallery/blob/main/docs/making-ui.ja.md) にまとめてあります。
ui もプログラムなので、信頼できるものだけを入れてください。

### Obsidian の Vault

Obsidian の Vault は、そのフォルダを指定すれば直接開けます。
その場合、notrium は Vault 内の Markdown ファイルをそのまま編集します。
元の Vault を残したまま試すときは、まだ存在しないフォルダへ取り込みます。

```bash
notrium --import "$HOME/Documents/Obsidian Vault" "$HOME/notes"
notrium "$HOME/notes"
```

取り込みでは、Markdown、添付ファイル、`.obsidian` の設定を内容を変えずにコピーし、コピーしたメモを読み込めることを確かめます。
元のフォルダにシンボリックリンクや特殊なファイルがあると、取り込みを中止します。
notrium 自体は `.obsidian` の設定を使わず、添付ファイルも表示しません。
Markdown の中のリンクや埋め込みの書き方は、書かれたまま残します。

### Git バックアップ

Editor のノーマルモードで `:backup on` を実行すると、Vault の Git バックアップが始まります。
Vault がすでに Git リポジトリなら、その履歴を引き継ぎます。
そうでなければ、Vault のフォルダを起点にリポジトリを作り、最初のスナップショットをコミットします。
リポジトリは Vault のフォルダから始まる必要があるので、別のリポジトリの中にある Vault ではバックアップを使えません。
その後は、書き終えてから 2 分後と終了時に、保存した Markdown をコミットします。
コミットするのは notrium が保存したメモだけで、ほかにステージしてある変更には触れず、push もしません。

| コマンド | 内容 |
| --- | --- |
| `:backup on`、`:backup off` | バックアップを始める、止める |
| `:backup now` | すぐにコミットする |
| `:backup status` | バックアップの状態を表示する |
| `:backup interval 5m` | 待ち時間を 5 分にする。`s`（秒）、`m`（分）、`h`（時間）で、10 秒から 24 時間まで指定できる |

### notrium が Vault に書き込むもの

notrium は、メモのほかに Vault の中に `.notrium/` フォルダを作ります。
ここには、テーマ、選んだ Graph の ui、カレンダーで表示するフォルダ、バックアップの設定、まだコミットしていない保存の記録が入ります。
このフォルダを消すと、設定は初期状態に戻ります。

## 制約

- notrium を開いているあいだにほかのプログラムが変更したファイルは、読み込み直しません。
- Vim の操作は主なものだけで、Vim と完全には同じではありません。
- 画像は表示しません。
- 数式は端末の文字で組むので、複雑な式は簡略な形になります。
- 𝑥 や ℝ のような数式の文字は、その文字を持つフォントが必要です。たいていの端末は代わりのフォントで表示します。
- Mermaid の図のうち、ガントチャートやマインドマップなどの種類はコードのまま表示します。サブグラフは中の箱だけを描き、囲む枠は描きません。

## 開発に参加する

プルリクエストの前に実行する確認は [CONTRIBUTING.md](CONTRIBUTING.md) にあります。
コードの構成と性能の記録は [設計と性能の記録](docs/architecture.md) にまとめています。

## ライセンス

[Apache License, Version 2.0](LICENSE-APACHE) と [MIT license](LICENSE-MIT) のどちらかを選んで利用できます。

明示的に別の意思表示をしない限り、このプロジェクトに含めることを意図して提出された貢献（Apache-2.0 ライセンスの定義による）は、追加の条件なしに上記の二重ライセンスで提供されるものとします。
