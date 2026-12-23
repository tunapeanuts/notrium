# テーマを書く

[English](themes.md)

自分のテーマは、1 つの Rust のファイルである。
中身は Home 画面の風景で、[Ratatui](https://ratatui.rs) と [yozakura-gallery](https://github.com/tunapeanuts/yozakura-gallery) で描く。
必要なら、配色、ロゴ、Graph の建物も決められる。
2 つのクレートは notrium が用意するので、ファイルには `Cargo.toml` も `main` も要らない。
[themes/moonlit-bay.rs](themes/moonlit-bay.rs) は、そのまま使えるテーマの見本である。
ほかのテーマ、[テーマの作り方](https://github.com/tunapeanuts/yozakura-gallery/blob/main/docs/making-themes.ja.md) の手引き、テーマを探して眺めるアプリは yozakura-gallery にある。
notrium に入っているテーマも同じ形のファイルで、notrium はビルドするときに yozakura-gallery の [`themes/`](https://github.com/tunapeanuts/yozakura-gallery/tree/main/themes) から取り込む。

テーマを使うには、ファイルを `~/.config/notrium/themes/`（`config.toml` と同じフォルダの `themes`）に置いて notrium を起動する。
yozakura-gallery のテーマは `notrium --add-theme NAME` でそこに置ける。
`notrium --add-theme` だけなら、gallery のテーマを一覧する。
ファイル名から `.rs` を除いたものがテーマの名前になる。
名前には英字、数字、ハイフンを使い、notrium に入っているテーマの名前とは重ならないようにする。

## ファイルに書くもの

必須なのは `panorama` だけである。
ファイルが書かなかったものには、表の右の列の既定値が使われる。
どの項目も `pub` を付けなくてよい。

| 項目 | 書かなかったとき |
| --- | --- |
| `fn panorama(width: u16, rows: u16, horizon: u16, seconds: f64) -> Pixels` | （必須） |
| `fn page(width: u16, height: u16, seconds: f64) -> Braille` | ページの奥には何も描かない |
| `const MARK: [&str; 4]` | 星の下の丘 |
| `const PALETTE: [Color; 13]` | 石の色のまま（`mont-saint-michel` と同じ） |
| `const ARCHITECTURE: &str` | `"european"` |

`Pixels` と `Braille` は yozakura-gallery の型で、`Color` は Ratatui の型である。
`panorama` と `page` は、ほかの Ratatui のウィジェットを返してもよい。

### `panorama`

Home 画面の背景の風景で、`f` で開く全画面の鑑賞でも使われる。
大きさは横 `width` 画素、縦 `rows` 画素である。
`Pixels` の描き方に合わせて、画面の 1 行に上下 2 つの画素が入る。
`horizon` は、notrium が地平線を置きたい画素の行である。
画面の上から 4 分の 1 ほどの位置で、その下の水面や地面に一覧が載る。
`seconds` は notrium を起動した時刻の 0 時からの秒数から始まる。
エディンバラの時計塔は、この値を時刻として読む。
`seconds` は風景が動いているあいだ進み、`--no-motion` では止まる。

風景が動いているあいだ、notrium は 1 秒に 20 回ほど風景を描かせるので、処理は軽く保つ。
風景は自分の色のまま表示され、パレットは掛からない。

### `page`

Editor のページの奥に描く淡い線画で、大きさは横 `width` セル、縦 `height` セルである。
`Braille` では、1 つのセルに横 2 つ、縦 4 つの点が入る。
点のあるセルだけが、指定した色でページの地の上に描かれる。
ページの地の色は `PALETTE[1]` なので、その色に近い線は文字の奥で淡く見える。

### `MARK`

上部の名前の横に出るロゴで、点字の点を 4 行で書く。
点のあるところを `#`、ないところを `.` で書く。
ロゴの 1 文字に横 2 つの点が入るので、4 行の幅はすべて同じ偶数にする。

### `PALETTE`

notrium は 13 の石の色で画面を描いており、パレットにはそれぞれの色を何色に置き換えるかを、下の表の順に書く。
13 色の中間の色は、いちばん近い石の色の置き換え先へ、そこからの差の大部分を保ったまま移る。

| | 石の色 | RGB | 使われる場所 |
| --- | --- | --- | --- |
| 0 | shadow | 18, 17, 16 | 画面の地 |
| 1 | nave | 26, 25, 23 | パネルとページ |
| 2 | apse | 40, 38, 35 | 選んでいる行 |
| 3 | mortar | 72, 69, 65 | 罫線と枠 |
| 4 | granite | 146, 141, 133 | 控えめな文字 |
| 5 | ivory | 214, 207, 195 | 文字 |
| 6 | tawny | 178, 165, 146 | 動かないものの強調 |
| 7 | gold | 198, 162, 108 | 動く光（保存や書いたばかりの文字） |
| 8 | slate | 124, 136, 150 | その土地の控えめな色 |
| 9 | sea | 124, 146, 136 | 同上、および入力モード |
| 10 | sand | 172, 158, 134 | 同上、およびコマンドモード |
| 11 | rust | 168, 98, 86 | 同上 |
| 12 | rubric | 192, 124, 104 | 見出し |

### `ARCHITECTURE`

Graph の町を描く ui である。
Vault で `u` や `--ui` によって ui を選んでいなければ、この ui で描く。
`"european"` ならロマネスク、ゴシック、バロックで、`"japanese"` なら家、城、広間で建つ。
どちらも [yozakura-gallery の `ui/`](https://github.com/tunapeanuts/yozakura-gallery/tree/main/ui) にある ui である。
`config.toml` と同じフォルダの `ui` フォルダに置いた自分の ui の名前も指定でき、notrium にない名前なら町はヨーロッパ風で建つ。

## ビルドと失敗したとき

notrium は、テーマを初めて読み込むときにビルドし、その後はファイルが変わったときだけビルドし直す。
ビルドし直す前に yozakura-gallery を最新にするので、gallery に後から増えた道具もファイルから使える。
ネットワークにつながっていなければ、手元にある yozakura-gallery でビルドする。
最初のビルドには 1 分ほどかかることがあり、Ratatui と yozakura-gallery を取得するためにネットワークが要る。
2 回目からは数秒で終わる。
ビルドしたものは `~/.cache/notrium/themes/` に置かれる。
環境変数 `XDG_CACHE_HOME` があればその下に、Windows では `%LOCALAPPDATA%\notrium\themes` に置かれ、いつ消してもよい。

ビルドできなかったときは、notrium はそのテーマを除いて起動し、ステータス行にコンパイラのエラーを書いたログの場所を出す。
ログのエラーは、自分のファイルの行を指している。
描いている途中でテーマが panic したときは、そのテーマは描くのをやめ、ステータス行に panic した場所が出る。
notrium が使えないもの（3 行しかないロゴなど）をテーマが渡したときは、ステータス行にその旨が出て、代わりに既定値が使われる。

## ビルドの仕組み

notrium は、ファイルを `~/.cache/notrium/themes/crates/` の専用のクレートに写し、その後ろに、ファイルが書かなかったものを補う数行を足す。
これを、Ratatui 0.30 と、リポジトリから取得した yozakura-gallery を使うライブラリとしてビルドする。
ライブラリと notrium のあいだでやり取りするのは、数値、文字列、そして「1 つの文字と 2 つの色」からなるセルだけである。
このため、notrium 自身がどの Rust コンパイラや Ratatui でビルドされていても、テーマはそのまま動く。
テーマはプログラムであり、Vim のプラグインと同じく notrium と同じ権限で動くので、信頼できるものだけを入れる。
