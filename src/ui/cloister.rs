//! The Graph screen: the vault as a town. It opens on the town plan, every
//! building a miniature on its plot with roads to the buildings its notes
//! link into (see `plan`); choosing one and entering shows it close up, a
//! front in which every note is a piece of architecture, chosen by its
//! links: the most linked note of a building is its portal, notes that link
//! onward are windows, a note at the end of a path is a statue in a niche,
//! and a note with no links stands as a column. A building is Baroque when
//! its notes gather round a hub, Gothic when they run in chains, Romanesque
//! otherwise. These are the European names: the town is drawn, and its
//! buildings and pieces named, by the ui the vault or its theme chooses
//! (see `graph_ui`), and in Japanese style architecture a building is a
//! hall, a castle or a house, with a gate, lattice windows and lanterns.
//! The chosen note is gilded and the notes it links with are lit; beside
//! the town, the chosen building or note in detail.

use std::collections::{HashMap, HashSet};

use ratatui::{
    Frame,
    layout::{Constraint, Layout, Rect},
    style::{Color, Style, Stylize},
    text::{Line, Span},
    widgets::{Block, Paragraph, Widget, Wrap},
};
use unicode_width::UnicodeWidthStr;
use yozakura_gallery::{
    Braille as Dots,
    town::{BAY, CROWN, Ink, Piece},
};

use super::{Scene, chips, facade::Facade, mark_line, plan, spaced, truncate};
use crate::{
    App, BACK_MS, ENTER_MS, SELECT_MS,
    graph::{self, Ornament, Style as Manner, Town},
    graph_ui::{self, Front, Ui},
    theme::{
        GOLD, GRANITE, IVORY, MORTAR, NAVE, SEA, SHADOW, SLATE, TAWNY, ease_in_out, ease_out_cubic,
        mix,
    },
    vault::Note,
};

/// Rows a storey takes.
const STOREY_ROWS: i32 = BAY / 4;
/// Rows above the top storey for a building's crown.
const CROWN_ROWS: i32 = CROWN / 4;

