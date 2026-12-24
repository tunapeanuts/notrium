# notrium

古いヨーロッパの建築のような画面でメモを書ける、ターミナルの Markdown エディタです。

[![Release](https://img.shields.io/github/v/release/tunapeanuts/notrium)](https://github.com/tunapeanuts/notrium/releases/latest)
[![CI](https://github.com/tunapeanuts/notrium/actions/workflows/ci.yml/badge.svg)](https://github.com/tunapeanuts/notrium/actions/workflows/ci.yml)
[![License: MIT OR Apache-2.0](https://img.shields.io/badge/license-MIT%20OR%20Apache--2.0-blue)](#ライセンス)
[![Rust 1.88+](https://img.shields.io/badge/rust-1.88%2B-orange)](https://www.rust-lang.org)

[English](README.md)

![ベネチアのテーマの Home 画面。フォルダとメモの一覧の奥に大運河が見える](docs/images/home-venice.png)

notrium は選んだフォルダの中にメモを普通の Markdown ファイルとして保存します。
そのためメモはほかのエディタでもそのまま読め、Obsidian の Vault も変換せずに開けます。

画面は書くことに集中できるように作ってあります。
Vim 風のエディタの隣にはプレビューが並び、ページの奥には手描きの風景が淡く見えます。
書いたメモはリンクでつながって建物になり、集まって小さな町を作ります。

notrium は Rust と [Ratatui](https://ratatui.rs) で書かれています。

## 機能

- **普通のファイル**：メモは入れ子のフォルダに置いた `.md` ファイルです。
  notrium はフォルダを再帰的に読み、編集した内容を同じファイルに書き戻します。
  保存は自動で、入力が止まってから約 0.65 秒後に行われます。
- **Vim 風の編集**：ノーマル、インサート、ビジュアルの各モードで主な移動と編集の操作ができ、`:` コマンドと Undo も使えます。
  リスト、番号付きリスト、タスク、引用は VS Code と同じように `Enter` で次の行に続き、`Tab` で一段下がります。
  ノーマルモードの `Tab` はページの左に Vault のフォルダとメモのツリーを開き、`:table 3x4` は 3 列 4 行の空の表を挿入します。
- **GitHub と同じ組み方のプレビュー**：見出し、リスト、タスク、表、注意書き（`> [!NOTE]` など）に加えて、ワンキーでコピーできるコードブロックを表示します。
  TeX の数式は端末の文字で組み、変数などの文字には数学用の斜体を使います。
  Mermaid の図は罫線で描き、フローチャート、シーケンス図、状態遷移図、クラス図、ER 図、円グラフに対応しています。
- **リンクと町の形をした Graph**：メモは `[[メモ名]]` でも、`[表示名](メモ名.md)` のような普通の Markdown のリンクでもつなげます。
  Graph ではつながったメモのまとまりが 1 つの建物になり、リンクの形に応じてバロック、ゴシック、ロマネスクのいずれかの様式で建ちます（日本のテーマでは日本風の建築になります）。
  一方、リンクのないメモは通りに立つ人や物になります。
  建物に入るとメモが扉口や窓、彫像、柱として並び、選んだメモのリンクとバックリンクが横に出ます。
- **検索**：題名のあいまい検索と、全メモの本文の部分一致検索ができます。
  本文で見つかったメモを開くとその語が最初に出てくる箇所にカーソルが移り、`n` で次の箇所へ進めます。
- **日付のカレンダー**：どのフォルダも月のカレンダーとして表示できます。
  日付名のメモ（`2026-06-15.md`）がある日には印が付き、メモのない日を選ぶとその日のメモを作ります。
- **ローカルの Git バックアップ**：書き終えて少し経つと Vault の Markdown を Git にコミットする機能で、push はしません。
- **Obsidian からの取り込み**：Vault を添付ファイルや `.obsidian` の設定ごと新しいフォルダへコピーします。
  内容は変えません。
- **テーマ**：テーマを変えると配色、上部のロゴ、背景の風景が変わります。
  メインは古いヨーロッパの 4 つの場所で、夕暮れのモン・サン＝ミシェル、日没直後のエディンバラ、薄雲のかかったベネチア、夏の午後のドゥブロヴニクを描いています。
  日本の名所のテーマもあり、真夜中の東京、春の富士山、東京の夜桜、紅葉の京都の清水の舞台を選べます。
  さらに、設定ファイルの隣に Rust のファイルを 1 つ置けば自分のテーマも足せます。
  風景の動きはゆっくりで、`--no-motion` を付ければ止まります。

## エディタ

![Editor。左に Vault のフォルダとメモのツリー、中央に Markdown の原文、右にそのプレビューが並ぶ](docs/images/editor.png)

## テーマ

テーマはどれも、ある場所のある時刻を描いたものです。
テーマを変えると配色と上部のロゴだけでなく、Home の背景の風景やページの奥の淡い線画も変わります。
メインのテーマは古いヨーロッパの 4 つの場所です。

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

このほかに日本の名所のテーマもあります。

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

テーマは Home と Graph では `t`、どの画面でも `Ctrl+T` で次に切り替わり、選んだものが Vault に保存されます。
その起動のあいだだけ別のテーマにしたいときは `--theme` で指定します。
自分で書いたテーマを足すこともできます（[自分のテーマを足す](#自分のテーマを足す)）。

## メモで町をつくる

Graph は Vault を城壁に囲まれた町として描きます。
リンクを書くほど町は育ち、小さな家がやがて大聖堂になります。

![町の地図として描いた Graph。リンクでつながったメモのまとまりが大小さまざまな建物になり、リンクでつながる建物のあいだには小道が通り、リンクのないメモは通りの人や木になる](docs/images/graph-town.png)

リンクのないメモは通りに立つ人や木、街灯、屋台ですが、2 つのメモをリンクでつなぐと小さな家が建ちます。
つながるメモが増えるにつれて建物は大きくなり、2 件、3〜7 件、8〜16 件、17〜30 件の 4 段階で姿が変わります。
さらに 4 件以上になると、リンクの形によって建物の様式が決まります。

- **ゴシック**：リンクが鎖のように続くと、尖塔を戴いた背の高い建物になります。
- **バロック**：リンクが 1 つのメモに集まると、円屋根を載せた左右対称の広い建物になります。
- **ロマネスク**：そのどちらでもなければ、切妻屋根の低く簡素な建物になります。

30 件を超えるまとまりはリンクのいちばん少ないところで分かれ、小道でつながった建物の一角になります。

![メモのまとまりが建てられる建物の一覧。リンクのないメモは通りの人や木、2 件なら小さな家になり、そこからロマネスク、ゴシック、バロックの建物がそれぞれ 3 段階に大きくなる](docs/images/graph-grades.png)

建物の上で `Enter` を押すと中に入れます。
中ではメモが建物の正面の一部になっていて、いちばんリンクの多いメモは扉口、リンクが 2 つ以上のメモは窓、道の行き止まりにあるメモは壁龕の彫像として並びます。
メモを選ぶと、そのリンクとバックリンクが横に表示されます。

| 章を鎖のようにつないだゴシック | 1 つのメモにレシピを集めたバロック |
| --- | --- |
| ![小説の章が窓になった背の高いゴシックの建物。真ん中の章が扉口になる](docs/images/graph-gothic.png) | ![円屋根を載せた広いバロックの建物。レシピは壁龕の彫像に、レシピをまとめたメモは扉口になる](docs/images/graph-baroque.png) |

日本のテーマ（`midnight-tokyo`、`mount-fuji`、`yozakura`、`kiyomizu`）では町が日本風の建築で建ちます。
ただし、リンクの形で建物の形が決まる仕組みは変わりません。

- **城（Castle）**：リンクが鎖のように続くと、端の反った軒を石垣の上に何層も重ねた城になります。
- **広間（Hall）**：リンクが 1 つのメモに集まると、反りのある破風を中央に付けた大屋根の広い建物になります。
- **家（House）**：そのどちらでもなければ、低く長い屋根の家になります。

建物の中ではいちばんリンクの多いメモが門に、リンクが 2 つ以上のメモが格子窓や窓に、道の行き止まりにあるメモが提灯になります。
リンクのないメモは礎石の上に立つ柱になります。

町の建て方はテーマに合わせるだけでなく、自分で選ぶこともできます。
Graph で `u` を押すたびに、テーマに合わせた建て方、ヨーロッパ風、日本風、自分の ui の順に切り替わり、選んだものが Vault に保存されます。
その起動のあいだだけ変えたいときは、`--ui european`、`--ui japanese`、`--ui theme` か、自分の ui の名前を付けて起動します。

それぞれの建て方は「ui」と呼ぶ 1 つの Rust ファイルで、テーマのファイルと同じく [yozakura-gallery](https://github.com/tunapeanuts/yozakura-gallery) にあります（テーマは `themes/`、ui は [`ui/`](https://github.com/tunapeanuts/yozakura-gallery/tree/main/ui)）。
自分で書いた ui を足すこともできます（[自分の ui を足す](#自分の-ui-を足す)）。

## インストール

Rust 1.88 以降と、24 ビットカラーに対応したターミナルが必要です。
風景の一部は点字の点で描くので、ターミナルのフォントには点字の文字も必要ですが、多くの等幅フォントに含まれています。
ターミナルの大きさが 43 × 14 文字以上あれば動き、60 × 20 文字以上なら風景が全体に描かれます。

```bash
cargo install --locked --git https://github.com/tunapeanuts/notrium
```

手元でビルドする場合は次のとおりです。

```bash
git clone https://github.com/tunapeanuts/notrium
cd notrium
cargo install --locked --path .
```

どちらの方法でも最適化した実行ファイルが `~/.cargo/bin` に入るので、このフォルダを `PATH` に含めておいてください。

## 使い方

```bash
notrium ~/notes                   # メモのフォルダを開く。なければ作る
notrium ~/notes --theme venice    # 上のテーマのどれかで起動する
notrium ~/notes --ui japanese     # Graph の町を日本風の建築で建てる
notrium ~/notes --no-motion       # 動きを止める
```

画面は Home、Editor、Graph の 3 つで、上部のタブで切り替わります。
操作に迷ったときは、どの画面でも `?` を押せばその画面で使えるキーが表示されます。
また、Home で `f` を押すと景色とアニメーションを全画面で鑑賞できます。
鑑賞中も `t` でテーマを切り替えられ、`f` か `Esc` で Home に戻ります。

| 場所 | 操作 |
| --- | --- |
| Home | `j` `k` 選ぶ、`h` `l` か `Tab` でフォルダとメモの一覧を行き来する、`Enter` 開く、`n` 新しいメモ、`d` メモを削除（先に確認する）、`/` 検索、`r` 最後に編集したメモ、`c` フォルダをカレンダーで表示、`g` Graph、`t` テーマ、`q` 終了 |
| Editor のノーマルモード | `i` `a` `I` `A` `o` `O` 入力を始める、`h` `j` `k` `l` `w` `b` `e` `0` `^` `$` `gg` `G` 移動、`x` `dd` `D` `C` `J` 編集、`v` 選択、`u` Undo、`yy` 行をコピー、`yc` コードブロックをコピー、`Tab` フォルダとメモのツリー |
| Editor のどのモードでも | `Esc` ノーマルモード、`Ctrl+A` `Ctrl+E` 行頭と行末、`Ctrl+S` 保存、`Ctrl+P` プレビュー、`Ctrl+O` Home、`Ctrl+G` Graph、`Ctrl+B` このメモの建物に戻る、`Ctrl+N` 新しいメモ |
| Editor のコマンド | `:w` 保存、`:q` Home、`:wq` 保存して終了、`:delete` メモを削除、`:graph` Graph、`:b` このメモの建物、`:table 3x4` 空の表、`:backup` Git バックアップ |
| Graph | `h` `j` `k` `l` か矢印キーで選ぶ、`H` `J` `K` `L` 建物だけを選ぶ、`Tab` 次の建物、`Enter` 建物に入る、またはメモを開く、`Esc` 外に出る、`u` 町の ui |
| メモのツリー | `j` `k` 選ぶ、`Enter` メモを開く、またはフォルダを開閉する、`h` `l` フォルダを閉じる、開く（`h` は親フォルダへも戻る）、`Tab` か `Esc` で閉じる |
| カレンダー | `h` `l` 前日と翌日、`j` `k` 前週と翌週、`[` `]` 前月と翌月、`T` 今日、`Enter` その日のメモを開く（なければ作る）、`c` メモの一覧に戻す |

Home と Graph では `1`、`2`、`3` でもタブを切り替えられ、`2` を押すと書いていたメモに元のカーソル位置のまま戻ります。
コピーには WSL では `clip.exe`、macOS では `pbcopy`、Linux では `wl-copy`、`xclip`、`xsel` のいずれかを使い、あわせて端末にも OSC 52 で送ります。

### デフォルトの Vault

設定ファイルは `~/.config/notrium/config.toml` で、なければ初回起動時に作成されます。
ただし、環境変数 `XDG_CONFIG_HOME` があれば `$XDG_CONFIG_HOME/notrium/config.toml` を、Windows では `%APPDATA%\notrium\config.toml` を使います。
このファイルの先頭（キー設定の表より前）に `default_vault` を書いておくと、`notrium` と打つだけでその Vault が開きます。

```toml
default_vault = "~/notes"
```

パスは絶対パスか `~/` から始まるパスで指定します。
相対パスも書けますが、その場合は `config.toml` が置かれているディレクトリが基準になります。
起動時に Vault のパスを引数で渡すと、その起動では引数が優先されます。

### キーを変える

Editor のキーも同じ設定ファイルで変えられ、どの Vault を開いても同じ設定が効きます。
設定は表ごとにキーと動作を対応させて書き、書かなかったキーは標準の動作のまま残ります。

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
ビジュアルモードのキーは `[keys.visual]` に書きますが、ノーマルモードの移動のキーもそのまま使えます。

変えられないものもあります。
入力モードのキーは 1 つずつしか書けないので、`j k` のような 2 つのキーで入力モードを抜ける設定はできません。
Home、Graph、メモのツリーのキーも変えられません。

ファイルに使えない書き方があると、起動したときに下のステータス行にその内容が出て、そのキーは元のまま残ります。
設定が効いているかどうかは `?` で開くヘルプで確かめられます。

| 場所 | 動作 |
| --- | --- |
| どのモードでも | `move_left` `move_right` `move_up` `move_down` `line_start` `first_nonblank` `line_end` `word_forward` `word_backward` `word_end` `first_line` `last_line` `search_next` `search_previous` `normal_mode`、および `save` `home` `graph` `building` `toggle_preview` `new_note` `delete_note` `files` `help` `search` |
| ノーマルモード | `insert` `append` `append_line_end` `insert_line_start` `open_below` `open_above` `delete_char` `delete_line` `delete_to_line_end` `change_to_line_end` `join_lines` `undo` `copy_line` `copy_code_block` `command_line` `find` `visual` |
| ビジュアルモード | `delete_selection` `copy_selection` `visual` |
| 入力モード | `backspace` `delete_char` `newline` `break_line` `indent` `outdent` |

`search` は `/` と同じく全部のメモの検索を開きます。
これに対して `find` は Vim の `/` のようにこのメモの中を探す動作で、標準ではどのキーにも割り当てられていません。
語を入力するとカーソルがその語へ移り、`n` と `N` で次の箇所と前の箇所へ進めるほか、その語を含むメモの一覧も開きます。
大文字と小文字は検索と同じく区別しません。

### 自分のテーマを足す

自分のテーマは 1 つの Rust のファイルです。
`config.toml` と同じフォルダの `themes` フォルダ（`~/.config/notrium/themes/`）に置いておくと、notrium が起動するときに手元の Rust でビルドして読み込みます。
ファイル名から `.rs` を除いたものがテーマの名前になり、`--theme` で指定できるほか、`t` や `Ctrl+T` で切り替えていくと上のテーマの後に出てきます。

最初のビルドは Ratatui と yozakura-gallery を取得するのでネットワークが必要で、1 分ほどかかることがあります。
2 回目からはファイルが変わったときだけビルドし直し、その際ネットワークにつながっていれば yozakura-gallery も最新にします。
ビルドできなかったファイルがあるとステータス行にその旨が出て、コンパイラのエラーを書いたログの場所もわかります。

[yozakura-gallery](https://github.com/tunapeanuts/yozakura-gallery) のテーマも同じ形のファイルなので、名前を指定するだけで取り込めます。

```bash
notrium --add-theme              # gallery のテーマを一覧する
notrium --add-theme moonlit-bay  # moonlit-bay を themes フォルダに置いてビルドする
```

同じテーマをもう一度取り込むと gallery の最新版に置き換わります。
このとき同じ名前で中身の違うファイルがあれば、消さずに `NAME.rs.old` として残します。
どんなテーマがあるかは、yozakura-gallery のアプリで探して眺められます。

自分で書くなら [docs/themes/moonlit-bay.rs](docs/themes/moonlit-bay.rs) を元にするのが早く、ファイルに書けるものは [docs/themes.ja.md](docs/themes.ja.md) にまとめてあります。
なお、テーマはプログラムで、Vim のプラグインと同じく notrium と同じ権限で動きます。
信頼できるものだけを入れてください。

### 自分の ui を足す

Graph の町の見た目を決める ui も、テーマと同じように 1 つの Rust のファイルとして足せます。
置き場所は `config.toml` と同じフォルダの `ui` フォルダ（`~/.config/notrium/ui/`）で、notrium が自分のテーマと同じようにビルドして読み込みます。
ファイル名から `.rs` を除いたものが ui の名前になり、`--ui` やテーマの `ARCHITECTURE` で指定できます。
Graph で `u` を押したときは、ヨーロッパ風と日本風の後に出てきます。

ビルドできなかったファイルがあると、テーマのときと同じくステータス行にログの場所が出ます。
描いている途中で ui が panic した場合はステータス行にその場所が出て、町はヨーロッパ風で描かれます。

yozakura-gallery の ui は `notrium --add-ui` で一覧でき、`notrium --add-ui NAME` で取り込めます。

自分で書くなら yozakura-gallery の [`european.rs`](https://github.com/tunapeanuts/yozakura-gallery/blob/main/ui/european.rs) か [`japanese.rs`](https://github.com/tunapeanuts/yozakura-gallery/blob/main/ui/japanese.rs) を元にできます。
ファイルに書くものは同じく yozakura-gallery の [ui の作り方](https://github.com/tunapeanuts/yozakura-gallery/blob/main/docs/making-ui.ja.md) にまとめてあります。
ui もプログラムなので、信頼できるものだけを入れてください。

### Obsidian の Vault

Obsidian の Vault はフォルダを指定すれば直接開けますが、その場合は中の Markdown ファイルをそのまま編集することになります。
元の Vault を残したまま試したいときは、まだ存在しないフォルダへ取り込んでください。

```bash
notrium --import "$HOME/Documents/Obsidian Vault" "$HOME/notes"
notrium "$HOME/notes"
```

取り込みでは Markdown、添付ファイル、`.obsidian` の設定を内容を変えずにコピーし、コピーしたメモを読み込めることまで確かめます。
ただし、元のフォルダにシンボリックリンクや特殊なファイルがあると取り込みを中止します。

コピーはしますが、notrium 自体は `.obsidian` の設定を使わず、添付ファイルも表示しません。
Markdown の中のリンクや埋め込みは書かれたまま残します。

### Git バックアップ

Editor のノーマルモードで `:backup on` を実行すると Vault の Git バックアップが始まります。
Vault がすでに Git リポジトリならその履歴を引き継ぎ、そうでなければ Vault のフォルダを起点にリポジトリを作って最初のスナップショットをコミットします。
リポジトリは Vault のフォルダから始まっている必要があるので、別のリポジトリの中にある Vault ではバックアップを使えません。

始めた後は、書き終えてから 2 分後と終了時に自動でコミットします。
対象は notrium が保存したメモだけなので、ほかにステージしてある変更には触れません。
push もしません。

| コマンド | 内容 |
| --- | --- |
| `:backup on`、`:backup off` | バックアップを始める、止める |
| `:backup now` | すぐにコミットする |
| `:backup status` | バックアップの状態を表示する |
| `:backup interval 5m` | 待ち時間を 5 分にする。`s`（秒）、`m`（分）、`h`（時間）を使い、10 秒から 24 時間まで指定できる |

### notrium が Vault に書き込むもの

notrium は Vault の中に、メモのほかに `.notrium/` フォルダを作ります。
このフォルダにはテーマ、選んだ Graph の ui、カレンダーで表示するフォルダ、バックアップの設定、まだコミットしていない保存の記録が入っていて、消すと設定が初期状態に戻ります。

## 制約

- notrium を開いているあいだにほかのプログラムがファイルを変更しても読み込み直しません。
- Vim の操作は主なものだけなので、Vim と完全に同じようには使えません。
- 画像は表示しません。
- 数式は端末の文字で組むので、複雑な式は簡略な形になります。
- 𝑥 や ℝ のような数式の文字を表示するには、その文字を持つフォントが必要です。
  ただし、たいていの端末は代わりのフォントで表示します。
- Mermaid の図のうち、ガントチャートやマインドマップなどの種類はコードのまま表示します。
  サブグラフは中の箱だけを描き、囲む枠は描きません。

## 開発に参加する

プルリクエストの前に実行する確認は [CONTRIBUTING.md](CONTRIBUTING.md) に、コードの構成と性能の記録は [設計と性能の記録](docs/architecture.md) にまとめています。

## ライセンス

[Apache License, Version 2.0](LICENSE-APACHE) と [MIT license](LICENSE-MIT) のどちらかを選んで利用できます。

明示的に別の意思表示をしない限り、このプロジェクトに含めることを意図して提出された貢献（Apache-2.0 ライセンスの定義による）は、追加の条件なしに上記の二重ライセンスで提供されるものとします。
