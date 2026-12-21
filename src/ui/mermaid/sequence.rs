//! Sequence diagrams: a lifeline under each participant, the messages
//! between them as arrows in the order they are sent, notes beside or over
//! the lifelines, and loops, alternatives and the like in frames.

use super::canvas::{Canvas, Ink, width};
use super::{Undrawn, clean};

struct Actor {
    id: String,
    name: String,
}

/// What a message ends in.
#[derive(Clone, Copy, PartialEq, Eq)]
enum End {
    Arrow,
    /// A plain line, `->`.
    Open,
    Cross,
    /// `-)`, sent without waiting.
    Async,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Place {
    Left,
    Right,
    Over,
}

enum Event {
    Message {
        from: usize,
        to: usize,
        text: String,
        dotted: bool,
        end: End,
        both: bool,
    },
    Note {
        from: usize,
        to: usize,
        place: Place,
        text: String,
    },
    /// The start of a frame: `loop`, `alt` and the like.
    Open {
        kind: String,
        text: String,
    },
    /// `else`, `and`: a frame divided.
    Divide {
        kind: String,
        text: String,
    },
    Close,
}

/// The arrows, longest first so none is read as a shorter one.
const ARROWS: [(&str, bool, End, bool); 10] = [
    ("<<-->>", true, End::Arrow, true),
    ("<<->>", false, End::Arrow, true),
    ("-->>", true, End::Arrow, false),
    ("->>", false, End::Arrow, false),
    ("--x", true, End::Cross, false),
    ("--)", true, End::Async, false),
    ("-->", true, End::Open, false),
    ("-x", false, End::Cross, false),
    ("-)", false, End::Async, false),
    ("->", false, End::Open, false),
];

fn actor(actors: &mut Vec<Actor>, id: &str) -> usize {
    let id = id.trim();
    if let Some(at) = actors.iter().position(|actor| actor.id == id) {
        return at;
    }
    actors.push(Actor {
        id: id.to_owned(),
        name: clean(id),
    });
    actors.len() - 1
}

/// `A` or `A as Alice`.
fn declare(actors: &mut Vec<Actor>, rest: &str) {
    let (id, name) = rest.split_once(" as ").unwrap_or((rest, rest));
    if id.trim().is_empty() {
        return;
    }
    let at = actor(actors, id);
    actors[at].name = clean(name).replace('\n', " ");
}

/// `right of A: …`, `left of A: …`, `over A: …`, `over A,B: …`.
fn note(actors: &mut Vec<Actor>, rest: &str) -> Option<Event> {
    let (place, text) = rest.split_once(':')?;
    let place = place.trim();
    let lower = place.to_ascii_lowercase();
    let (kind, names) = if lower.starts_with("right of ") {
        (Place::Right, &place[9..])
    } else if lower.starts_with("left of ") {
        (Place::Left, &place[8..])
    } else if lower.starts_with("over ") {
        (Place::Over, &place[5..])
    } else {
        return None;
    };
    let ids: Vec<usize> = names.split(',').map(|id| actor(actors, id)).collect();
    let from = *ids.iter().min()?;
    let to = *ids.iter().max()?;
    Some(Event::Note {
        from,
        to,
        place: kind,
        text: clean(text).replace('\n', " "),
    })
}

/// `A->>B: words` and the other arrows.
fn message(actors: &mut Vec<Actor>, line: &str) -> Option<Event> {
    for (at, _) in line.char_indices() {
        let rest = &line[at..];
        let Some(&(arrow, dotted, end, both)) =
            ARROWS.iter().find(|(arrow, ..)| rest.starts_with(arrow))
        else {
            continue;
        };
        let from = line[..at].trim();
        let after = rest[arrow.len()..]
            .trim_start()
            .trim_start_matches(['+', '-']);
        let (to, text) = after.split_once(':').unwrap_or((after, ""));
        if from.is_empty() || to.trim().is_empty() {
            return None;
        }
        return Some(Event::Message {
            from: actor(actors, from),
            to: actor(actors, to),
            text: clean(text).replace('\n', " "),
            dotted,
            end,
            both,
        });
    }
    None
}

/// Cells of something `w` wide left of its middle, and right of it.
fn halves(w: i32) -> (i32, i32) {
    ((w - 1) / 2, w / 2)
}

pub fn draw(lines: &[String], room: usize) -> Result<Canvas, Undrawn> {
    let mut actors: Vec<Actor> = Vec::new();
    let mut events: Vec<Event> = Vec::new();
    // Open blocks: true for a frame, false for a `box` of participants.
    let mut blocks: Vec<bool> = Vec::new();
    let mut numbered = false;
    let mut number = 0;
    for line in &lines[1..] {
        let (word, rest) = line
            .split_once(char::is_whitespace)
            .map_or((line.as_str(), ""), |(word, rest)| (word, rest.trim()));
        let word = word.to_ascii_lowercase();
        match word.as_str() {
            "participant" | "actor" => declare(&mut actors, rest),
            "create" => declare(
                &mut actors,
                rest.split_once(char::is_whitespace)
                    .map_or("", |(_, rest)| rest.trim()),
            ),
            "autonumber" => numbered = true,
            "activate" | "deactivate" | "destroy" | "title" | "link" | "links" | "properties"
            | "details" => {}
            _ if word.starts_with("acctitle") || word.starts_with("accdescr") => {}
            "note" => events.extend(note(&mut actors, rest)),
            "loop" | "alt" | "opt" | "par" | "critical" | "break" | "rect" => {
                blocks.push(true);
                events.push(Event::Open {
                    text: if word == "rect" {
                        String::new()
                    } else {
                        clean(rest)
                    },
                    kind: word,
                });
            }
            "box" => blocks.push(false),
            "else" | "and" | "option" => events.push(Event::Divide {
                kind: word,
                text: clean(rest),
            }),
            "end" => {
                if blocks.pop() == Some(true) {
                    events.push(Event::Close);
                }
            }
            _ => {
                if let Some(mut event) = message(&mut actors, line) {
                    if numbered && let Event::Message { text, .. } = &mut event {
                        number += 1;
                        *text = format!("{number}. {text}").trim_end().to_owned();
                    }
                    events.push(event);
                }
            }
        }
    }
    events.extend(blocks.iter().filter(|frame| **frame).map(|_| Event::Close));
    if actors.is_empty() {
        return Err(Undrawn::Empty);
    }

    // Across: the room each lifeline needs from the next.
    let n = actors.len();
    let boxes: Vec<i32> = actors.iter().map(|a| width(&a.name) as i32 + 4).collect();
    let mut gaps: Vec<i32> = (0..n.saturating_sub(1))
        .map(|i| halves(boxes[i]).1 + halves(boxes[i + 1]).0 + 3)
        .collect();
    let mut margin = (halves(boxes[0]).0, halves(boxes[n - 1]).1);
    let mut spans: Vec<(usize, usize, i32)> = Vec::new();
    let need = |gaps: &mut Vec<i32>, margin: &mut (i32, i32), at: usize, right: bool, room: i32| {
        if right {
            if at + 1 < n {
                gaps[at] = gaps[at].max(room);
            } else {
                margin.1 = margin.1.max(room);
            }
        } else if at > 0 {
            gaps[at - 1] = gaps[at - 1].max(room);
        } else {
            margin.0 = margin.0.max(room);
        }
    };
    for event in &events {
        match event {
            Event::Message { from, to, text, .. } => {
                let tw = width(text) as i32;
                if from == to {
                    need(&mut gaps, &mut margin, *from, true, tw + 6);
                } else {
                    spans.push(((*from).min(*to), (*from).max(*to), tw + 4));
                }
            }
            Event::Note {
                from,
                to,
                place,
                text,
            } => {
                let w = width(text) as i32 + 4;
                match place {
                    Place::Right => need(&mut gaps, &mut margin, *to, true, w + 3),
                    Place::Left => need(&mut gaps, &mut margin, *from, false, w + 3),
                    Place::Over if from == to => {
                        let (l, r) = halves(w);
                        need(&mut gaps, &mut margin, *from, false, l + 2);
                        need(&mut gaps, &mut margin, *to, true, r + 2);
                    }
                    Place::Over => {
                        spans.push((*from, *to, w - 5));
                        need(&mut gaps, &mut margin, *from, false, 3);
                        need(&mut gaps, &mut margin, *to, true, 3);
                    }
                }
            }
            _ => {}
        }
    }
    // Wider spans last, each widening its gaps evenly if it must.
    spans.sort_by_key(|&(from, to, _)| to - from);
    for (from, to, room) in spans {
        let have: i32 = gaps[from..to].iter().sum();
        if have < room {
            let count = (to - from) as i32;
            let short = room - have;
            for (k, gap) in gaps[from..to].iter_mut().enumerate() {
                *gap += short / count + i32::from((k as i32) < short % count);
            }
        }
    }
    let depth = {
        let (mut depth, mut most) = (0, 0);
        for event in &events {
            match event {
                Event::Open { .. } => {
                    depth += 1;
                    most = most.max(depth);
                }
                Event::Close => depth -= 1,
                _ => {}
            }
        }
        most
    };
    let frame = 2 * depth;
    let mut centres = vec![frame + margin.0];
    for gap in &gaps {
        centres.push(centres.last().expect("one") + gap);
    }
    let full = centres[n - 1] + margin.1 + frame + 1;
    if full as usize > room {
        return Err(Undrawn::Wide(full as usize));
    }

    // Down: the participants, a row of lifeline, then each event.
    let height: i32 = 4
        + events
            .iter()
            .map(|event| match event {
                Event::Message { from, to, text, .. } => {
                    if from == to || !text.is_empty() {
                        2
                    } else {
                        1
                    }
                }
                Event::Note { .. } => 3,
                _ => 1,
            })
            .sum::<i32>()
        + 1;
    let mut canvas = Canvas::default();
    for &c in &centres {
        for y in 3..height {
            canvas.put(c, y, '┆', Ink::Frame);
        }
    }
    for (k, (actor, &c)) in actors.iter().zip(&centres).enumerate() {
        let w = boxes[k];
        let left = c - halves(w).0;
        framed(&mut canvas, left, 0, w, &actor.name, Ink::Text);
        canvas.put(c, 2, '┬', Ink::Frame);
    }
    let lifeline = |x: i32| centres.contains(&x);
    // Frames open: their level and first row, and the rows they divide at.
    let mut open: Vec<(i32, i32, Vec<i32>)> = Vec::new();
    let mut y = 4;
    for event in &events {
        match event {
            Event::Message {
                from,
                to,
                text,
                dotted,
                end,
                both,
            } => {
                let rule = if *dotted { '┄' } else { '─' };
                let (a, b) = (centres[*from], centres[*to]);
                let tw = width(text) as i32;
                if from == to {
                    canvas.put(a + 1, y, rule, Ink::Line);
                    canvas.put(a + 2, y, '╮', Ink::Line);
                    canvas.text(a + 4, y, text, Ink::Label);
                    canvas.put(a + 2, y + 1, '╯', Ink::Line);
                    canvas.put(a + 1, y + 1, tip(*end, false).unwrap_or(rule), Ink::Line);
                    y += 2;
                    continue;
                }
                let (lo, hi) = (a.min(b), a.max(b));
                if !text.is_empty() {
                    canvas.text(lo + 1 + (hi - lo - 1 - tw) / 2, y, text, Ink::Label);
                    y += 1;
                }
                for x in lo + 1..hi {
                    canvas.put(x, y, rule, Ink::Line);
                }
                let rightward = b > a;
                if let Some(head) = tip(*end, rightward) {
                    canvas.put(if rightward { hi - 1 } else { lo + 1 }, y, head, Ink::Line);
                }
                if *both && let Some(head) = tip(*end, !rightward) {
                    canvas.put(if rightward { lo + 1 } else { hi - 1 }, y, head, Ink::Line);
                }
                y += 1;
            }
            Event::Note {
                from,
                to,
                place,
                text,
            } => {
                let w = width(text) as i32 + 4;
                let (left, w) = match place {
                    Place::Right => (centres[*to] + 2, w),
                    Place::Left => (centres[*from] - 1 - w, w),
                    Place::Over if from == to => (centres[*from] - halves(w).0, w),
                    Place::Over => {
                        let (a, b) = (centres[*from] - 2, centres[*to] + 2);
                        let w = w.max(b - a + 1);
                        ((a + b) / 2 - halves(w).0, w)
                    }
                };
                framed(&mut canvas, left, y, w, text, Ink::Label);
                y += 3;
            }
            Event::Open { kind, text } => {
                let level = open.len() as i32;
                rule(&mut canvas, full, level, y, ('┌', '─', '┐'), &lifeline);
                canvas.text(2 * level + 2, y, &tab(kind, text), Ink::Label);
                open.push((level, y, Vec::new()));
                y += 1;
            }
            Event::Divide { kind, text } => {
                if let Some((level, _, divides)) = open.last_mut() {
                    rule(&mut canvas, full, *level, y, ('├', '┄', '┤'), &lifeline);
                    canvas.text(2 * *level + 2, y, &tab(kind, text), Ink::Label);
                    divides.push(y);
                }
                y += 1;
            }
            Event::Close => {
                if let Some((level, start, divides)) = open.pop() {
                    rule(&mut canvas, full, level, y, ('└', '─', '┘'), &lifeline);
                    for row in start + 1..y {
                        if !divides.contains(&row) {
                            canvas.put(2 * level, row, '│', Ink::Frame);
                            canvas.put(full - 1 - 2 * level, row, '│', Ink::Frame);
                        }
                    }
                }
                y += 1;
            }
        }
    }
    Ok(canvas)
}

/// The head of a message pointing right, or left.
fn tip(end: End, rightward: bool) -> Option<char> {
    match end {
        End::Arrow => Some(if rightward { '►' } else { '◄' }),
        End::Cross => Some('×'),
        End::Async => Some(if rightward { '>' } else { '<' }),
        End::Open => None,
    }
}

/// What a frame is for, as it is written on its border.
fn tab(kind: &str, text: &str) -> String {
    if text.is_empty() {
        format!(" {kind} ")
    } else {
        format!(" {kind} [{text}] ")
    }
}

/// A frame's border across row `y`, leaving the lifelines through it.
fn rule(
    canvas: &mut Canvas,
    full: i32,
    level: i32,
    y: i32,
    (left, line, right): (char, char, char),
    lifeline: &dyn Fn(i32) -> bool,
) {
    let (from, to) = (2 * level, full - 1 - 2 * level);
    canvas.put(from, y, left, Ink::Frame);
    canvas.put(to, y, right, Ink::Frame);
    for x in from + 1..to {
        if !lifeline(x) {
            canvas.put(x, y, line, Ink::Frame);
        }
    }
}

/// A box `w` wide from `left` on row `y`, three rows high, `text` in it.
fn framed(canvas: &mut Canvas, left: i32, y: i32, w: i32, text: &str, ink: Ink) {
    let rule = "─".repeat((w - 2).max(0) as usize);
    canvas.text(left, y, &format!("┌{rule}┐"), Ink::Frame);
    canvas.put(left, y + 1, '│', Ink::Frame);
    for x in left + 1..left + w - 1 {
        canvas.put(x, y + 1, ' ', Ink::Blank);
    }
    let tw = width(text) as i32;
    canvas.text(left + 1 + (w - 2 - tw) / 2, y + 1, text, ink);
    canvas.put(left + w - 1, y + 1, '│', Ink::Frame);
    canvas.text(left, y + 2, &format!("└{rule}┘"), Ink::Frame);
}