pub fn draw(frame: &mut Frame, area: Rect, app: &App, scene: &Scene) -> usize {
    let front = Facade::new(area);
    let detail = area.width >= 92;
    let [field, column, chamber] = front.bays.layout(&Layout::horizontal([
        Constraint::Min(30),
        Constraint::Length(u16::from(detail)),
        Constraint::Length(if detail { 33 } else { 0 }),
    ]));
    frame.render_widget(Block::new().style(Style::new().bg(NAVE)), field);
    let columns: &[u16] = if detail { &[column.x] } else { &[] };
    let buf = frame.buffer_mut();
    front.build(buf, columns, None);
    let inner = front.inner(field, 1);
    let rows = i32::from(inner.height);
    let storeys = ((rows - 2 - CROWN_ROWS) / STOREY_ROWS).max(1) as usize;
    let notes = app.vault.notes.len();
    if notes == 0 {
        front.name(buf, field, "Graph");
        frame.render_widget(
            Paragraph::new(vec![
                mark_line(app.view.theme),
                Line::default(),
                Line::from("No notes yet: nothing to build with.".fg(GRANITE)),
                Line::from(chips(&[("n", "make the first note")])),
            ])
            .centered(),
            inner.centered_vertically(Constraint::Length(4)),
        );
        return storeys;
    }
    let town = app.town_for(storeys);
    let ui = app.graph_ui();
    let names = names(app, &town);
    let selected = app.view.selected.min(notes - 1);
    let chosen = town.places[selected].building;
    let moving = app.view.anim.prev_selected != app.view.selected;
    let glide = if moving {
        ease_out_cubic(app.progress(app.view.anim.select_at, SELECT_MS))
    } else {
        1.0
    };
    // How far in the camera is, from the plan (0) to the chosen building's
    // front (1). Going in, it first closes in on the building on the plan,
    // its miniature growing to the size of its front while the town sinks
    // into the dark; then the front itself comes up out of the dark. Coming
    // out runs the same way back.
    let depth = if app.view.in_building {
        app.progress(app.view.anim.enter_at, ENTER_MS)
    } else {
        1.0 - app.progress(app.view.anim.leave_at, ENTER_MS)
    };
    // The page of a note opened from here going back into its place.
    let returning = app.progress(app.view.anim.back_at, BACK_MS);
    let front_at = {
        let width = town.buildings[chosen]
            .width
            .min(i32::from(inner.width) - 4)
            .max(1);
        let left = (i32::from(inner.width) - width) / 2;
        Rect::new(
            inner.x + left as u16,
            inner.y + 1,
            width as u16,
            inner.height.saturating_sub(3).max(1),
        )
    };
    let gold = mix(mix(GRANITE, IVORY, 0.8), GOLD, glide);
    if depth >= CLOSING {
        let mut cut = vec![
            Span::styled("G R A P H", Style::new().fg(mix(GRANITE, NAVE, 0.2))),
            Span::styled("  ›  ", Style::new().fg(MORTAR)),
            Span::styled(
                names[chosen].clone(),
                Style::new().fg(mix(GRANITE, IVORY, 0.6)).bold(),
            ),
        ];
        if usize::from(field.width) < Line::from(cut.clone()).width() + 4 {
            cut.drain(..2);
        }
        front.title(frame.buffer_mut(), field, cut);
        let piece = draw_building(frame, inner, app, scene, &town, glide);
        if returning < 1.0 {
            sink(
                frame.buffer_mut(),
                inner,
                0.7 * (1.0 - ease_out_cubic(returning)),
            );
            page_home(frame.buffer_mut(), inner, piece, app, returning);
        }
        if depth < 1.0 {
            let t = (depth - CLOSING) / (1.0 - CLOSING);
            sink(frame.buffer_mut(), inner, 1.0 - ease_out_cubic(t));
            let fading = mix(gold, NAVE, ease_out_cubic(t));
            let building = &town.buildings[chosen];
            plan::approach(
                frame,
                inner,
                (building, ui),
                (front_at, front_at),
                1.0,
                fading,
            );
        }
        if field.width >= 50 {
            front.foot(
                frame.buffer_mut(),
                field,
                building_legend(&town, ui, chosen, field.width),
            );
        }
    } else {
        front.name(frame.buffer_mut(), field, "Graph");
        let from = (moving && app.view.anim.prev_selected < notes)
            .then(|| town.places[app.view.anim.prev_selected].building)
            .filter(|&from| from != chosen);
        let spot = plan::draw(frame, inner, (&town, ui), &names, chosen, from, glide);
        if returning < 1.0 {
            sink(
                frame.buffer_mut(),
                inner,
                0.7 * (1.0 - ease_out_cubic(returning)),
            );
            page_home(frame.buffer_mut(), inner, spot, app, returning);
        }
        if depth > 0.0 {
            let t = ease_in_out(depth / CLOSING);
            sink(frame.buffer_mut(), inner, 0.9 * t);
            let building = &town.buildings[chosen];
            plan::approach(frame, inner, (building, ui), (spot, front_at), t, gold);
        }
        if field.width >= 50 {
            front.foot(frame.buffer_mut(), field, plan_legend(&town, field.width));
        }
    }
    if detail {
        if app.view.in_building {
            front.name(frame.buffer_mut(), chamber, "Details");
            draw_chamber(frame, front.inner(chamber, 2), app, &town, &names);
        } else {
            front.name(frame.buffer_mut(), chamber, "Building");
            draw_survey(frame, front.inner(chamber, 2), app, &town, &names);
        }
    }
    storeys
}

/// The share of going into a building spent closing in on it on the plan.
const CLOSING: f32 = 0.55;

