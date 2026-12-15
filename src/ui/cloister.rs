//! The Graph screen: the vault as a street of buildings. Every note is a
//! piece of architecture, chosen by its links: the most linked note of a
//! group is its portal, notes that link onward are windows, a note at the
//! end of a path is a statue in a niche, and a note with no links stands
//! alone as a column. Linked notes stand together as one building, built
//! Baroque when they gather round a hub, Gothic when they run in chains,
//! Romanesque otherwise. The chosen note is gilded and the notes it links
//! with are lit; beside the street, its details.

use std::{
    collections::{HashMap, HashSet},
    rc::Rc,
};

use ratatui::{
    Frame,
    layout::{Constraint, Layout, Rect},
    style::{Style, Stylize},
    text::{Line, Span},
    widgets::{Block, Paragraph, Wrap},
};
use unicode_width::UnicodeWidthStr;

use super::{
    Scene,
    braille::Braille,
    chips,
    facade::Facade,
    mont_line,
    ornament::{self, CROWN_ROWS, Ink, Pen, Piece, SPAN},
    spaced, truncate,
};
use crate::{
    App, SELECT_MS,
    graph::{self, Style as Manner, Town},
    theme::{GOLD, GRANITE, IVORY, MORTAR, NAVE, SEA, SHADOW, SLATE, TAWNY, ease_out_cubic, mix},
    vault::Note,
};

/// Rows a storey takes.
const STOREY_ROWS: i32 = SPAN / 4;

pub fn draw(frame: &mut Frame, area: Rect, app: &App, scene: &Scene) {
    let front = Facade::new(area);
    let detail = area.width >= 92;
    let [plan, column, chamber] = front.bays.layout(&Layout::horizontal([
        Constraint::Min(30),
        Constraint::Length(u16::from(detail)),
        Constraint::Length(if detail { 33 } else { 0 }),
    ]));
    frame.render_widget(Block::new().style(Style::new().bg(NAVE)), plan);
    let columns: &[u16] = if detail { &[column.x] } else { &[] };
    let buf = frame.buffer_mut();
    front.build(buf, columns, None);
    front.name(buf, plan, "Graph");
    let town = draw_town(frame, front.inner(plan, 1), app, scene);
    if let Some(town) = &town
        && plan.width >= 50
    {
        front.foot(frame.buffer_mut(), plan, legend(town, plan.width));
    }
    if detail {
        front.name(frame.buffer_mut(), chamber, "Details");
        draw_chamber(frame, front.inner(chamber, 2), app, town.as_deref());
    }
}

/// What the colours mean, and what the street holds.
fn legend(town: &Town, width: u16) -> Vec<Span<'static>> {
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
    let mut counts: Vec<String> = [Manner::Baroque, Manner::Gothic, Manner::Romanesque]
        .into_iter()
        .filter_map(|manner| {
            let count = town
                .buildings
                .iter()
                .filter(|building| building.style == Some(manner))
                .count();
            (count > 0).then(|| format!("{count} {}", manner.name()))
        })
        .collect();
    if let Some(alone) = town
        .buildings
        .iter()
        .find(|building| building.style.is_none())
    {
        let count = alone.notes.len();
        counts.push(format!(
            "{count} column{}",
            if count == 1 { "" } else { "s" }
        ));
    }
    spans.push(Span::styled(format!("   {}", counts.join(" · ")), quiet));
    spans
}

