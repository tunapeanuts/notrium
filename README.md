# notrium

```text
                    N O T R I U M
                         ✥
             The architecture of thought.

      A local Markdown notebook, drawn in the terminal.
```

西洋建築の対称性とステンドグラスの色を、執筆に集中できる TUI に取り入れたデモです。Rust と Ratatui で動き、メモは普通の `.md` ファイルとしてローカルに保存されます。

## 起動

Rust 1.88 以降と True Color 対応ターミナルを使います。

```bash
cargo run --release
```

引数を省略すると、同梱の `demo-vault/` を開きます。既存の Markdown フォルダを開くにはパスを渡します。フォルダがない場合は作成されます。

```bash
cargo run --release -- ~/Documents/notes
cargo run --release -- ~/Documents/notes --no-motion
```

実行ファイルは `target/release/notrium` です。ターミナルは 43 × 14 以上を推奨します。

## 画面と操作

| 画面 | 操作 |
| --- | --- |
| 玄関 | `n` 新規、`/` 検索、`r` メモを開く、`g` 薔薇窓、`q` 終了 |
| 執筆室 | `i` 入力、`Esc` ノーマル、`h j k l` 移動、`a` 追記、`o` 改行、`x` 文字削除、`dd` 行削除、`v` 選択、`u` Undo |
| 執筆室 | `Ctrl+S` 保存、`Ctrl+N` 新規、`Ctrl+P` プレビュー、`Tab` サイドバー、`Ctrl+G` 薔薇窓、`/` 全文検索 |
| コマンド | `:w` 保存、`:q` 玄関、`:wq` 保存して終了、`:delete` 削除確認、`:graph` 薔薇窓 |
| 薔薇窓 | `h/l` または矢印でメモ選択、`Enter` 開く、`Esc` 玄関 |

どの画面でも `?` でヘルプを表示できます。変更は約 650 ms 操作が止まった後に自動保存され、画面移動や終了時にも保存されます。保存時は下部の線に短い金色の光が走ります。

## このデモでできること

- 既存フォルダ内の Markdown を再帰的に読み込み、作成・編集・削除する
- ファイル名のあいまい検索と、本文の部分一致検索を使う
- 見出し・リスト・WikiLink の色分けと簡易プレビューを使う
- `[[ノート名]]` の実際のリンクとバックリンクを薔薇窓に表示する
- 動きを `--no-motion` で止める

Vim 操作と Markdown プレビューは主要操作に絞った実装です。外部で変更されたファイルの自動再読込、完全な Vim 互換、画像・数式の表示はまだありません。

## 開発

```bash
cargo test --offline
cargo fmt --check
```