/// The page of the note being written going back into its place `to`:
/// shrinking from the whole of `area`, its words still on it, `t` of the
/// way there.
fn page_home(buf: &mut ratatui::buffer::Buffer, area: Rect, to: Rect, app: &App, t: f32) {
    let e = ease_in_out(t);
    let lerp = |a: u16, b: u16| (f32::from(a) + (f32::from(b) - f32::from(a)) * e).round() as u16;
    let (left, top) = (lerp(area.x, to.x), lerp(area.y, to.y));
    let right = lerp(area.right(), to.right()).max(left + 1);
    let bottom = lerp(area.bottom(), to.bottom()).max(top + 1);
    let page = Rect::new(left, top, right - left, bottom - top).intersection(area);
    if page.is_empty() {
        return;
    }
    let paper = mix(NAVE, MORTAR, 0.2 * (1.0 - e));
    let edge = Style::new()
        .fg(mix(mix(GRANITE, IVORY, 0.7), GOLD, e))
        .bg(paper);
    let (x0, y0, x1, y1) = (page.left(), page.top(), page.right() - 1, page.bottom() - 1);
    for y in y0..=y1 {
        for x in x0..=x1 {
            let symbol = match (x, y) {
                _ if x0 == x1 || y0 == y1 => "◆",
                (x, y) if x == x0 && y == y0 => "┌",
                (x, y) if x == x1 && y == y0 => "┐",
                (x, y) if x == x0 && y == y1 => "└",
                (x, y) if x == x1 && y == y1 => "┘",
                (_, y) if y == y0 || y == y1 => "─",
                (x, _) if x == x0 || x == x1 => "│",
                _ => " ",
            };
            buf[(x, y)].set_symbol(symbol).set_style(edge);
        }
    }
    // The title, then the words as far as they fit, fading as it shrinks.
    let room = usize::from(page.width.saturating_sub(4));
    if page.height < 3 || room == 0 {
        return;
    }
    let title = Style::new().fg(mix(GOLD, NAVE, e * 0.6)).bg(paper).bold();
    let words = Style::new()
        .fg(mix(mix(GRANITE, IVORY, 0.5), NAVE, e * 0.8))
        .bg(paper);
    let note = &app.vault.notes[app.view.writing.min(app.vault.notes.len() - 1)];
    let lines = std::iter::once((note.title.as_str(), title))
        .chain(std::iter::once(("", words)))
        .chain(app.editor.lines.iter().map(|line| (line.as_str(), words)));
    for (row, (line, style)) in (y0 + 1..y1).zip(lines) {
        buf.set_stringn(x0 + 2, row, line.replace('\t', "    "), room, style);
    }
}

/// Sinks everything drawn in `area` toward the dark of the ground by `by`.
fn sink(buf: &mut ratatui::buffer::Buffer, area: Rect, by: f32) {
    for y in area.top()..area.bottom() {
        for x in area.left()..area.right() {
            let cell = &mut buf[(x, y)];
            let fg = cell.fg;
            cell.set_fg(mix(fg, NAVE, by));
        }
    }
}

/// What each building is called: a building after its hub, an annex after
/// the building it stands beside, a figure after its note.
fn names(app: &App, town: &Town) -> Vec<String> {
    let mut annexes: HashMap<usize, usize> = HashMap::new();
    town.buildings
        .iter()
        .map(|building| {
            if building.style.is_none() {
                app.vault.notes[building.hub].title.clone()
            } else if let Some(main) = building.annex_of {
                let count = annexes.entry(main).or_default();
                *count += 1;
                let title = &app.vault.notes[town.buildings[main].hub].title;
                if *count > 1 {
                    format!("{title} annex {count}")
                } else {
                    format!("{title} annex")
                }
            } else {
                app.vault.notes[building.hub].title.clone()
            }
        })
        .collect()
}

/// What the plan shows, and what the town holds.
fn plan_legend(town: &Town, width: u16) -> Vec<Span<'static>> {
    let quiet = Style::new().fg(GRANITE);
    let mut spans = vec![
        Span::styled("■", Style::new().fg(GOLD)),
        Span::styled(" chosen  ", quiet),
        Span::styled("─", Style::new().fg(IVORY)),
        Span::styled(" its roads", quiet),
    ];
    if width < 80 {
        return spans;
    }
    let figures = town
        .buildings
        .iter()
        .filter(|building| building.style.is_none())
        .count();
    let buildings = town.buildings.len() - figures;
    let plural = |count: usize, one: &str, many: &str| {
        format!("{count} {}", if count == 1 { one } else { many })
    };
    let mut counts = vec![plural(buildings, "building", "buildings")];
    if figures > 0 {
        counts.push(plural(figures, "note alone", "notes alone"));
    }
    counts.push(plural(town.roads.len(), "road", "roads"));
    spans.push(Span::styled(format!("   {}", counts.join(" · ")), quiet));
    spans
}

/// What the colours mean, and what the building is.
fn building_legend(town: &Town, ui: &Ui, chosen: usize, width: u16) -> Vec<Span<'static>> {
    let quiet = Style::new().fg(GRANITE);
    let mut spans = vec![
        Span::styled("■", Style::new().fg(GOLD)),
        Span::styled(" chosen  ", quiet),
        Span::styled("■", Style::new().fg(IVORY)),
        Span::styled(" linked", quiet),
    ];
    if width < 80 {
        return spans;
    }
    let building = &town.buildings[chosen];
    let count = building.notes.len();
    let kind = match building.style {
        Some(manner) => format!(
            "{} · {count} note{}",
            ui.kind_name(manner),
            if count == 1 { "" } else { "s" }
        ),
        None => "A note alone".to_string(),
    };
    spans.push(Span::styled(format!("   {kind}   "), quiet));
    spans.push(Span::styled(
        "Esc",
        Style::new().fg(mix(GRANITE, IVORY, 0.5)),
    ));
    spans.push(Span::styled(" town plan", quiet));
    spans
}

