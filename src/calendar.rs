//! Date indexing for an optional per-folder Home view.

use std::{cell::RefCell, collections::BTreeMap, path::Path, rc::Rc};

use time::{Date, Duration, Month, OffsetDateTime};

use crate::vault::{Folder, Note, Vault};

#[derive(Default)]
pub struct Cache {
    entry: RefCell<Option<CachedDates>>,
}

struct CachedDates {
    folder: Folder,
    revision: u64,
    dates: Rc<BTreeMap<Date, Vec<usize>>>,
}

impl Cache {
    pub fn get(&self, vault: &Vault, folder: &Folder) -> Rc<BTreeMap<Date, Vec<usize>>> {
        if let Some(entry) = self.entry.borrow().as_ref()
            && entry.folder == *folder
            && entry.revision == vault.notes_revision
        {
            return Rc::clone(&entry.dates);
        }
        let dates = Rc::new(index(vault, folder));
        *self.entry.borrow_mut() = Some(CachedDates {
            folder: folder.clone(),
            revision: vault.notes_revision,
            dates: Rc::clone(&dates),
        });
        dates
    }
}

pub fn today() -> Date {
    OffsetDateTime::now_local()
        .unwrap_or_else(|_| OffsetDateTime::now_utc())
        .date()
}

pub fn date_label(date: Date) -> String {
    format!(
        "{:04}-{:02}-{:02}",
        date.year(),
        u8::from(date.month()),
        date.day()
    )
}

pub fn from_note(note: &Note) -> Option<Date> {
    let stem = note.path.file_stem()?.to_str()?;
    let prefix = stem.get(..10)?;
    if stem.len() > 10 && !stem[10..].starts_with([' ', '_']) {
        return None;
    }
    parse_date(prefix)
}

pub fn parse_date(text: &str) -> Option<Date> {
    if text.len() != 10 || text.as_bytes()[4] != b'-' || text.as_bytes()[7] != b'-' {
        return None;
    }
    let year = text[..4].parse().ok()?;
    let month = Month::try_from(text[5..7].parse::<u8>().ok()?).ok()?;
    let day = text[8..].parse().ok()?;
    Date::from_calendar_date(year, month, day).ok()
}

pub fn index(vault: &Vault, folder: &Folder) -> BTreeMap<Date, Vec<usize>> {
    let mut days = BTreeMap::<Date, Vec<usize>>::new();
    let Folder::Named(name) = folder else {
        return days;
    };
    let prefix = Path::new(name);
    for (index, note) in vault.notes.iter().enumerate() {
        if note.path.starts_with(prefix)
            && let Some(date) = from_note(note)
        {
            days.entry(date).or_default().push(index);
        }
    }
    for notes in days.values_mut() {
        notes.sort_by_key(|&index| std::cmp::Reverse(vault.notes[index].modified));
    }
    days
}

pub fn move_days(date: Date, days: i64) -> Date {
    date.checked_add(Duration::days(days)).unwrap_or(date)
}

pub fn move_month(date: Date, by: i32) -> Date {
    let month = i32::from(u8::from(date.month())) - 1;
    let total = date
        .year()
        .saturating_mul(12)
        .saturating_add(month)
        .saturating_add(by);
    let year = total.div_euclid(12);
    let month = Month::try_from((total.rem_euclid(12) + 1) as u8).unwrap();
    let Some(first) = Date::from_calendar_date(year, month, 1).ok() else {
        return date;
    };
    let last = next_month(first).previous_day().unwrap_or(first).day();
    Date::from_calendar_date(year, month, date.day().min(last)).unwrap_or(first)
}

pub fn month_start(date: Date) -> Date {
    Date::from_calendar_date(date.year(), date.month(), 1).unwrap_or(date)
}

pub fn grid_start(date: Date) -> Date {
    let first = month_start(date);
    move_days(first, -i64::from(first.weekday().number_days_from_monday()))
}

fn next_month(first: Date) -> Date {
    let (year, month) = if first.month() == Month::December {
        (first.year() + 1, Month::January)
    } else {
        (first.year(), first.month().next())
    };
    Date::from_calendar_date(year, month, 1).unwrap_or(first)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    #[test]
    fn iso_daily_names_and_month_edges_are_recognized() {
        assert_eq!(
            parse_date("2025-06-15").unwrap().weekday(),
            time::Weekday::Sunday
        );
        assert!(parse_date("2025-02-29").is_none());
        let february = parse_date("2024-02-29").unwrap();
        assert_eq!(date_label(move_month(february, 1)), "2024-03-29");
        assert_eq!(
            date_label(move_month(parse_date("2025-01-31").unwrap(), 1)),
            "2025-02-28"
        );
        assert_eq!(
            date_label(grid_start(parse_date("2025-06-15").unwrap())),
            "2025-05-26"
        );
    }

    #[test]
    fn cached_days_refresh_when_a_daily_note_is_added() {
        let root =
            std::env::temp_dir().join(format!("notrium-calendar-cache-{}", std::process::id()));
        fs::create_dir_all(root.join("Daily")).unwrap();
        let mut vault = Vault::open(root.clone()).unwrap();
        let folder = Folder::Named("Daily".into());
        let cache = Cache::default();
        let empty = cache.get(&vault, &folder);
        assert!(Rc::ptr_eq(&empty, &cache.get(&vault, &folder)));
        vault.create_note_in("Daily", "2025-06-15").unwrap();
        let updated = cache.get(&vault, &folder);
        assert!(!Rc::ptr_eq(&empty, &updated));
        assert!(updated.contains_key(&parse_date("2025-06-15").unwrap()));
        fs::remove_dir_all(root).unwrap();
    }
}