/// The street, its ground two rows from the bottom of `inner`, the chosen
/// note's name beneath it; the camera keeps the chosen note in view, gliding
/// when the choice moves.
fn draw_town(frame: &mut Frame, inner: Rect, app: &App, scene: &Scene) -> Option<Rc<Town>> {
    let notes = app.vault.notes.len();
    if notes == 0 {
        frame.render_widget(
            Paragraph::new(vec![
                mont_line(),
                Line::default(),
                Line::from("No notes yet: nothing to build with.".fg(GRANITE)),
                Line::from(chips(&[("n", "make the first note")])),
            ])
            .centered(),
            inner.centered_vertically(Constraint::Length(4)),
        );
        return None;
    }
    let rows = i32::from(inner.height);
    let storeys = ((rows - 2 - CROWN_ROWS) / STOREY_ROWS).max(1) as usize;
    app.graph_storeys.set(storeys);
    let town = app.town_for(storeys);
    let selected = app.selected.min(notes - 1);
    let linked: HashSet<usize> = scene
        .links
        .iter()
        .filter_map(|&(from, to)| match (from == selected, to == selected) {
            (true, false) => Some(to),
            (false, true) => Some(from),
            _ => None,
        })
        .collect();
    let moving = app.anim.prev_selected != app.selected;
    let gilding = if moving {
        ease_out_cubic(app.progress(app.anim.select_at, SELECT_MS))
    } else {
        1.0
    };

    // The camera: the whole street centred when it fits, otherwise the
    // chosen note in the middle, gliding from where the last choice was.
    let view = i32::from(inner.width);
    let camera = |note: usize| -> f64 {
        if town.width + 4 <= view {
            f64::from((view - town.width) / 2)
        } else {
            let (x, _) = town.spot(note);
            f64::from((view / 2 - x).clamp(view - town.width - 2, 2))
        }
    };
    let from = if moving && app.anim.prev_selected < notes {
        camera(app.anim.prev_selected)
    } else {
        camera(selected)
    };
    let offset = (from + (camera(selected) - from) * f64::from(gilding)).round() as i32;

    let ground = rows - 2;
    let mut canvas = Braille::new(inner);
    canvas.line(
        (0, 4 * ground),
        (2 * view - 1, 4 * ground),
        mix(MORTAR, NAVE, 0.2),
    );
    let chosen = town.places[selected].building;
    let color_of = |note: usize, building: usize| {
        if note == selected {
            mix(mix(GRANITE, IVORY, 0.8), GOLD, gilding)
        } else if linked.contains(&note) {
            IVORY
        } else if building == chosen {
            mix(GRANITE, IVORY, 0.2)
        } else {
            mix(GRANITE, NAVE, 0.3)
        }
    };
    for (index, building) in town.buildings.iter().enumerate() {
        let left = offset + building.x;
        if left > view + 2 || left + building.width < -2 {
            continue;
        }
        let mut pen = Pen::new(&mut canvas, 2 * left, 4 * ground - 1);
        let Some(manner) = building.style else {
            for (i, &note) in building.notes.iter().enumerate() {
                ornament::column(&mut pen, i, note, color_of(note, index));
            }
            continue;
        };
        let ink = Ink {
            frame: if index == chosen {
                mix(MORTAR, TAWNY, 0.6)
            } else {
                mix(MORTAR, GRANITE, 0.3)
            },
            faint: mix(MORTAR, NAVE, 0.3),
        };
        ornament::frame(&mut pen, manner, &building.heights, &ink);
        let standing: HashMap<(usize, usize), usize> = building
            .notes
            .iter()
            .map(|&note| {
                let place = town.places[note];
                ((place.bay, place.storey), note)
            })
            .collect();
        for (bay, &height) in building.heights.iter().enumerate() {
            for storey in 0..height {
                let piece = standing.get(&(bay, storey)).map(|&note| Piece {
                    ornament: town.places[note].ornament,
                    color: color_of(note, index),
                    depth: if note == selected {
                        mix(SHADOW, GOLD, 0.12 * gilding)
                    } else {
                        SHADOW
                    },
                });
                ornament::piece(&mut pen, manner, bay, storey, piece.as_ref(), ink.faint);
            }
        }
    }
    canvas.render(frame.buffer_mut());

    // Each building's name under it, from its hub; under the chosen one,
    // the chosen note's name, beneath its piece.
    let buf = frame.buffer_mut();
    let label_row = inner.y + (ground + 1) as u16;
    let mut put = |text: &str, centre: i32, from: i32, to: i32, style: Style| {
        let room = (to.min(view) - from.max(0)).max(0) as usize;
        if room < 4 {
            return;
        }
        let text = truncate(text, room);
        let width = text.width() as i32;
        let x = (centre - width / 2).clamp(from.max(0), (to.min(view) - width).max(from.max(0)));
        buf.set_string(inner.x + x as u16, label_row, text, style);
    };
    for (index, building) in town.buildings.iter().enumerate() {
        let (Some(manner), false) = (building.style, index == chosen) else {
            continue;
        };
        let left = offset + building.x;
        let name = &app.vault.notes[building.hub].title;
        let full = format!("{name} · {}", manner.name());
        let text = if full.width() as i32 <= building.width {
            &full
        } else {
            name
        };
        put(
            text,
            left + building.width / 2,
            left,
            left + building.width,
            Style::new().fg(mix(GRANITE, NAVE, 0.25)),
        );
    }
    let (x, _) = town.spot(selected);
    let building = &town.buildings[chosen];
    let span = (
        offset + building.x - 2,
        offset + building.x + building.width + 2,
    );
    put(
        &format!("◆ {}", app.vault.notes[selected].title),
        offset + x,
        span.0.min(offset + x - 12),
        span.1.max(offset + x + 12),
        Style::new().fg(GOLD).bold(),
    );

    // What the pieces mean, faintly, when the street leaves the top free.
    let tallest = town
        .buildings
        .iter()
        .flat_map(|building| building.heights.iter().copied())
        .max()
        .unwrap_or(1) as i32;
    if ground - tallest * STOREY_ROWS - CROWN_ROWS >= 1 {
        let style = Style::new().fg(mix(MORTAR, GRANITE, 0.5));
        let long = "portal = most linked · window = 2+ links · statue = 1 link · column = none   ·   round a hub: Baroque · in chains: Gothic";
        let short = "portal = most linked · window = 2+ links · statue = 1 link · column = none";
        for caption in [long, short] {
            if caption.width() + 2 <= usize::from(inner.width) {
                buf.set_string(inner.x + 1, inner.y, caption, style);
                break;
            }
        }
    }
    Some(town)
}

/// Details of the selected note: links out, links in, and how it begins.
fn draw_chamber(frame: &mut Frame, inner: Rect, app: &App, town: Option<&Town>) {
    let Some(note) = app.vault.notes.get(app.selected) else {
        return;
    };
    let backlinks = app.vault.backlinks(app.selected);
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
    if let Some(town) = town
        && let Some(place) = town.places.get(app.selected)
    {
        let building = &town.buildings[place.building];
        let role = match building.style {
            Some(manner) => format!(" · {} of {}", manner.name(), building.notes.len()),
            None => " · alone; a link builds it in".to_string(),
        };
        let name = place.ornament.name();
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
        let found = graph::resolves(&app.vault, link);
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
    for index in backlinks {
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
    note.body
        .lines()
        .map(str::trim)
        .find(|line| !line.is_empty() && !line.starts_with('#') && !line.starts_with("```"))
        .map(|line| {
            let line: String = line.chars().take(160).collect();
            line.replace("[[", "").replace("]]", "")
        })
}