/// The chosen note's building close up, its ground two rows from the bottom
/// of `inner`, the chosen note's name beneath it; the camera keeps the
/// chosen note in view, gliding (as `glide` runs to 1) when the choice
/// moves within the building. Returns where the chosen piece stands.
fn draw_building(
    frame: &mut Frame,
    inner: Rect,
    app: &App,
    scene: &Scene,
    town: &Town,
    glide: f32,
) -> Rect {
    let notes = app.vault.notes.len();
    let rows = i32::from(inner.height);
    let selected = app.view.selected.min(notes - 1);
    let chosen = town.places[selected].building;
    let building = &town.buildings[chosen];
    let linked: HashSet<usize> = scene
        .links
        .iter()
        .filter_map(|&(from, to)| match (from == selected, to == selected) {
            (true, false) => Some(to),
            (false, true) => Some(from),
            _ => None,
        })
        .collect();
    let moving = app.view.anim.prev_selected != app.view.selected;
    let gilding = glide;

    // The camera: the whole front centred when it fits, otherwise the
    // chosen note in the middle, gliding from where the last choice was.
    let view = i32::from(inner.width);
    let camera = |note: usize| -> f64 {
        if building.width + 4 <= view {
            f64::from((view - building.width) / 2)
        } else {
            let (x, _) = town.spot(note);
            f64::from((view / 2 - x).clamp(view - building.width - 2, 2))
        }
    };
    let from = if moving
        && app.view.anim.prev_selected < notes
        && town.places[app.view.anim.prev_selected].building == chosen
    {
        camera(app.view.anim.prev_selected)
    } else {
        camera(selected)
    };
    let offset = (from + (camera(selected) - from) * f64::from(glide)).round() as i32;

    let ground = rows - 2;
    let mut canvas = Dots::new(inner.width, inner.height);
    canvas.line(
        (0, 4 * ground),
        (2 * view - 1, 4 * ground),
        mix(MORTAR, NAVE, 0.2),
    );
    let color_of = |note: usize| {
        if note == selected {
            mix(mix(GRANITE, IVORY, 0.8), GOLD, gilding)
        } else if linked.contains(&note) {
            IVORY
        } else {
            mix(GRANITE, IVORY, 0.2)
        }
    };
    let ui = app.graph_ui();
    let drawn = (&mut canvas, (inner.width, inner.height));
    let origin = (2 * offset, 4 * ground - 1);
    match building.style {
        None => {
            let notes: Vec<(usize, usize, Color)> = building
                .notes
                .iter()
                .enumerate()
                .map(|(i, &note)| (i, note, color_of(note)))
                .collect();
            ui.draw(drawn, origin, Front::Alone(&notes));
        }
        Some(manner) => {
            let standing: HashMap<(usize, usize), usize> = building
                .notes
                .iter()
                .map(|&note| {
                    let place = town.places[note];
                    ((place.bay, place.storey), note)
                })
                .collect();
            let pieces: Vec<((usize, usize), Option<Piece>)> = building
                .heights
                .iter()
                .enumerate()
                .flat_map(|(bay, &height)| (0..height).map(move |storey| (bay, storey)))
                .map(|at| {
                    let piece = standing.get(&at).map(|&note| Piece {
                        part: graph_ui::part(town.places[note].ornament),
                        color: color_of(note),
                        depth: if note == selected {
                            mix(SHADOW, GOLD, 0.12 * gilding)
                        } else {
                            SHADOW
                        },
                    });
                    (at, piece)
                })
                .collect();
            let front = Front::Building {
                kind: graph_ui::kind(manner),
                heights: &building.heights,
                ink: Ink {
                    frame: mix(MORTAR, TAWNY, 0.6),
                    faint: mix(MORTAR, NAVE, 0.3),
                },
                pieces: &pieces,
            };
            ui.draw(drawn, origin, front);
        }
    }
    canvas.render(inner, frame.buffer_mut());

    // The chosen note's name, beneath its piece.
    let buf = frame.buffer_mut();
    let label_row = inner.y + (ground + 1) as u16;
    let (x, _) = town.spot(selected);
    let text = truncate(
        &format!("◆ {}", app.vault.notes[selected].title),
        usize::from(inner.width),
    );
    let width = text.width() as i32;
    let left = (offset + x - width / 2).clamp(0, (view - width).max(0));
    buf.set_string(
        inner.x + left as u16,
        label_row,
        text,
        Style::new().fg(GOLD).bold(),
    );

    // What the pieces mean, faintly, when the building leaves the top free.
    let tallest = building.heights.iter().copied().max().unwrap_or(1) as i32;
    if ground - tallest * STOREY_ROWS - CROWN_ROWS >= 1 {
        let style = Style::new().fg(mix(MORTAR, GRANITE, 0.5));
        let piece = |ornament| ui.part_name(ornament).to_lowercase();
        let short = format!(
            "{} = most linked · {} = 2+ links · {} = 1 link · {} = none",
            piece(Ornament::Portal),
            piece(Ornament::Window),
            piece(Ornament::Statue),
            piece(Ornament::Column),
        );
        let long = format!(
            "{short}   ·   round a hub: {} · in chains: {}",
            ui.kind_name(Manner::Baroque),
            ui.kind_name(Manner::Gothic),
        );
        for caption in [long, short] {
            if caption.width() + 2 <= usize::from(inner.width) {
                buf.set_string(inner.x + 1, inner.y, caption, style);
                break;
            }
        }
    }

    // Where the chosen piece stands, within its bay and storey.
    let storey = town.places[selected].storey as i32;
    let (x0, y0) = (
        offset + x - graph::BAY / 2 + 1,
        ground - (storey + 1) * STOREY_ROWS,
    );
    let (x0, y0) = (x0.clamp(0, view - 1), y0.clamp(0, rows - 1));
    let x1 = (x0 + graph::BAY - 2).min(view);
    let y1 = (y0 + STOREY_ROWS).min(rows);
    Rect::new(
        inner.x + x0 as u16,
        inner.y + y0 as u16,
        (x1 - x0).max(1) as u16,
        (y1 - y0).max(1) as u16,
    )
}

