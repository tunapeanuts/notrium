use super::canvas::Weight;
use super::flowchart::{Dir, Head, Shape, flowchart, states};
use super::*;

/// The diagram as plain text, one string a row.
fn text(source: &str, room: usize) -> Vec<String> {
    let figure = draw(source, room).expect("drawn");
    figure
        .rows
        .iter()
        .map(|row| row.iter().map(|(text, _)| text.as_str()).collect())
        .collect()
}

fn lines(source: &str) -> Vec<String> {
    statements(source)
}

#[test]
fn flowcharts_read_their_shapes_and_links() {
    let graph = flowchart(&lines(
        "graph LR;\n\
         %% a comment\n\
         A[Start] --> B(Round) -.-> C{Choice?}\n\
         C -- yes --> D[[Call]]\n\
         C ==>|\"no\"| E((Circle))\n\
         A & B --- F>Flag]\n\
         F <--> G --o H --x I\n\
         I ~~~ A\n\
         J[\"Quoted [text]\"]:::warm --> K[Line one<br/>line two]; K --> A\n\
         style A fill:#f00\n\
         subgraph S [Group]\n\
         end\n\
         K --> S",
    ));
    assert_eq!(graph.dir, Dir::Right);
    let node = |id: &str| graph.nodes.iter().find(|n| n.id == id).expect(id);
    assert_eq!(
        (node("A").text.as_str(), node("A").shape),
        ("Start", Shape::Rect)
    );
    assert_eq!(node("B").shape, Shape::Round);
    assert_eq!(node("C").shape, Shape::Diamond);
    assert_eq!(node("D").shape, Shape::Subroutine);
    assert_eq!(node("J").text, "Quoted [text]");
    assert_eq!(node("K").text, "Line one\nline two");
    // A subgraph named in a link stands as a box under its title.
    assert_eq!(node("S").text, "Group");
    let link = |from: &str, to: &str| {
        graph
            .edges
            .iter()
            .find(|e| graph.nodes[e.from].id == from && graph.nodes[e.to].id == to)
            .unwrap_or_else(|| panic!("{from} to {to}"))
    };
    assert_eq!(link("B", "C").weight, Weight::Dotted);
    assert_eq!(link("C", "D").label, "yes");
    assert_eq!(
        (link("C", "E").label.as_str(), link("C", "E").weight),
        ("no", Weight::Heavy)
    );
    assert_eq!(
        (link("A", "F").head, link("B", "F").head),
        (Head::None, Head::None)
    );
    assert_eq!(
        (link("F", "G").tail, link("F", "G").head),
        (Head::Arrow, Head::Arrow)
    );
    assert_eq!(link("G", "H").head, Head::Circle);
    assert_eq!(link("H", "I").head, Head::Cross);
    assert!(link("I", "A").hidden);
    assert_eq!(link("K", "A").head, Head::Arrow);
}

#[test]
fn a_flowchart_is_drawn_in_boxes_and_arrows() {
    assert_eq!(
        text("graph TD\n  A --> B", 80),
        [
            "┌───┐",
            "│ A │",
            "└─┬─┘",
            "  │",
            "  ▼",
            "┌───┐",
            "│ B │",
            "└───┘"
        ]
    );
    // Lines that fork take tracks of their own, their words over the
    // heads.
    assert_eq!(
        text("graph TD\n  A -->|yes| B\n  A -->|no| C", 80),
        [
            "    ┌───┐",
            "    │ A │",
            "    └┬─┬┘",
            "  ╭──╯ ╰──╮",
            " yes      no",
            "  ▼       ▼",
            "┌───┐   ┌───┐",
            "│ B │   │ C │",
            "└───┘   └───┘",
        ]
    );
    assert_eq!(
        text("graph LR\n  A -- go --> B", 80),
        [
            "┌───┐       ┌───┐",
            "│ A ├─ go ─►│ B │",
            "└───┘       └───┘"
        ]
    );
    // Flowing up, the arrows point up.
    assert_eq!(
        text("graph BT\n  A --> B", 80),
        [
            "┌───┐",
            "│ B │",
            "└───┘",
            "  ▲",
            "  │",
            "┌─┴─┐",
            "│ A │",
            "└───┘"
        ]
    );
}

#[test]
fn lines_never_run_together() {
    // A cycle, a line past a layer, a loop back to the same box, and
    // lines both ways between two boxes.
    let rows = text(
        "graph TD\n  A --> B --> C --> D\n  D --> A\n  A --> D\n  B --> B\n  C --> B",
        80,
    );
    let all = rows.join("\n");
    assert!(all.contains('↻'), "{all}");
    // Every arrow stands on a line or just outside a box.
    assert!(
        all.matches('▼').count() + all.matches('▲').count() >= 5,
        "{all}"
    );
    // No line meets another except where they cross.
    for row in &rows {
        for pair in ["──┤", "├──"] {
            assert!(!row.contains(pair) || row.contains('│'), "{all}");
        }
    }
}

#[test]
fn words_wrap_and_wide_letters_fit() {
    assert_eq!(
        wrap("a long line of words", 10),
        ["a long", "line of", "words"]
    );
    assert_eq!(wrap("確認メールを送る", 8), ["確認メー", "ルを送る"]);
    assert_eq!(wrap("mail を送る", 6), ["mail", "を送る"]);
    assert_eq!(cut("a long label", 6), "a lon…");
    let rows = text("graph TD\n  A[ユーザー登録] --> B[ログイン]", 80);
    assert_eq!(rows[1], "│ ユーザー登録 │");
    assert_eq!(rows[6], "  │ ログイン │");
}

