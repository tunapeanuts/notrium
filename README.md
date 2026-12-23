# notrium

A local-first Markdown editor for the terminal, drawn like old European architecture.

[![Release](https://img.shields.io/github/v/release/tunapeanuts/notrium)](https://github.com/tunapeanuts/notrium/releases/latest)
[![CI](https://github.com/tunapeanuts/notrium/actions/workflows/ci.yml/badge.svg)](https://github.com/tunapeanuts/notrium/actions/workflows/ci.yml)
[![License: MIT OR Apache-2.0](https://img.shields.io/badge/license-MIT%20OR%20Apache--2.0-blue)](#license)
[![Rust 1.88+](https://img.shields.io/badge/rust-1.88%2B-orange)](https://www.rust-lang.org)

[日本語](README.ja.md)

![The home screen in the Venice theme: the Grand Canal behind the folder and note lists](docs/images/home-venice.png)

notrium keeps your notes as plain Markdown files in a folder you choose, so any other editor can still read them and an existing Obsidian vault opens as it is.
It gives that folder a quiet place to write: a Vim-style editor beside a live preview, a graph that turns linked notes into a small town of buildings, and a hand-drawn scene behind the page.
It is written in Rust with [Ratatui](https://ratatui.rs).

## Features

- **Plain files.** Notes are `.md` files in nested folders. notrium reads them recursively and writes them back in place, saving about two-thirds of a second after you stop typing.
- **Vim-style editing.** Normal, insert and visual modes with the common motions and operators, `:` commands and undo. Lists, numbered lists, tasks and quotes continue onto the next line as they do in VS Code, and `Tab` indents a list item. In Normal mode, `Tab` opens the vault's folders and notes as a tree beside the page. `:table 3x4` puts in an empty table of three columns and four rows.
- **A preview set like GitHub's.** Headings, lists, task lists, tables, alerts (`> [!NOTE]` and the rest), code blocks you can copy with one key, TeX math laid out in terminal characters with its letters in mathematical italic, and Mermaid diagrams (flowcharts, sequence, state, class and ER diagrams, and pie charts) drawn with box-drawing characters.
- **Links and a town-shaped graph.** `[[Note]]` links and Markdown links such as `[text](Note.md)` connect notes. In the Graph, each group of linked notes becomes a building, Baroque, Gothic or Romanesque by how its links are shaped (in Japanese style architecture with the themes of Japan), and notes without links stand in the streets as people and objects. Enter a building to see its notes as its doorway, windows, statues and columns, with their links and backlinks beside it.
- **Search.** Fuzzy search on titles, and substring search through every note's text. Opening a note found by its text puts the cursor on the first place the word appears, and `n` goes on to the next.
- **Daily calendar.** Show any folder as a month calendar. Notes named by date (`2026-06-15.md`) are marked on it, and choosing an empty day creates that day's note.
- **Local Git backups.** Optionally commit the vault's Markdown to Git a little while after you stop writing. Nothing is ever pushed.
- **Obsidian import.** Copy a vault, with its attachments and `.obsidian` settings, into a new folder without changing a byte.
- **Themes.** The main themes are four places in old Europe, each with its own colours, header mark and scenes: Mont-Saint-Michel at dusk, Edinburgh in the blue hour, Venice under thin cloud and Dubrovnik on a summer afternoon. Beyond Europe there are famous places in Japan: Tokyo at midnight, Mount Fuji in spring, cherry blossom at night in Tokyo and the wooden stage of Kiyomizu in Kyoto over autumn maples. The motion is slow and calm, and `--no-motion` turns it off. A theme of your own is one Rust file put beside the config.

## The editor

![The editor: the tree of the vault's folders and notes on the left, the Markdown source in the middle and its preview on the right](docs/images/editor.png)

## Themes

Each theme is a place at an hour of the day, with its own colours, its own mark in the header, a scene behind Home, and faint lines behind the page.
The main themes are four places in old Europe.

<table>
  <tr>
    <td width="50%" align="center"><img src="docs/images/home-mont-saint-michel.png" alt="Mont-Saint-Michel at dusk across the bay"><br><code>mont-saint-michel</code>: the Mount across its bay at dusk</td>
    <td width="50%" align="center"><img src="docs/images/home-edinburgh.png" alt="Edinburgh Castle lit gold on its crag beyond the roofs of the town after sunset"><br><code>edinburgh</code>: the castle beyond the roofs of the town after sunset</td>
  </tr>
  <tr>
    <td width="50%" align="center"><img src="docs/images/home-venice.png" alt="The Grand Canal in Venice with the dome of the Salute"><br><code>venice</code>: the Grand Canal under thin cloud</td>
    <td width="50%" align="center"><img src="docs/images/home-dubrovnik.png" alt="The old town of Dubrovnik and its harbour seen from the hill above"><br><code>dubrovnik</code>: the old town and its harbour on a summer afternoon</td>
  </tr>
</table>

Beyond Europe, there are also themes from famous places in Japan.

<details>
<summary><b>Japan</b>: Tokyo at midnight, Mount Fuji in spring, cherry blossom at night and Kiyomizu in autumn</summary>
<br>
<table>
  <tr>
    <td width="50%" align="center"><img src="docs/images/home-midnight-tokyo.png" alt="Tokyo Tower lit orange among the lights of the city at midnight, seen from high above"><br><code>midnight-tokyo</code>: Tokyo Tower and the city at midnight, seen from high above</td>
    <td width="50%" align="center"><img src="docs/images/home-mount-fuji.png" alt="Mount Fuji under snow beyond cherry trees in bloom, with a five-storied pagoda on the right"><br><code>mount-fuji</code>: Mount Fuji beyond cherry trees in bloom and a five-storied pagoda on a spring morning</td>
  </tr>
  <tr>
    <td width="50%" align="center"><img src="docs/images/home-yozakura.png" alt="Cherry trees in bloom at night over a moat, with festival stalls and paper lanterns along both banks and Tokyo Tower lit orange far off"><br><code>yozakura</code>: cherry blossom at night along a moat, with festival stalls and lanterns on the banks and Tokyo Tower far off</td>
    <td width="50%" align="center"><img src="docs/images/home-kiyomizu.png" alt="The great hall of Kiyomizu and its wooden stage, lit up at night over red and orange maples, with a gold maple on the left and the lights of the city far off"><br><code>kiyomizu</code>: the wooden stage of Kiyomizu in Kyoto over autumn maples, lit up at night, with the lights of the city far off</td>
  </tr>
</table>
</details>

Press `t` on the Home and Graph screens, or `Ctrl+T` anywhere, to move to the next theme.
The choice is saved in the vault, and `--theme` sets one for a single session.
You can add themes of your own as well: see [Your own themes](#your-own-themes).

## Build a town

The Graph draws the vault as a walled town, and the town grows as you write.
Every link can raise a house, and a house can grow into a cathedral.

![The Graph as a town plan: buildings of every size for groups of linked notes, footpaths between buildings whose notes link, and people and trees in the streets for notes without links](docs/images/graph-town.png)

A note with no links stands in the street as a person, a tree, a lamp or a stall.
Link two notes and they raise a small house.
The more notes a group of links takes in, the larger its building grows, through four sizes: 2 notes, 3 to 7, 8 to 16, and 17 to 30.
From four notes on, the shape of the links decides how the building is raised:

- **Gothic**: links that run on in a chain build it tall and stepped, under a spire.
- **Baroque**: links gathered round one note build it wide and symmetrical, under a dome.
- **Romanesque**: anything in between builds it low and plain, under a gable.

A group of more than 30 notes is parted where its links are thinnest, into a quarter of buildings with footpaths between them.

![Every building a group of notes can raise: a lone note is a figure in the street, two linked notes a small house, and from there Romanesque, Gothic and Baroque buildings in three sizes each](docs/images/graph-grades.png)

Press `Enter` on a building to go inside.
Each note becomes part of its front: the most linked note is the doorway, a note with two links or more a window, and a note at the end of a path a statue in a niche.
The chosen note's links and backlinks are listed beside it.

| A chain of chapters, built Gothic | Recipes round one note, built Baroque |
| --- | --- |
| ![A tall Gothic building whose windows are the chapters of a novel, the middle chapter as its doorway](docs/images/graph-gothic.png) | ![A wide Baroque building under a dome, each recipe a statue in a niche and the note that lists them the doorway](docs/images/graph-baroque.png) |

With the themes of Japan (`midnight-tokyo`, `mount-fuji`, `yozakura` and `kiyomizu`), the town is built in Japanese style architecture instead.
The same links raise the same shapes:

- **Castle**: links that run on in a chain build it in tiers on a stone base, each tier under eaves that turn up at the ends.
- **Hall**: links gathered round one note build it wide under a great roof, with a curved gable over the middle.
- **House**: anything in between builds it under one long, low roof.

Inside, the most linked note is the gate, a note with two links or more a lattice window or a window, and a note at the end of a path a paper lantern.
A note alone stands as a pillar on its foundation stone.

Press `u` on the Graph to build the town the other way with any theme: it goes from the theme's own to European, to Japanese, to each of your own uis, and back.
The choice is saved in the vault, and `--ui european`, `--ui japanese`, `--ui theme` or the name of a ui of your own sets one for a single session.
Each way of building is a ui, a Rust file from [yozakura-gallery's `ui/`](https://github.com/tunapeanuts/yozakura-gallery/tree/main/ui), as each theme is a file from its `themes/`, and you can add uis of your own as well: see [Your own uis](#your-own-uis).

## Install

You need Rust 1.88 or newer and a terminal with 24-bit colour.
The scenes are drawn partly in Braille dots, so the terminal font should include Braille patterns, as most monospace fonts do.
notrium works in a terminal of 43 × 14 cells or more, and shows the full scenes from 60 × 20.

```bash
cargo install --locked --git https://github.com/tunapeanuts/notrium
```

To build from a checkout instead:

```bash
git clone https://github.com/tunapeanuts/notrium
cd notrium
cargo install --locked --path .
```

Either way, `cargo install` builds an optimised binary into `~/.cargo/bin`, which should be on your `PATH`.

## Usage

```bash
notrium ~/notes                   # open a folder of notes; it is created if missing
notrium ~/notes --theme venice    # start in one of the themes above
notrium ~/notes --ui japanese     # build the Graph's town in Japanese style architecture
notrium ~/notes --no-motion       # no animation
```

notrium has three screens, Home, Editor and Graph, shown as tabs along the top.
`?` shows the keys for the screen you are on.
On Home, `f` opens a full-screen view of the landscape with the theme's ambient motion. Press `f` or `Esc` to return, or `t` to switch themes while viewing.

| Where | Keys |
| --- | --- |
| Home | `j` `k` move, `h` `l` or `Tab` switch between folders and notes, `Enter` open, `n` new note, `d` delete the note (asks first), `/` search, `r` the last note you edited, `c` show the folder as a calendar, `g` Graph, `t` theme, `q` quit |
| Editor, normal mode | `i` `a` `I` `A` `o` `O` start writing, `h` `j` `k` `l` `w` `b` `e` `0` `^` `$` `gg` `G` move, `x` `dd` `D` `C` `J` edit, `v` select, `u` undo, `yy` copy the line, `yc` copy a code block, `Tab` the tree of folders and notes |
| Editor, any mode | `Esc` normal mode, `Ctrl+A` `Ctrl+E` start and end of the line, `Ctrl+S` save, `Ctrl+P` preview, `Ctrl+O` Home, `Ctrl+G` Graph, `Ctrl+B` back to this note's building, `Ctrl+N` new note |
| Editor commands | `:w` save, `:q` Home, `:wq` save and quit, `:delete` delete the note, `:graph` Graph, `:b` this note's building, `:table 3x4` an empty table, `:backup` Git backups |
| Graph | `h` `j` `k` `l` or the arrows choose, `H` `J` `K` `L` buildings only, `Tab` next building, `Enter` go into a building or open a note, `Esc` back out, `u` the town's ui |
| Tree of notes | `j` `k` choose, `Enter` open a note or fold and unfold a folder, `h` `l` fold and unfold (`h` also goes up to the folder), `Tab` or `Esc` close |
| Calendar | `h` `l` day, `j` `k` week, `[` `]` month, `T` today, `Enter` open or create the day's note, `c` back to the note list |

On Home and Graph, `1`, `2` and `3` switch tabs, and `2` returns to the note you were writing with the cursor where you left it.
Copying uses `clip.exe` on WSL, `pbcopy` on macOS and `wl-copy`, `xclip` or `xsel` on Linux, and is also sent to the terminal as an OSC 52 sequence.

### Default vault

On first launch, notrium creates `~/.config/notrium/config.toml` if it is missing.
It uses `$XDG_CONFIG_HOME/notrium/config.toml` if that variable is set, and `%APPDATA%\notrium\config.toml` on Windows.
To open a vault with just `notrium`, set `default_vault` at the top of this file, before any key tables:

```toml
default_vault = "~/notes"
```

Absolute paths and paths starting with `~/` are supported. Relative paths are resolved from the directory containing `config.toml`.
Passing a vault directory on the command line overrides this setting for that session.

### Your own keys

The editor's keys can also be changed in this config file, which is shared by every vault.
Each table binds keys to actions, and a key you do not mention keeps its standard action.

```toml
default_vault = "~/defalt_vault_path"   # default path when opening

[keys.insert]            # while writing
"C-a" = "first_nonblank"
"C-f" = "move_right"

[keys.normal]
"H" = "first_nonblank"
"L" = "line_end"
"g e" = "last_line"      # keys pressed one after another, with spaces between
"x" = "none"             # take a standard key away

[keys.global]            # Ctrl and Alt keys that work in every mode
"C-w" = "save"
```

Keys are written as `a`, `A`, `$`, `C-a` (Ctrl), `A-x` (Alt), `S-Tab` (Shift), `Esc`, `Enter`, `Tab`, `Space`, `Backspace`, `Delete`, `Left`, `Right`, `Up`, `Down`, `Home`, `End`, `PageUp`, `PageDown`, or `F1` to `F12`.
`[keys.visual]` binds keys for visual mode, which also moves with the keys of normal mode.
A key in insert mode has to work on its own, so a pair such as `j k` cannot leave insert mode.
Home, Graph and the tree of notes keep their own keys.
If something in the file cannot be used, the status line says what when notrium starts, and that key stays as it was.
`?` shows the keys as they are set.

| Where | Actions |
| --- | --- |
| Any mode | `move_left` `move_right` `move_up` `move_down` `line_start` `first_nonblank` `line_end` `word_forward` `word_backward` `word_end` `first_line` `last_line` `search_next` `search_previous` `normal_mode`, and `save` `home` `graph` `building` `toggle_preview` `new_note` `delete_note` `files` `help` `search` |
| Normal mode | `insert` `append` `append_line_end` `insert_line_start` `open_below` `open_above` `delete_char` `delete_line` `delete_to_line_end` `change_to_line_end` `join_lines` `undo` `copy_line` `copy_code_block` `command_line` `find` `visual` |
| Visual mode | `delete_selection` `copy_selection` `visual` |
| Insert mode | `backspace` `delete_char` `newline` `break_line` `indent` `outdent` |

`search` opens the search of every note, as `/` does.
`find`, which has no key of its own, works like Vim's `/`, with case ignored as in the search: type a word and the cursor goes to it in this note, `n` and `N` go on to the next, and the search lists the notes that contain it.

### Your own themes

A theme of your own is one Rust file in the `themes` folder beside `config.toml` (`~/.config/notrium/themes/`).
When notrium starts, it builds each file there with your Rust toolchain and loads it, and `t` and `Ctrl+T` come to it after the themes above.
The first build can take a minute, and needs the network to fetch Ratatui and yozakura-gallery; after that, a file is built again only when it changes, and then with yozakura-gallery's latest if the network is there.
The file's name without `.rs` is the theme's name, which `--theme` also takes.
If a file does not build, the status line says so and names a log of the compiler's errors.

The themes in [yozakura-gallery](https://github.com/tunapeanuts/yozakura-gallery) are files of this kind, and notrium takes them by name:

```bash
notrium --add-theme              # list the gallery's themes
notrium --add-theme moonlit-bay  # put moonlit-bay in the themes folder, and build it
```

Taking a theme again takes the gallery's latest; a different file of the same name that was there is kept as `NAME.rs.old`.
yozakura-gallery also has an app to search and watch its themes.

To write one, start from [docs/themes/moonlit-bay.rs](docs/themes/moonlit-bay.rs); [docs/themes.md](docs/themes.md) says what a theme file can contain.
A theme is a program and runs with notrium's rights, as a Vim plugin does, so add only themes you trust.

### Your own uis

A ui of your own, the look of the Graph's town, is one Rust file in the `ui` folder beside `config.toml` (`~/.config/notrium/ui/`).
notrium builds and loads it as it does a theme of your own, and `u` on the Graph comes to it after European and Japanese.
The file's name without `.rs` is the ui's name, which `--ui` also takes, and a theme's `ARCHITECTURE` can name it too.
If a file does not build, the status line says so and names a log of the compiler's errors; if the ui panics while it draws, the status line says where, and the town is drawn European.
`notrium --add-ui` lists the uis in yozakura-gallery, and `notrium --add-ui NAME` takes one, as `--add-theme` takes a theme.

To write one, start from [`european.rs`](https://github.com/tunapeanuts/yozakura-gallery/blob/main/ui/european.rs) or [`japanese.rs`](https://github.com/tunapeanuts/yozakura-gallery/blob/main/ui/japanese.rs) in yozakura-gallery; [Making a ui](https://github.com/tunapeanuts/yozakura-gallery/blob/main/docs/making-ui.md) there says what a ui file holds.
A ui is a program too, so add only uis you trust.

### Obsidian vaults

An Obsidian vault opens directly: pass its folder, and notrium edits its Markdown files in place.
To try notrium on a copy instead, import the vault into a folder that does not exist yet:

```bash
notrium --import "$HOME/Documents/Obsidian Vault" "$HOME/notes"
notrium "$HOME/notes"
```

The import copies the Markdown, attachments and `.obsidian` settings unchanged, then checks that the copy reads back.
It stops if the source contains symbolic links or special files.
notrium itself does not use the `.obsidian` settings or show attachments, and it leaves links and embeds in the Markdown as written.

### Git backups

In the editor's normal mode, `:backup on` starts backing up the vault with Git.
If the vault is already a Git repository its history is kept; otherwise notrium creates one at the vault's root and commits a first snapshot.
The repository has to start at the vault's own folder, so a vault inside another repository cannot be backed up.
After that it commits the Markdown you saved two minutes after you stop writing, and again when you quit.
It commits only the notes it saved, leaves anything else you have staged alone, and never pushes.

| Command | Does |
| --- | --- |
| `:backup on`, `:backup off` | start or stop backups |
| `:backup now` | commit now |
| `:backup status` | show the state of backups |
| `:backup interval 5m` | wait 5 minutes instead; `s`, `m` and `h` work, from 10 seconds to 24 hours |

### What notrium writes in the vault

Besides your notes, notrium keeps a `.notrium/` folder in the vault, with the theme, the Graph's ui if you chose one, which folders show as calendars, the backup settings, and the saves still waiting for a backup commit.
Delete it to return to the defaults.

## Limits

- Files changed by another program while notrium is open are not reloaded.
- The Vim emulation covers the common commands, not all of Vim.
- Images are not shown.
- Math is drawn with terminal characters, so complex formulas are simplified.
- Math letters such as 𝑥 and ℝ need a font that has them; most terminals fall back to one.
- Of Mermaid's diagrams, Gantt charts, mind maps and the other kinds are shown as code. Subgraphs are drawn as their boxes, without a frame round them.

## Contributing

See [CONTRIBUTING.md](CONTRIBUTING.md) for the checks to run before a pull request, and [the architecture and performance notes](docs/architecture.md) (in Japanese) for how the code is laid out.

## License

Licensed under either of

- [Apache License, Version 2.0](LICENSE-APACHE)
- [MIT license](LICENSE-MIT)

at your option.

Unless you explicitly state otherwise, any contribution intentionally submitted for inclusion in the work by you, as defined in the Apache-2.0 license, shall be dual licensed as above, without any additional terms or conditions.