/// The chosen building: what it is, where its roads lead, and its notes.
fn draw_survey(frame: &mut Frame, inner: Rect, app: &App, town: &Town, names: &[String]) {
    let notes = app.vault.notes.len();
    let selected = app.view.selected.min(notes - 1);
    let chosen = town.places[selected].building;
    let building = &town.buildings[chosen];
    let width = usize::from(inner.width);
    let quiet = Style::new().fg(GRANITE);
    let count = building.notes.len();
    let plural = if count == 1 { "" } else { "s" };
    let (kind, what) = match building.style {
        Some(manner) => (
            app.graph_ui().kind_name(manner),
            format!(" · {count} note{plural}"),
        ),
        None => {
            let folder = building.quarter.as_deref().unwrap_or("Unfiled");
            ("Alone", format!(" · no links · in {folder}"))
        }
    };
    let mut lines = vec![
        Line::from(Span::styled(
            truncate(&names[chosen], width),
            Style::new().fg(IVORY).bold(),
        )),
        Line::from(vec![
            Span::styled(kind, Style::new().fg(TAWNY)),
            Span::styled(truncate(&what, width.saturating_sub(kind.width())), quiet),
        ]),
    ];
    if let Some(main) = building.annex_of {
        lines.push(Line::from(Span::styled(
            truncate(
                &format!("beside {}: no room left there", names[main]),
                width,
            ),
            quiet,
        )));
    }
    if building.style.is_none() {
        lines.extend([
            Line::default(),
            Line::from(Span::styled(
                "↵ opens it. A link to or from another note builds it into the town.",
                quiet.italic(),
            )),
        ]);
        if let Some(excerpt) = excerpt(&app.vault.notes[selected]) {
            lines.extend([
                Line::default(),
                heading("Opening"),
                Line::from(Span::styled(
                    excerpt,
                    Style::new().fg(mix(GRANITE, IVORY, 0.5)).italic(),
                )),
            ]);
        }
        frame.render_widget(Paragraph::new(lines).wrap(Wrap { trim: true }), inner);
        return;
    }
    lines.extend([Line::default(), heading("Roads")]);
    let roads = town.roads_from(chosen);
    if roads.is_empty() {
        lines.push(Line::from(Span::styled(
            "  none: links stay inside",
            quiet.italic(),
        )));
    }
    for &(other, links) in roads.iter().take(8) {
        let tail = format!(" {links}");
        lines.push(Line::from(vec![
            Span::styled("  ─ ", Style::new().fg(SLATE)),
            Span::styled(
                truncate(&names[other], width.saturating_sub(5 + tail.width())),
                Style::new().fg(mix(GRANITE, IVORY, 0.7)),
            ),
            Span::styled(tail, Style::new().fg(MORTAR)),
        ]));
    }
    if roads.len() > 8 {
        lines.push(Line::from(Span::styled(
            format!("  … {} more", roads.len() - 8),
            quiet,
        )));
    }
    lines.extend([Line::default(), heading("Notes")]);
    for &note in &building.notes {
        let (mark, style) = if note == selected {
            ("◆ ", Style::new().fg(GOLD).bold())
        } else {
            ("· ", Style::new().fg(mix(GRANITE, IVORY, 0.45)))
        };
        lines.push(Line::from(vec![
            Span::styled(format!("  {mark}"), style),
            Span::styled(
                truncate(&app.vault.notes[note].title, width.saturating_sub(4)),
                style,
            ),
        ]));
    }
    frame.render_widget(Paragraph::new(lines), inner);
}

