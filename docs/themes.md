# Writing a theme

[日本語](themes.ja.md)

A theme of your own is one Rust file: a scene for the Home screen, drawn with [Ratatui](https://ratatui.rs) and [yozakura-gallery](https://github.com/tunapeanuts/yozakura-gallery), and, if you like, its colours, its mark and the buildings of its Graph.
notrium brings both crates, so the file needs no `Cargo.toml` and no `main`.
[themes/moonlit-bay.rs](themes/moonlit-bay.rs) is a whole theme to start from.
yozakura-gallery holds more themes, a guide to [making a theme](https://github.com/tunapeanuts/yozakura-gallery/blob/main/docs/making-themes.md), and an app to search and watch them.
The themes notrium comes with are files of the same kind: notrium takes them from yozakura-gallery's [`themes/`](https://github.com/tunapeanuts/yozakura-gallery/tree/main/themes) when it is built.

To use a theme, put its file in `~/.config/notrium/themes/` (the `themes` folder beside `config.toml`) and start notrium.
`notrium --add-theme NAME` puts a theme from yozakura-gallery there, and `notrium --add-theme` lists them.
The file's name without `.rs` is the theme's name, in letters, digits and hyphens, and not the name of a theme notrium comes with.

## What the file contains

Only `panorama` is needed; for anything else the file leaves out, notrium uses what the table gives.
The items need not be `pub`.

| Item | Left out |
| --- | --- |
| `fn panorama(width: u16, rows: u16, horizon: u16, seconds: f64) -> Pixels` | (needed) |
| `fn page(width: u16, height: u16, seconds: f64) -> Braille` | nothing behind the page |
| `const MARK: [&str; 4]` | a hill under a star |
| `const PALETTE: [Color; 13]` | the stone colours, as in `mont-saint-michel` |
| `const ARCHITECTURE: &str` | `"european"` |

`Pixels` and `Braille` are yozakura-gallery's, and `Color` is Ratatui's.
`panorama` and `page` may return any other Ratatui widget instead.

### `panorama`

The scene behind the Home screen, and behind the full-screen view that `f` opens.
It is `width` pixels across and `rows` down, two pixels to a row of the screen, one above the other, as `Pixels` draws them.
`horizon` is the pixel row where notrium would have the horizon: about a quarter of the way down, so that the lists lie on the water or the ground below it.
`seconds` starts at the time of day notrium started at, in seconds since midnight, as the clock on Edinburgh's tower reads it; it runs on while the scene moves, and stands still with `--no-motion`.

notrium asks for the scene about twenty times a second while it moves, so keep it quick.
The scene keeps its own colours: the palette is not applied to it.

### `page`

Faint lines behind the page in the Editor, over `width` cells across and `height` down; `Braille` gives each cell two dots across and four down.
Only the cells with dots in them are drawn, in the colours you give, over the page's ground, which is `PALETTE[1]`.
Lines close to that colour stay faint behind the text.

### `MARK`

The mark beside the name in the header: four rows of Braille dots, `#` for a dot and `.` for none.
The rows are all as wide as each other, and the width is even, as each character of the mark holds two dots across.

### `PALETTE`

notrium draws its screens in thirteen stone colours, and the palette gives what each becomes, in this order.
A colour between them moves with the nearest one, keeping most of how far it lies from it.

| | Stone | RGB | Where |
| --- | --- | --- | --- |
| 0 | shadow | 18, 17, 16 | the ground of the screen |
| 1 | nave | 26, 25, 23 | panels and the page |
| 2 | apse | 40, 38, 35 | the chosen row |
| 3 | mortar | 72, 69, 65 | rules and borders |
| 4 | granite | 146, 141, 133 | quiet text |
| 5 | ivory | 214, 207, 195 | text |
| 6 | tawny | 178, 165, 146 | accents that hold still |
| 7 | gold | 198, 162, 108 | light that moves: a save, fresh ink |
| 8 | slate | 124, 136, 150 | quiet colours of the place |
| 9 | sea | 124, 146, 136 | the same, and insert mode |
| 10 | sand | 172, 158, 134 | the same, and command mode |
| 11 | rust | 168, 98, 86 | the same |
| 12 | rubric | 192, 124, 104 | headings |

### `ARCHITECTURE`

The ui the Graph's town is drawn in, unless the vault chooses one with `u` or `--ui`: `"european"`, in Romanesque, Gothic and Baroque, or `"japanese"`, as houses, castles and halls.
These are the uis in [yozakura-gallery's `ui/`](https://github.com/tunapeanuts/yozakura-gallery/tree/main/ui).
It can also name a ui of your own, a file in the `ui` folder beside `config.toml`; a name notrium does not have draws the town European.

## Building and mistakes

notrium builds a theme the first time it starts with it, and again only when the file changes.
Before it builds a file again, it moves on to yozakura-gallery's latest, so that the file can use what the gallery has gained since; without the network, it builds with the yozakura-gallery it had.
The first build can take a minute, and needs the network to fetch Ratatui and yozakura-gallery; later ones take a few seconds.
What notrium builds is kept in `~/.cache/notrium/themes/` (under `$XDG_CACHE_HOME` if it is set, and `%LOCALAPPDATA%\notrium\themes` on Windows), and can be deleted at any time.

If the file does not build, notrium starts without the theme, and the status line names a log with the compiler's errors, pointing into your file.
If the theme panics while it draws, it stops drawing, and the status line says where it panicked.
Something the theme gives that notrium cannot use, such as a mark of three rows, is named in the status line, and its default is used instead.

## How it is built

notrium copies the file into a crate of its own in `~/.cache/notrium/themes/crates/`, adds a few lines after it that bring in what the file leaves out, and builds it as a library with Ratatui 0.30 and yozakura-gallery from its repository.
The library hands notrium only numbers, text, and cells of a character and two colours, so it does not matter which Rust compiler or which Ratatui notrium itself was built with.
A theme is a program, and runs with notrium's rights, as a Vim plugin does: add only themes you trust.
