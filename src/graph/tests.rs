use super::{
    LinkIndex, Ornament, PLOT, ROOMS, Style, Town, directed_links, distance, footprint, link_key,
};
use crate::vault::Vault;
use std::{collections::HashSet, fs, path::PathBuf};

#[test]
fn wiki_links_resolve_aliases_headings_and_extensions() {
    assert_eq!(
        link_key("  Research/Consensus.md#Definition|See here  "),
        "research/consensus"
    );
    assert_eq!(link_key("日本語ノート|表示名"), "日本語ノート");
}

#[test]
fn links_join_distinct_notes_once() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("demo-vault");
    let vault = Vault::open(root).unwrap();
    let links = directed_links(&vault);
    let cloisters = vault
        .notes
        .iter()
        .position(|note| note.title == "Cloisters")
        .unwrap();
    assert!(links.iter().any(|&(_, to)| to == cloisters));
    assert!(links.iter().all(|&(from, to)| from != to));
    let mut unique = links.clone();
    unique.sort_unstable();
    unique.dedup();
    assert_eq!(unique.len(), links.len());
}

#[test]
fn link_index_preserves_incoming_links_and_resolves_titles_and_paths() {
    let root = std::env::temp_dir().join(format!("notrium-links-{}", std::process::id()));
    fs::create_dir_all(root.join("Architecture")).unwrap();
    fs::write(root.join("Architecture/Gothic.md"), "# Gothic\n").unwrap();
    fs::write(
        root.join("Index.md"),
        "[[Architecture/Gothic|Gothic]] [[Gothic]]\n",
    )
    .unwrap();
    let vault = Vault::open(root.clone()).unwrap();
    let target = vault
        .notes
        .iter()
        .position(|note| note.title == "Gothic")
        .unwrap();
    let source = vault
        .notes
        .iter()
        .position(|note| note.title == "Index")
        .unwrap();
    let links = LinkIndex::new(&vault);
    assert_eq!(links.incoming(target), &[source]);
    assert!(links.resolves("Architecture/Gothic"));
    assert!(links.resolves("Gothic"));
    assert!(!links.resolves("Missing"));
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn hubs_build_baroque_and_chains_build_gothic() {
    // A star: one note linked to four others.
    let star = Town::build(5, &[(0, 1), (0, 2), (0, 3), (0, 4)], 4);
    assert_eq!(star.buildings[0].style, Some(Style::Baroque));
    assert_eq!(star.places[0].ornament, Ornament::Portal);
    assert_eq!(star.places[1].ornament, Ornament::Statue);
    // A chain of five.
    let chain = Town::build(5, &[(0, 1), (1, 2), (2, 3), (3, 4)], 4);
    let building = &chain.buildings[0];
    assert_eq!(building.style, Some(Style::Gothic));
    // Tallest in the middle, and the portal at its foot.
    let middle = building.heights.len() / 2;
    assert_eq!(
        building.heights.iter().max(),
        Some(&building.heights[middle])
    );
    let portal = chain.places[2];
    assert_eq!(
        (portal.ornament, portal.bay, portal.storey),
        (Ornament::Portal, middle, 0)
    );
    // A pair is a small Romanesque chapel; a note alone is a column.
    let pair = Town::build(3, &[(0, 1)], 4);
    assert_eq!(pair.buildings[0].style, Some(Style::Romanesque));
    assert_eq!(pair.buildings[1].style, None);
    assert_eq!(pair.places[2].ornament, Ornament::Column);
}

/// Every note in exactly one building, in a place of its own, and no
/// building over `ROOMS`; nothing on the plan standing on anything else,
/// and everything within its bounds.
fn holds_together(town: &Town, notes: usize) {
    let mut taken = HashSet::new();
    let mut ground = HashSet::new();
    let ((left, top), (right, bottom)) = town.bounds;
    for (index, building) in town.buildings.iter().enumerate() {
        let (x0, y0, x1, y1) = footprint(building);
        assert!(left <= x0 && x1 <= right && top <= y0 && y1 <= bottom);
        for y in y0..=y1 {
            for x in x0..=x1 {
                assert!(ground.insert((x, y)), "two things stand on {x},{y}");
            }
        }
        assert!(building.notes.len() <= ROOMS);
        for &note in &building.notes {
            assert_eq!(town.places[note].building, index);
        }
    }
    assert_eq!(
        town.buildings.iter().map(|b| b.notes.len()).sum::<usize>(),
        notes
    );
    for (note, place) in town.places.iter().enumerate() {
        let building = &town.buildings[place.building];
        assert!(building.notes.contains(&note));
        if building.style.is_some() {
            assert!(place.storey < building.heights[place.bay]);
        }
        assert!(taken.insert((place.building, place.bay, place.storey)));
    }
}

#[test]
fn every_note_has_its_own_place_within_its_building() {
    let links: Vec<(usize, usize)> = (1..30).map(|i| (i / 3, i)).collect();
    for storeys in 1..6 {
        let town = Town::build(34, &links, storeys);
        holds_together(&town, 34);
        for building in town.buildings.iter().filter(|b| b.style.is_some()) {
            assert!(building.heights.iter().all(|&h| h <= storeys.max(2)));
            // Fronts are symmetrical about their middle bay.
            let mut mirror = building.heights.clone();
            mirror.reverse();
            assert_eq!(mirror, building.heights);
        }
    }
}

#[test]
fn a_large_web_is_parted_where_its_links_are_thin() {
    // Two close knots of twenty notes, every note in each linked to
    // every other, and one link between the knots.
    let mut links = Vec::new();
    for knot in [0, 20] {
        for i in 0..20 {
            for j in i + 1..20 {
                links.push((knot + i, knot + j));
            }
        }
    }
    links.push((5, 25));
    let town = Town::build(40, &links, 3);
    holds_together(&town, 40);
    assert_eq!(town.buildings.len(), 2);
    for building in &town.buildings {
        let first = building.notes[0] / 20;
        assert!(building.notes.iter().all(|&note| note / 20 == first));
    }
    assert_eq!(town.roads.len(), 1);
    assert_eq!(town.roads[0].links, 1);
}

#[test]
fn a_crowded_hub_spills_into_annexes_beside_it() {
    // One index note linked to eighty others that link nowhere else.
    let links: Vec<(usize, usize)> = (1..=80).map(|i| (0, i)).collect();
    let town = Town::build(81, &links, 3);
    holds_together(&town, 81);
    let main = town.places[0].building;
    assert_eq!(town.buildings[main].notes.len(), ROOMS);
    assert_eq!(town.buildings[main].annex_of, None);
    let annexes: Vec<usize> = (0..town.buildings.len()).filter(|&b| b != main).collect();
    assert!(annexes.len() >= 2);
    for &annex in &annexes {
        assert_eq!(town.buildings[annex].annex_of, Some(main));
        assert!(
            town.roads_from(main)
                .iter()
                .any(|&(other, _)| other == annex)
        );
    }
}

#[test]
fn notes_without_links_stand_as_figures_by_folder() {
    let quarters: Vec<Option<String>> = (0..90)
        .map(|i| match i {
            0..=2 => None,
            3..=17 => Some("Daily".to_string()),
            _ => Some("Archive".to_string()),
        })
        .collect();
    let links: Vec<(usize, usize)> = (1..12).map(|i| (0, i)).collect();
    let town = Town::build_in(&quarters, &links, 3);
    holds_together(&town, 90);
    let figures: Vec<_> = town
        .buildings
        .iter()
        .filter(|building| building.style.is_none())
        .collect();
    assert_eq!(figures.len(), 90 - 12);
    assert!(figures.iter().all(|figure| figure.notes.len() == 1));
    // A kind to a folder, the fullest folder's first.
    let kind = |name: &str| {
        figures
            .iter()
            .find(|f| f.quarter.as_deref() == Some(name))
            .unwrap()
            .kind
    };
    assert_eq!((kind("Archive"), kind("Daily")), (0, 1));
    // Each folder's figures stand nearer their own than the others'.
    let centre = |kind: usize| {
        let own: Vec<_> = figures.iter().filter(|f| f.kind == kind).collect();
        let sum = own
            .iter()
            .fold((0, 0), |(x, y), f| (x + f.at.0, y + f.at.1));
        (sum.0 / own.len() as i32, sum.1 / own.len() as i32)
    };
    let (archive, daily) = (centre(0), centre(1));
    let near = |at: (i32, i32), to: (i32, i32)| distance(at, to);
    let dailies: Vec<_> = figures.iter().filter(|f| f.kind == 1).collect();
    let closer = dailies
        .iter()
        .filter(|f| near(f.at, daily) < near(f.at, archive))
        .count();
    assert_eq!(dailies.len(), 6, "Daily 12 to 17 have no links");
    assert!(
        closer * 4 >= dailies.len() * 3,
        "{closer} of {} Daily figures by their own",
        dailies.len()
    );
}

#[test]
fn linked_buildings_stand_near_each_other_on_the_plan() {
    // A ring of eight knots of five, each knot joined to the next.
    let mut links = Vec::new();
    for knot in 0..8 {
        let base = knot * 5;
        for i in 0..5 {
            for j in i + 1..5 {
                links.push((base + i, base + j));
            }
        }
        links.push((base, (base + 5) % 40));
    }
    // And a dozen notes alone.
    let town = Town::build(52, &links, 3);
    holds_together(&town, 52);
    assert!(town.roads.len() >= 3);
    let plot = |at: (i32, i32)| (at.0 / PLOT.0, at.1 / PLOT.1);
    for road in &town.roads {
        let (a, b) = (town.buildings[road.a].at, town.buildings[road.b].at);
        assert!(
            distance(plot(a), plot(b)) < 3.0,
            "{a:?} and {b:?} stand far apart"
        );
    }
}

#[test]
fn keys_move_within_a_building_and_across_the_plan() {
    let town = Town::build(6, &[(0, 1), (1, 2), (2, 3), (3, 4)], 4);
    let portal = 2;
    let up = town.step(portal, 0, 1).unwrap();
    assert!(town.places[up].storey > 0);
    assert_eq!(town.step(up, 0, -1), Some(portal));
    // Steps stay within the building: the lone note is not reached.
    let mut at = portal;
    while let Some(next) = town.step(at, 1, 0) {
        at = next;
    }
    assert_ne!(at, 5);
    assert_eq!(town.along(0).len(), 5);
    // On the plan, the figure lies one way from the building, and back
    // the other; going by buildings alone passes it by.
    let figure = town.places[5].building;
    let (dx, dy) = (
        town.buildings[figure].at.0 - town.buildings[0].at.0,
        town.buildings[figure].at.1 - town.buildings[0].at.1,
    );
    let (across, down) = if dx != 0 {
        (dx.signum(), 0)
    } else {
        (0, dy.signum())
    };
    assert_eq!(town.toward(0, across, down, false), Some(figure));
    assert_eq!(town.toward(figure, -across, -down, false), Some(0));
    assert_eq!(town.toward(0, -across, -down, false), None);
    assert_eq!(town.toward(0, across, down, true), None);
}

#[test]
fn markdown_links_raise_roads_and_backlinks() {
    let root = std::env::temp_dir().join(format!("notrium-md-links-{}", std::process::id()));
    fs::create_dir_all(root.join("Architecture")).unwrap();
    fs::create_dir_all(root.join("Notes")).unwrap();
    fs::write(root.join("Architecture/Gothic.md"), "# Gothic\n").unwrap();
    fs::write(root.join("Promise.md"), "# Promise\n").unwrap();
    // By name, by a path from the note's folder, and by a path from the
    // vault, as Obsidian can write it.
    fs::write(
        root.join("Notes/Index.md"),
        "- [Promise](Promise.md)\n- [Gothic](../Architecture/Gothic.md)\n- [Again](Architecture/Gothic.md)\n",
    )
    .unwrap();
    let vault = Vault::open(root.clone()).unwrap();
    let find = |title: &str| {
        vault
            .notes
            .iter()
            .position(|note| note.title == title)
            .unwrap()
    };
    let (index, gothic, promise) = (find("Index"), find("Gothic"), find("Promise"));
    let mut roads = directed_links(&vault);
    roads.sort_unstable();
    let mut expected = vec![(index, gothic), (index, promise)];
    expected.sort_unstable();
    assert_eq!(roads, expected);
    let links = LinkIndex::new(&vault);
    assert_eq!(links.incoming(gothic), &[index]);
    assert_eq!(links.incoming(promise), &[index]);
    fs::remove_dir_all(root).unwrap();
}
