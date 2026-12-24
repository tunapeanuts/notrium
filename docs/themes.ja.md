# テーマを書く

[English](themes.md)

自分のテーマは 1 つの Rust のファイルとして書く。
中心になるのは Home 画面の風景で、[Ratatui](https://ratatui.rs) と [yozakura-gallery](https://github.com/tunapeanuts/yozakura-gallery) を使って描くが、必要なら配色、ロゴ、Graph の建物も決められる。
この 2 つのクレートは notrium が用意するので、`Cargo.toml` や `main` を書く必要はない。

見本としては、そのまま使えるテーマの [themes/moonlit-bay.rs](themes/moonlit-bay.rs) がある。
さらに yozakura-gallery には、ほかのテーマや [テーマの作り方](https://github.com/tunapeanuts/yozakura-gallery/blob/main/docs/making-themes.ja.md) の手引き、テーマを探して眺めるアプリがそろっている。
notrium に入っているテーマも同じ形のファイルで、ビルドのときに yozakura-gallery の [`themes/`](https://github.com/tunapeanuts/yozakura-gallery/tree/main/themes) から取り込んでいる。

書いたテーマを使うには、ファイルを `~/.config/notrium/themes/`（`config.toml` と同じフォルダの `themes`）に置いて notrium を起動する。
ファイル名から `.rs` を除いたものがテーマの名前になるので、ファイル名には英字、数字、ハイフンを使い、notrium に入っているテーマと重ならない名前を付ける。
yozakura-gallery のテーマなら `notrium --add-theme NAME` で同じ場所に置け、名前を省いて `notrium --add-theme` とすれば一覧が出る。

## ファイルに書くもの

必ず書くのは `panorama` だけで、ほかの項目を書かなかったときは表の右の列の既定値が使われる。
どの項目も `pub` を付けなくてよい。

| 項目 | 書かなかったとき |
| --- | --- |
| `fn panorama(width: u16, rows: u16, horizon: u16, seconds: f64) -> Pixels` | （必須） |
| `fn page(width: u16, height: u16, seconds: f64) -> Braille` | ページの奥には何も描かない |
| `const MARK: [&str; 4]` | 星の下の丘 |
| `const PALETTE: [Color; 13]` | 石の色のまま（`mont-saint-michel` と同じ） |
| `const ARCHITECTURE: &str` | `"european"` |

`Pixels` と `Braille` は yozakura-gallery の型で、`Color` は Ratatui の型である。
ただし、`panorama` と `page` はほかの Ratatui のウィジェットを返してもよい。

### `panorama`

Home 画面の背景になる風景で、`f` で開く全画面の鑑賞でも使われる。
大きさは横 `width` 画素、縦 `rows` 画素で、`Pixels` の描き方に合わせて画面の 1 行に上下 2 つの画素が入る。

`horizon` は notrium が地平線を置きたい画素の行を表す。
画面の上から 4 分の 1 ほどの位置にあたり、その下の水面や地面にはメモの一覧が載る。

`seconds` は風景の時計で、notrium を起動した時刻を 0 時からの秒数で表した値から始まる。
そのためエディンバラの時計塔は、この値を時刻として読んで今の時刻を指している。
時計は風景が動いているあいだ進み、`--no-motion` では止まる。

風景が動いているあいだは 1 秒に 20 回ほど描き直すので、処理は軽く保つ。
なお、風景は自分の色のまま表示され、パレットは掛からない。

### `page`

Editor のページの奥に描く淡い線画で、大きさは横 `width` セル、縦 `height` セルである。
`Braille` では 1 つのセルに横 2 つ、縦 4 つの点が入り、点のあるセルだけが指定した色でページの地の上に描かれる。
ページの地の色は `PALETTE[1]` なので、それに近い色の線を引けば文字の奥で淡く見える。

### `MARK`

上部の名前の横に出るロゴで、点字の点を 4 行の文字列で表す。
点のあるところは `#`、ないところは `.` と書く。
ロゴの 1 文字には横 2 つの点が入るので、4 行の幅は同じ偶数にそろえる。

### `PALETTE`

notrium は 13 の石の色で画面を描いている。
パレットには、それぞれの石の色を何色に置き換えるかを下の表の順に書く。
13 色の中間にあたる色は、いちばん近い石の色の置き換え先へ、元の差の大部分を保ったまま移る。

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

Graph の町を描く ui の名前で、Vault で `u` や `--ui` によって ui を選んでいないときに使われる。
`"european"` なら町はロマネスク、ゴシック、バロックで、`"japanese"` なら家、城、広間で建つ。
この 2 つは [yozakura-gallery の `ui/`](https://github.com/tunapeanuts/yozakura-gallery/tree/main/ui) にある ui だが、`config.toml` と同じフォルダの `ui` フォルダに置いた自分の ui の名前も指定できる。
notrium にない名前を書いたときは、町はヨーロッパ風で建つ。

## ビルドと失敗したとき

notrium はテーマを初めて読み込むときにビルドし、その後はファイルが変わったときだけビルドし直す。
最初のビルドは Ratatui と yozakura-gallery を取得するのでネットワークが要り、1 分ほどかかることがあるが、2 回目からは数秒で終わる。
また、ビルドし直す前には yozakura-gallery を最新にするので、gallery に後から増えた道具もファイルから使える。
このときネットワークにつながっていなければ、手元にある yozakura-gallery でビルドする。

ビルドしたものは `~/.cache/notrium/themes/` に置かれ、いつ消してもよい。
ただし、環境変数 `XDG_CACHE_HOME` があればその下に、Windows では `%LOCALAPPDATA%\notrium\themes` に置かれる。

ビルドできなかったテーマがあっても、notrium はそのテーマを除いて起動する。
ステータス行にはコンパイラのエラーを書いたログの場所が出て、ログのエラーは自分のファイルの行を指している。

描いている途中でテーマが panic したときは、そのテーマは描くのをやめ、ステータス行に panic した場所が出る。
一方、3 行しかないロゴのように notrium が使えないものをテーマが渡したときは、ステータス行にその旨が出て代わりに既定値が使われる。

## ビルドの仕組み

notrium はファイルを `~/.cache/notrium/themes/crates/` の専用のクレートに写し、その後ろに、ファイルが書かなかったものを補う数行を足す。
そして、このクレートを Ratatui 0.30 とリポジトリから取得した yozakura-gallery を使うライブラリとしてビルドする。

ライブラリと notrium がやり取りするのは数値、文字列、そして「1 つの文字と 2 つの色」からなるセルだけである。
このため、notrium 自身がどの Rust コンパイラや Ratatui でビルドされていてもテーマはそのまま動く。

なお、テーマはプログラムであり、Vim のプラグインと同じく notrium と同じ権限で動くので、信頼できるものだけを入れる。