#[test]
fn a_wide_graph_turns_or_says_how_wide_it_is() {
    let chain = "graph LR\n  A[Alpha] --> B[Bravo] --> C[Charlie] --> D[Delta] --> E[Echo]";
    // Flowing across it needs more room than there is, so it flows down.
    let rows = text(chain, 40);
    assert!(rows.len() > 10 && rows.iter().all(|row| row.chars().count() <= 40));
    let wide = (0..12)
        .map(|i| format!("  R --> N{i}[Box number {i}]"))
        .collect::<Vec<_>>()
        .join("\n");
    match draw(&format!("graph TD\n{wide}"), 60) {
        Err(Undrawn::Wide(width)) => assert!(width > 60),
        _ => panic!("drawn in too little room"),
    }
}

#[test]
fn state_diagrams_start_and_end_at_dots() {
    let graph = states(&lines(
        "stateDiagram-v2\n  direction LR\n  state \"Waiting for input\" as Wait\n  [*] --> Wait\n  Wait --> Done : enter\n  Done --> [*]\n  Wait : idle\n  note right of Wait\n    a note\n  end note",
    ));
    assert_eq!(graph.dir, Dir::Right);
    let texts: Vec<&str> = graph.nodes.iter().map(|n| n.text.as_str()).collect();
    assert_eq!(texts, ["Waiting for input\nidle", "●", "Done", "◉"]);
    assert_eq!(graph.edges[1].label, "enter");
    let all = text("stateDiagram\n  [*] --> A\n  A --> [*]", 80).join("\n");
    assert!(all.contains('●') && all.contains('◉'), "{all}");
}

#[test]
fn classes_and_entities_list_what_they_hold() {
    let rows = text(
        "classDiagram\n  Animal <|-- Duck\n  Animal : +int age\n  class Duck{\n    +swim()\n  }\n  Duck \"1\" *-- \"2\" Wing : has",
        80,
    );
    let all = rows.join("\n");
    assert!(
        all.contains("├────────────┤") || all.contains("├──"),
        "{all}"
    );
    assert!(all.contains("│ +int age"), "{all}");
    assert!(all.contains('△') && all.contains('◆'), "{all}");
    assert!(all.contains("has (1:2)"), "{all}");
    let all = text(
        "erDiagram\n  CUSTOMER ||--o{ ORDER : places\n  CUSTOMER {\n    string name PK \"the key\"\n  }",
        80,
    )
    .join("\n");
    assert!(all.contains("places (1:0..*)"), "{all}");
    assert!(all.contains("│ string name PK │"), "{all}");
}

#[test]
fn a_sequence_runs_down_its_lifelines() {
    assert_eq!(
        text("sequenceDiagram\n  A->>B: hi\n  B-->>A: ok", 80),
        [
            "┌───┐  ┌───┐",
            "│ A │  │ B │",
            "└─┬─┘  └─┬─┘",
            "  ┆      ┆",
            "  ┆  hi  ┆",
            "  ┆─────►┆",
            "  ┆  ok  ┆",
            "  ┆◄┄┄┄┄┄┆",
            "  ┆      ┆",
        ]
    );
    let all = text(
        "sequenceDiagram\n  autonumber\n  participant C as Client\n  C->>S: ask\n  loop retry\n    S->>S: think\n  end\n  Note over C,S: done\n  alt good\n    S-->>C: yes\n  else bad\n    S--xC: no\n  end",
        80,
    )
    .join("\n");
    for part in [
        "Client",
        "1. ask",
        "2. think",
        " loop [retry] ",
        "done",
        " else [bad] ",
        "×",
    ] {
        assert!(all.contains(part), "{part} in\n{all}");
    }
}

#[test]
fn pies_are_bars() {
    assert_eq!(
        text("pie title Pets\n  \"Dogs\" : 3\n  \"Cats\" : 1", 60),
        [
            "Pets",
            "",
            "Dogs  ████████████████████████████████████ 75.0%",
            "Cats  ████████████ 25.0%",
        ]
    );
}

#[test]
fn other_kinds_and_nothing_are_left_as_code() {
    assert_eq!(
        draw("gantt\n  title A plan", 80).err(),
        Some(Undrawn::Kind("gantt".into()))
    );
    assert_eq!(draw("%% only a comment\n", 80).err(), Some(Undrawn::Empty));
    assert_eq!(draw("---\ntitle: x\n---\n", 80).err(), Some(Undrawn::Empty));
}

#[test]
fn broken_diagrams_still_draw_something() {
    for source in [
        "graph",
        "graph TD\n  -->",
        "graph TD\n  A -->",
        "graph TD\n  A --> |x",
        "graph TD\n  A[unclosed --> B",
        "graph TD\n  A -- open words B",
        "graph TD\n  A -. x",
        "graph TD\n  A & & B",
        "graph TD\n  A --> A --> A",
        "flowchart TD\n  A@{ shape: diamond, label: \"Pick\" } --> B",
        "sequenceDiagram\n  end\n  else\n  A->>: x\n  Note over : x",
        "sequenceDiagram\n  loop\n  A->>B: never closed",
        "stateDiagram\n  -->\n  [*] --> [*]",
        "classDiagram\n  <|--\n  class {\n",
        "erDiagram\n  A ||--o{ : x\n  B {",
        "pie\n  \"a\" : -1",
    ] {
        let _ = draw(source, 80);
        let _ = draw(source, 4);
    }
}