/// Details of the selected note: links out, links in, and how it begins.
fn draw_chamber(frame: &mut Frame, inner: Rect, app: &App, town: &Town, names: &[String]) {
    let Some(note) = app.vault.notes.get(app.view.selected) else {
        return;
    };
    let lookup = app.graph_lookup();
    let backlinks = lookup.incoming(app.view.selected);
    let width = usize::from(inner.width);
    let mut lines = vec![
        Line::from(Span::styled(
            note.title.clone(),
            Style::new().fg(IVORY).bold(),
        )),
        Line::from(Span::styled(
            truncate(&note.path.display().to_string(), width),
            Style::new().fg(GRANITE),
        )),
        Line::default(),
        Line::from(vec![
            Span::styled(format!("{}", note.words()), Style::new().fg(IVORY).bold()),
            Span::styled(" words  ", Style::new().fg(GRANITE)),
            Span::styled(format!("↗ {}", note.links.len()), Style::new().fg(SLATE)),
            Span::styled("  ", Style::new()),
            Span::styled(format!("↙ {}", backlinks.len()), Style::new().fg(SEA)),
        ]),
    ];
    // What the note is in the town.
    if let Some(place) = town.places.get(app.view.selected) {
        let building = &town.buildings[place.building];
        let role = match building.style {
            Some(_) => format!(" in {}", names[place.building]),
            None => " · alone; a link builds it in".to_string(),
        };
        let name = app.graph_ui().part_name(place.ornament);
        lines.push(Line::from(vec![
            Span::styled(name, Style::new().fg(TAWNY)),
            Span::styled(
                truncate(&role, width.saturating_sub(name.width())),
                Style::new().fg(GRANITE),
            ),
        ]));
    }
    lines.extend([Line::default(), heading("Outgoing")]);
    if note.links.is_empty() {
        lines.push(Line::from("  none yet".fg(GRANITE).italic()));
    }
    for link in &note.links {
        let found = lookup.resolves(link);
        lines.push(Line::from(vec![
            Span::styled("  → ", Style::new().fg(if found { SLATE } else { MORTAR })),
            Span::styled(
                truncate(link, width.saturating_sub(6)),
                Style::new().fg(if found { IVORY } else { GRANITE }),
            ),
            Span::styled(if found { "" } else { " ?" }, Style::new().fg(GRANITE)),
        ]));
    }
    lines.push(Line::default());
    lines.push(heading("Backlinks"));
    if backlinks.is_empty() {
        lines.push(Line::from("  none yet".fg(GRANITE).italic()));
    }
    for &index in backlinks {
        let source = &app.vault.notes[index];
        lines.push(Line::from(vec![
            Span::styled("  ← ", Style::new().fg(SEA)),
            Span::styled(
                truncate(&source.title, width.saturating_sub(6)),
                Style::new().fg(IVORY),
            ),
        ]));
    }
    if let Some(excerpt) = excerpt(note) {
        lines.push(Line::default());
        lines.push(heading("Opening"));
        lines.push(Line::from(Span::styled(
            excerpt,
            Style::new().fg(mix(GRANITE, IVORY, 0.5)).italic(),
        )));
    }
    frame.render_widget(Paragraph::new(lines).wrap(Wrap { trim: true }), inner);
}

/// Section names cut in spaced capitals, like the lettering over a door.
fn heading(text: &str) -> Line<'static> {
    Line::from(Span::styled(spaced(text), Style::new().fg(TAWNY)))
}

/// The first prose line of a note.
fn excerpt(note: &Note) -> Option<String> {
    note.excerpt.clone()
}
