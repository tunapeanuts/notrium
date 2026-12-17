//! Which key does what in the editor. Every key the editor answers is bound
//! to a named action, such as `line_start` or `save`, in one of four tables:
//! `normal`, `visual` and `insert` for those modes, and `global` for Ctrl and
//! Alt keys that work in all of them. Visual mode also moves with Normal
//! mode's keys. The user's config adds to the standard tables below, or
//! takes keys out of them.

use std::collections::{BTreeMap, HashMap, HashSet};

use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
use serde::Deserialize;

use crate::editor::{EditorAction, Mode};

/// The longest run of keys one action may take, as `g g` does.
const MAX_KEYS: usize = 3;

/// One key as the keymap sees it. Shift is folded into the character it
/// makes, so `A` and `S-a` are the same key, and Ctrl ignores it.
#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub struct Key {
    code: KeyCode,
    mods: KeyModifiers,
}

impl Key {
    fn new(code: KeyCode, mods: KeyModifiers) -> Self {
        let mut mods = mods & (KeyModifiers::CONTROL | KeyModifiers::ALT | KeyModifiers::SHIFT);
        let code = match code {
            KeyCode::BackTab => {
                mods.insert(KeyModifiers::SHIFT);
                KeyCode::Tab
            }
            KeyCode::Char(ch) if mods.contains(KeyModifiers::CONTROL) => {
                mods.remove(KeyModifiers::SHIFT);
                KeyCode::Char(ch.to_ascii_lowercase())
            }
            KeyCode::Char(ch) if mods.contains(KeyModifiers::SHIFT) => {
                mods.remove(KeyModifiers::SHIFT);
                // Some terminals send the key's own character with Shift.
                KeyCode::Char(match ch {
                    '4' => '$',
                    '6' => '^',
                    _ => ch.to_ascii_uppercase(),
                })
            }
            code => code,
        };
        Self { code, mods }
    }

    pub fn from_event(key: KeyEvent) -> Self {
        Self::new(key.code, key.modifiers)
    }

    /// A key as the config writes it: `a`, `A`, `$`, `C-a` (Ctrl), `A-x`
    /// (Alt), `S-Tab` (Shift), or a named key such as `Esc`, `Enter`,
    /// `Tab`, `Space`, `Backspace`, `Delete`, `Left`, `Home`, `PageUp`, `F2`.
    pub fn parse(text: &str) -> Option<Self> {
        let mut mods = KeyModifiers::NONE;
        let mut rest = text;
        while let Some((prefix, after)) = rest.split_once('-')
            && !after.is_empty()
            && prefix.len() == 1
        {
            mods.insert(match prefix {
                "C" => KeyModifiers::CONTROL,
                "A" | "M" => KeyModifiers::ALT,
                "S" => KeyModifiers::SHIFT,
                _ => return None,
            });
            rest = after;
        }
        let mut chars = rest.chars();
        let code = match (chars.next(), chars.next()) {
            (Some(ch), None) => KeyCode::Char(ch),
            _ => match rest.to_ascii_lowercase().as_str() {
                "esc" | "escape" => KeyCode::Esc,
                "enter" | "ret" | "return" => KeyCode::Enter,
                "tab" => KeyCode::Tab,
                "backtab" => KeyCode::BackTab,
                "backspace" | "bs" => KeyCode::Backspace,
                "del" | "delete" => KeyCode::Delete,
                "ins" | "insert" => KeyCode::Insert,
                "space" => KeyCode::Char(' '),
                "left" => KeyCode::Left,
                "right" => KeyCode::Right,
                "up" => KeyCode::Up,
                "down" => KeyCode::Down,
                "home" => KeyCode::Home,
                "end" => KeyCode::End,
                "pageup" | "pgup" => KeyCode::PageUp,
                "pagedown" | "pgdn" => KeyCode::PageDown,
                name => KeyCode::F(
                    name.strip_prefix('f')?
                        .parse()
                        .ok()
                        .filter(|n| (1..=12).contains(n))?,
                ),
            },
        };
        Some(Self::new(code, mods))
    }

    /// The key as the help and the status bar show it: `^S`, `⇧Tab`, `↵`.
    fn label(self) -> String {
        let mut out = String::new();
        if self.mods.contains(KeyModifiers::CONTROL) {
            out.push('^');
        }
        if self.mods.contains(KeyModifiers::ALT) {
            out.push_str("A-");
        }
        if self.mods.contains(KeyModifiers::SHIFT) {
            out.push('⇧');
        }
        match self.code {
            KeyCode::Char(' ') => out.push_str("Space"),
            // Ctrl keys show in capitals, as ^S; others as they are typed.
            KeyCode::Char(ch) if self.mods.contains(KeyModifiers::CONTROL) => {
                out.push(ch.to_ascii_uppercase())
            }
            KeyCode::Char(ch) => out.push(ch),
            KeyCode::Enter => out.push('↵'),
            KeyCode::Left => out.push('←'),
            KeyCode::Right => out.push('→'),
            KeyCode::Up => out.push('↑'),
            KeyCode::Down => out.push('↓'),
            KeyCode::Esc => out.push_str("Esc"),
            KeyCode::Tab => out.push_str("Tab"),
            KeyCode::Backspace => out.push_str("Bksp"),
            KeyCode::Delete => out.push_str("Del"),
            KeyCode::Insert => out.push_str("Ins"),
            KeyCode::Home => out.push_str("Home"),
            KeyCode::End => out.push_str("End"),
            KeyCode::PageUp => out.push_str("PgUp"),
            KeyCode::PageDown => out.push_str("PgDn"),
            KeyCode::F(n) => out.push_str(&format!("F{n}")),
            _ => out.push('?'),
        }
        out
    }

    /// Ctrl and Alt keys, and F1 to F12, type nothing in any mode.
    fn commands_only(self) -> bool {
        self.mods
            .intersects(KeyModifiers::CONTROL | KeyModifiers::ALT)
            || matches!(self.code, KeyCode::F(_))
    }
}

/// Keys written one after another with spaces between: `g g`, `C-a`.
fn parse_keys(text: &str) -> Option<Vec<Key>> {
    let keys = text
        .split(' ')
        .filter(|part| !part.is_empty())
        .map(Key::parse)
        .collect::<Option<Vec<_>>>()?;
    (!keys.is_empty()).then_some(keys)
}

/// A run of keys as the help shows it: `gg` for plain characters, else
/// with spaces between.
fn keys_label(keys: &[Key]) -> String {
    let plain = keys
        .iter()
        .all(|key| key.mods.is_empty() && matches!(key.code, KeyCode::Char(ch) if ch != ' '));
    keys.iter()
        .map(|key| key.label())
        .collect::<Vec<_>>()
        .join(if plain { "" } else { " " })
}

/// Everything a key can be bound to.
#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub enum Action {
    MoveLeft,
    MoveRight,
    MoveUp,
    MoveDown,
    LineStart,
    FirstNonblank,
    LineEnd,
    WordForward,
    WordBackward,
    WordEnd,
    FirstLine,
    LastLine,
    SearchNext,
    SearchPrevious,
    Insert,
    InsertLineStart,
    Append,
    AppendLineEnd,
    OpenBelow,
    OpenAbove,
    DeleteChar,
    DeleteLine,
    DeleteToLineEnd,
    ChangeToLineEnd,
    JoinLines,
    Undo,
    CopyLine,
    CopyCodeBlock,
    CommandLine,
    Find,
    Visual,
    NormalMode,
    DeleteSelection,
    CopySelection,
    Backspace,
    Newline,
    BreakLine,
    Indent,
    Outdent,
    Save,
    Home,
    Graph,
    Building,
    TogglePreview,
    NewNote,
    DeleteNote,
    Files,
    Help,
    Search,
}

/// Each action by the name the config uses for it.
pub const ACTIONS: &[(&str, Action)] = &[
    ("move_left", Action::MoveLeft),
    ("move_right", Action::MoveRight),
    ("move_up", Action::MoveUp),
    ("move_down", Action::MoveDown),
    ("line_start", Action::LineStart),
    ("first_nonblank", Action::FirstNonblank),
    ("line_end", Action::LineEnd),
    ("word_forward", Action::WordForward),
    ("word_backward", Action::WordBackward),
    ("word_end", Action::WordEnd),
    ("first_line", Action::FirstLine),
    ("last_line", Action::LastLine),
    ("search_next", Action::SearchNext),
    ("search_previous", Action::SearchPrevious),
    ("insert", Action::Insert),
    ("insert_line_start", Action::InsertLineStart),
    ("append", Action::Append),
    ("append_line_end", Action::AppendLineEnd),
    ("open_below", Action::OpenBelow),
    ("open_above", Action::OpenAbove),
    ("delete_char", Action::DeleteChar),
    ("delete_line", Action::DeleteLine),
    ("delete_to_line_end", Action::DeleteToLineEnd),
    ("change_to_line_end", Action::ChangeToLineEnd),
    ("join_lines", Action::JoinLines),
    ("undo", Action::Undo),
    ("copy_line", Action::CopyLine),
    ("copy_code_block", Action::CopyCodeBlock),
    ("command_line", Action::CommandLine),
    ("find", Action::Find),
    ("visual", Action::Visual),
    ("normal_mode", Action::NormalMode),
    ("delete_selection", Action::DeleteSelection),
    ("copy_selection", Action::CopySelection),
    ("backspace", Action::Backspace),
    ("newline", Action::Newline),
    ("break_line", Action::BreakLine),
    ("indent", Action::Indent),
    ("outdent", Action::Outdent),
    ("save", Action::Save),
    ("home", Action::Home),
    ("graph", Action::Graph),
    ("building", Action::Building),
    ("toggle_preview", Action::TogglePreview),
    ("new_note", Action::NewNote),
    ("delete_note", Action::DeleteNote),
    ("files", Action::Files),
    ("help", Action::Help),
    ("search", Action::Search),
];

impl Action {
    fn named(name: &str) -> Option<Self> {
        ACTIONS
            .iter()
            .find(|(known, _)| *known == name)
            .map(|&(_, action)| action)
    }

    /// Moves the cursor, in whichever mode the key is pressed.
    fn moves(self) -> bool {
        use Action::*;
        matches!(
            self,
            MoveLeft
                | MoveRight
                | MoveUp
                | MoveDown
                | LineStart
                | FirstNonblank
                | LineEnd
                | WordForward
                | WordBackward
                | WordEnd
                | FirstLine
                | LastLine
                | SearchNext
                | SearchPrevious
        )
    }

    /// What the app does for this action, rather than the editor.
    pub fn app(self) -> Option<EditorAction> {
        Some(match self {
            Action::Save => EditorAction::Save,
            Action::Home => EditorAction::Home,
            Action::Graph => EditorAction::Graph,
            Action::Building => EditorAction::Building,
            Action::TogglePreview => EditorAction::TogglePreview,
            Action::NewNote => EditorAction::NewNote,
            Action::DeleteNote => EditorAction::DeleteNote,
            Action::Files => EditorAction::Files,
            Action::Help => EditorAction::Help,
            Action::Search => EditorAction::SearchNotes,
            _ => return None,
        })
    }

    /// Whether the action does anything from `table`.
    fn fits(self, table: Table) -> bool {
        use Action::*;
        if self.moves() || self.app().is_some() || self == NormalMode {
            return true;
        }
        match self {
            DeleteChar => matches!(table, Table::Normal | Table::Insert),
            Visual => matches!(table, Table::Normal | Table::Visual),
            DeleteSelection | CopySelection => table == Table::Visual,
            Backspace | Newline | BreakLine | Indent | Outdent => table == Table::Insert,
            _ => table == Table::Normal,
        }
    }
}

/// The four tables of bindings, as the config names them.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Table {
    Global,
    Normal,
    Visual,
    Insert,
}

impl Table {
    fn name(self) -> &'static str {
        match self {
            Table::Global => "global",
            Table::Normal => "normal",
            Table::Visual => "visual",
            Table::Insert => "insert",
        }
    }
}

/// The `[keys]` part of the config: for each table, keys to the names of
/// actions, or `none` to take a standard key away.
#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct KeyTables {
    pub global: BTreeMap<String, String>,
    pub normal: BTreeMap<String, String>,
    pub visual: BTreeMap<String, String>,
    pub insert: BTreeMap<String, String>,
}

impl KeyTables {
    fn get(&self, table: Table) -> &BTreeMap<String, String> {
        match table {
            Table::Global => &self.global,
            Table::Normal => &self.normal,
            Table::Visual => &self.visual,
            Table::Insert => &self.insert,
        }
    }
}

const STANDARD: [(Table, &[(&str, Action)]); 4] = {
    use Action::*;
    [
        (
            Table::Global,
            &[
                ("C-s", Save),
                ("C-o", Home),
                ("C-h", Home),
                ("C-q", Home),
                ("C-g", Graph),
                ("C-b", Building),
                ("C-p", TogglePreview),
                ("C-n", NewNote),
            ],
        ),
        (
            Table::Normal,
            &[
                ("h", MoveLeft),
                ("Left", MoveLeft),
                ("l", MoveRight),
                ("Right", MoveRight),
                ("j", MoveDown),
                ("Down", MoveDown),
                ("k", MoveUp),
                ("Up", MoveUp),
                ("0", LineStart),
                ("Home", LineStart),
                ("C-a", LineStart),
                ("^", FirstNonblank),
                ("$", LineEnd),
                ("End", LineEnd),
                ("C-e", LineEnd),
                ("w", WordForward),
                ("b", WordBackward),
                ("e", WordEnd),
                ("g g", FirstLine),
                ("G", LastLine),
                ("n", SearchNext),
                ("N", SearchPrevious),
                ("i", Insert),
                ("a", Append),
                ("A", AppendLineEnd),
                ("I", InsertLineStart),
                ("o", OpenBelow),
                ("O", OpenAbove),
                ("x", DeleteChar),
                ("d d", DeleteLine),
                ("D", DeleteToLineEnd),
                ("C", ChangeToLineEnd),
                ("J", JoinLines),
                ("u", Undo),
                ("y c", CopyCodeBlock),
                ("y y", CopyLine),
                (":", CommandLine),
                ("v", Visual),
                ("Esc", NormalMode),
                ("Tab", Files),
                ("?", Help),
                ("/", Search),
            ],
        ),
        (
            Table::Visual,
            &[
                ("v", Visual),
                ("Esc", NormalMode),
                ("d", DeleteSelection),
                ("x", DeleteSelection),
                ("y", CopySelection),
            ],
        ),
        (
            Table::Insert,
            &[
                ("Esc", NormalMode),
                ("Left", MoveLeft),
                ("Right", MoveRight),
                ("Up", MoveUp),
                ("Down", MoveDown),
                ("C-a", LineStart),
                ("Home", LineStart),
                ("C-e", LineEnd),
                ("End", LineEnd),
                ("Backspace", Backspace),
                ("Delete", DeleteChar),
                ("Enter", Newline),
                ("S-Enter", BreakLine),
                ("A-Enter", BreakLine),
                ("Tab", Indent),
                ("S-Tab", Outdent),
            ],
        ),
    ]
};

type Bindings = Vec<(Vec<Key>, Option<Action>)>;

/// Bindings for a layer, and which of their actions it takes.
type Source<'a> = (&'a Bindings, fn(Action) -> bool);

/// What a key, or the keys pressed so far, do in one place the editor
/// reads keys.
#[derive(Default)]
struct Layer {
    actions: HashMap<Vec<Key>, Action>,
    /// Keys that begin a longer binding, so the next key is awaited.
    prefixes: HashSet<Vec<Key>>,
}

impl Layer {
    /// Later sources override earlier ones, and in each source the first
    /// binding of a key is the one kept.
    fn build(sources: &[Source]) -> Self {
        let mut actions = HashMap::new();
        for (bindings, keep) in sources {
            for (keys, action) in bindings.iter().rev() {
                match action {
                    Some(action) if keep(*action) => {
                        actions.insert(keys.clone(), *action);
                    }
                    Some(_) => {}
                    None => {
                        actions.remove(keys);
                    }
                }
            }
        }
        let prefixes = actions
            .keys()
            .flat_map(|keys| (1..keys.len()).map(|len| keys[..len].to_vec()))
            .collect();
        Self { actions, prefixes }
    }
}

/// What the editor makes of a key.
#[derive(Debug, Eq, PartialEq)]
pub enum Lookup {
    Bound(Action),
    /// The keys so far begin a binding: wait for the next.
    Waiting,
    Unbound,
}

pub struct Keymap {
    /// Each table's bindings, the user's first; `None` takes a key away.
    tables: [Bindings; 4],
    normal: Layer,
    visual: Layer,
    insert: Layer,
    /// Where keys are typed into something else: the command line, the
    /// tree of notes. Only the app's own actions are bound here.
    elsewhere: Layer,
}

impl Keymap {
    /// The keys notrium comes with.
    #[cfg(test)]
    pub fn standard() -> &'static Keymap {
        static STANDARD_KEYMAP: std::sync::OnceLock<Keymap> = std::sync::OnceLock::new();
        STANDARD_KEYMAP.get_or_init(|| Self::with_user(&KeyTables::default()).0)
    }

    /// The standard keys with the user's added, and a sentence for each of
    /// theirs that could not be used.
    pub fn with_user(user: &KeyTables) -> (Self, Vec<String>) {
        let mut warnings = Vec::new();
        let tables = STANDARD.map(|(table, standard)| {
            let mut mine: Bindings = Vec::new();
            for (written, name) in user.get(table) {
                let at = format!("[keys.{}] \"{written}\"", table.name());
                let Some(keys) = parse_keys(written) else {
                    warnings.push(format!("{at}: unknown key"));
                    continue;
                };
                let shape = match table {
                    Table::Global if keys.len() > 1 || !keys[0].commands_only() => {
                        Some("use one Ctrl or Alt key here, such as C-a")
                    }
                    Table::Insert if keys.len() > 1 => Some("use one key at a time here"),
                    _ if keys.len() > MAX_KEYS => Some("use at most three keys in a row"),
                    _ => None,
                };
                if let Some(shape) = shape {
                    warnings.push(format!("{at}: {shape}"));
                    continue;
                }
                let action = if name == "none" {
                    None
                } else {
                    match Action::named(name) {
                        Some(action) if action.fits(table) => Some(action),
                        Some(_) => {
                            warnings.push(format!(
                                "{at}: \"{name}\" does nothing in [keys.{}]",
                                table.name()
                            ));
                            continue;
                        }
                        None => {
                            warnings.push(format!("{at}: unknown action \"{name}\""));
                            continue;
                        }
                    }
                };
                mine.push((keys, action));
            }
            // A key of the user's replaces the standard bindings it clashes
            // with: the same keys, or keys that begin the other's.
            let ours: Vec<Vec<Key>> = mine.iter().map(|(keys, _)| keys.clone()).collect();
            for (written, action) in standard {
                let keys = parse_keys(written).expect("standard keys parse");
                if !ours
                    .iter()
                    .any(|mine| mine.starts_with(&keys) || keys.starts_with(mine))
                {
                    mine.push((keys, Some(*action)));
                }
            }
            mine
        });
        let any: fn(Action) -> bool = |_| true;
        let moves: fn(Action) -> bool = Action::moves;
        let app: fn(Action) -> bool = |action| action.app().is_some();
        let [global, normal, visual, insert] = &tables;
        let keymap = Self {
            normal: Layer::build(&[(global, any), (normal, any)]),
            visual: Layer::build(&[(global, any), (normal, moves), (visual, any)]),
            insert: Layer::build(&[(global, any), (insert, any)]),
            elsewhere: Layer::build(&[(global, app)]),
            tables,
        };
        (keymap, warnings)
    }

    fn layer(&self, mode: Mode) -> &Layer {
        match mode {
            Mode::Normal => &self.normal,
            Mode::Visual => &self.visual,
            Mode::Insert => &self.insert,
            Mode::Command => &self.elsewhere,
        }
    }

    /// What `key` does in `mode`, after the keys in `pending`, which are
    /// kept while they begin a binding and cleared once they lead anywhere
    /// or nowhere.
    pub fn lookup(&self, mode: Mode, pending: &mut Vec<Key>, key: Key) -> Lookup {
        let layer = self.layer(mode);
        pending.push(key);
        if layer.prefixes.contains(pending.as_slice()) {
            return Lookup::Waiting;
        }
        let found = layer.actions.get(pending.as_slice()).copied();
        let fresh = pending.len() == 1;
        pending.clear();
        match found {
            Some(action) => Lookup::Bound(action),
            // The keys before led nowhere with this one: read it afresh.
            None if !fresh => self.lookup(mode, pending, key),
            // Shift or Alt with a named key, such as Shift+Left, does what
            // the key does alone unless it is bound itself.
            None if !matches!(key.code, KeyCode::Char(_))
                && !key.mods.is_empty()
                && !key.mods.contains(KeyModifiers::CONTROL) =>
            {
                let alone = Key {
                    code: key.code,
                    mods: KeyModifiers::NONE,
                };
                self.lookup(mode, pending, alone)
            }
            None => Lookup::Unbound,
        }
    }

    /// The app's own action for `key` where keys are typed into something
    /// else, such as the command line or the tree of notes.
    pub fn app_action(&self, key: Key) -> Option<Action> {
        self.elsewhere.actions.get(&vec![key]).copied()
    }

    /// The keys for `action` in `mode` as the help shows them: the first
    /// binding that still does it, the user's before the standard ones.
    pub fn label(&self, mode: Mode, action: Action) -> Option<String> {
        let [global, normal, visual, insert] = &self.tables;
        let order: &[&Bindings] = match mode {
            Mode::Normal => &[normal, global],
            Mode::Visual => &[visual, normal, global],
            Mode::Insert => &[insert, global],
            Mode::Command => &[global],
        };
        let layer = self.layer(mode);
        order
            .iter()
            .flat_map(|bindings| bindings.iter())
            .find(|(keys, bound)| {
                *bound == Some(action) && layer.actions.get(keys) == Some(&action)
            })
            .map(|(keys, _)| keys_label(keys))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn key(text: &str) -> Key {
        Key::parse(text).unwrap()
    }

    fn press(keymap: &Keymap, mode: Mode, keys: &str) -> Lookup {
        let mut pending = Vec::new();
        let mut last = Lookup::Unbound;
        for part in keys.split(' ') {
            last = keymap.lookup(mode, &mut pending, key(part));
        }
        last
    }

    fn user(table: Table, entries: &[(&str, &str)]) -> KeyTables {
        let mut tables = KeyTables::default();
        let map = match table {
            Table::Global => &mut tables.global,
            Table::Normal => &mut tables.normal,
            Table::Visual => &mut tables.visual,
            Table::Insert => &mut tables.insert,
        };
        for (keys, action) in entries {
            map.insert((*keys).into(), (*action).into());
        }
        tables
    }

    #[test]
    fn keys_are_read_as_the_config_writes_them() {
        let ctrl = |ch| Key::new(KeyCode::Char(ch), KeyModifiers::CONTROL);
        assert_eq!(Key::parse("C-a"), Some(ctrl('a')));
        assert_eq!(Key::parse("C-A"), Some(ctrl('a')));
        assert_eq!(Key::parse("S-a"), Key::parse("A"));
        assert_eq!(Key::parse("S-Tab"), Key::parse("BackTab"));
        assert_eq!(Key::parse("C--"), Some(ctrl('-')));
        assert_eq!(
            Key::parse("A-Enter"),
            Some(Key::new(KeyCode::Enter, KeyModifiers::ALT))
        );
        assert_eq!(
            Key::parse("space"),
            Some(Key::new(KeyCode::Char(' '), KeyModifiers::NONE))
        );
        assert_eq!(
            Key::parse("F2"),
            Some(Key::new(KeyCode::F(2), KeyModifiers::NONE))
        );
        assert_eq!(Key::parse("X-a"), None);
        assert_eq!(Key::parse("F13"), None);
        assert_eq!(Key::parse("Enterr"), None);
        // A terminal's Shift+a and Shift+Tab are the keys the config names.
        assert_eq!(
            Key::from_event(KeyEvent::new(KeyCode::Char('a'), KeyModifiers::SHIFT)),
            key("A")
        );
        assert_eq!(
            Key::from_event(KeyEvent::new(KeyCode::BackTab, KeyModifiers::SHIFT)),
            key("S-Tab")
        );
        assert_eq!(keys_label(&parse_keys("g g").unwrap()), "gg");
        assert_eq!(keys_label(&parse_keys("C-s").unwrap()), "^S");
        assert_eq!(keys_label(&parse_keys("S-Tab").unwrap()), "⇧Tab");
    }

    #[test]
    fn the_standard_keys_answer_in_their_modes() {
        let keymap = Keymap::standard();
        assert_eq!(
            press(keymap, Mode::Insert, "C-a"),
            Lookup::Bound(Action::LineStart)
        );
        assert_eq!(
            press(keymap, Mode::Normal, "C-e"),
            Lookup::Bound(Action::LineEnd)
        );
        assert_eq!(press(keymap, Mode::Normal, "g"), Lookup::Waiting);
        assert_eq!(
            press(keymap, Mode::Normal, "g g"),
            Lookup::Bound(Action::FirstLine)
        );
        // A key that leads nowhere after `d` is read on its own.
        assert_eq!(
            press(keymap, Mode::Normal, "d j"),
            Lookup::Bound(Action::MoveDown)
        );
        // Visual mode moves with Normal mode's keys, but edits with its own.
        assert_eq!(
            press(keymap, Mode::Visual, "w"),
            Lookup::Bound(Action::WordForward)
        );
        assert_eq!(
            press(keymap, Mode::Visual, "d"),
            Lookup::Bound(Action::DeleteSelection)
        );
        assert_eq!(press(keymap, Mode::Insert, "x"), Lookup::Unbound);
        // Shift or Alt with a named key does what the key does alone.
        assert_eq!(
            press(keymap, Mode::Insert, "S-Left"),
            Lookup::Bound(Action::MoveLeft)
        );
        assert_eq!(
            press(keymap, Mode::Insert, "A-Backspace"),
            Lookup::Bound(Action::Backspace)
        );
        assert_eq!(
            press(keymap, Mode::Insert, "S-Enter"),
            Lookup::Bound(Action::BreakLine)
        );
        assert_eq!(press(keymap, Mode::Insert, "C-Left"), Lookup::Unbound);
        assert_eq!(
            press(keymap, Mode::Insert, "C-s"),
            Lookup::Bound(Action::Save)
        );
        assert_eq!(keymap.app_action(key("C-g")), Some(Action::Graph));
        assert_eq!(keymap.app_action(key("C-a")), None);
        assert_eq!(
            keymap.label(Mode::Normal, Action::Save).as_deref(),
            Some("^S")
        );
        assert_eq!(
            keymap.label(Mode::Insert, Action::LineStart).as_deref(),
            Some("^A")
        );
        assert_eq!(
            keymap.label(Mode::Normal, Action::FirstLine).as_deref(),
            Some("gg")
        );
    }

    #[test]
    fn the_users_keys_add_to_and_replace_the_standard_ones() {
        let mut tables = user(
            Table::Normal,
            &[("H", "first_nonblank"), ("g", "last_line"), ("x", "none")],
        );
        tables.insert.insert("C-a".into(), "first_nonblank".into());
        tables.global.insert("C-w".into(), "save".into());
        let (keymap, warnings) = Keymap::with_user(&tables);
        assert!(warnings.is_empty(), "{warnings:?}");
        assert_eq!(
            press(&keymap, Mode::Normal, "H"),
            Lookup::Bound(Action::FirstNonblank)
        );
        // `g` alone now does what it was given, and `g g` is gone.
        assert_eq!(
            press(&keymap, Mode::Normal, "g"),
            Lookup::Bound(Action::LastLine)
        );
        assert_eq!(press(&keymap, Mode::Normal, "x"), Lookup::Unbound);
        // Visual mode keeps its own `x`.
        assert_eq!(
            press(&keymap, Mode::Visual, "x"),
            Lookup::Bound(Action::DeleteSelection)
        );
        assert_eq!(
            press(&keymap, Mode::Insert, "C-a"),
            Lookup::Bound(Action::FirstNonblank)
        );
        assert_eq!(
            press(&keymap, Mode::Normal, "C-a"),
            Lookup::Bound(Action::LineStart)
        );
        assert_eq!(
            press(&keymap, Mode::Insert, "C-w"),
            Lookup::Bound(Action::Save)
        );
        assert_eq!(keymap.app_action(key("C-w")), Some(Action::Save));
        // The help shows the user's key first.
        assert_eq!(
            keymap.label(Mode::Normal, Action::FirstNonblank).as_deref(),
            Some("H")
        );
        assert_eq!(
            keymap.label(Mode::Normal, Action::Save).as_deref(),
            Some("^W")
        );
    }

    #[test]
    fn keys_that_cannot_be_used_are_named() {
        let mut tables = user(
            Table::Normal,
            &[
                ("C-x", "line_strat"),
                ("Hyper-a", "save"),
                ("z", "backspace"),
                ("a b c d", "undo"),
            ],
        );
        tables.global.insert("q".into(), "save".into());
        tables.insert.insert("j k".into(), "normal_mode".into());
        let (keymap, warnings) = Keymap::with_user(&tables);
        assert_eq!(warnings.len(), 6, "{warnings:?}");
        assert!(
            warnings
                .iter()
                .any(|w| w.contains("unknown action \"line_strat\""))
        );
        assert!(
            warnings
                .iter()
                .any(|w| w.contains("\"Hyper-a\": unknown key"))
        );
        assert!(
            warnings
                .iter()
                .any(|w| w.contains("\"backspace\" does nothing"))
        );
        assert!(warnings.iter().any(|w| w.contains("one Ctrl or Alt key")));
        // What could not be used leaves the standard keys as they were.
        assert_eq!(
            press(&keymap, Mode::Normal, "a"),
            Lookup::Bound(Action::Append)
        );
        assert_eq!(press(&keymap, Mode::Normal, "q"), Lookup::Unbound);
    }

    #[test]
    fn every_action_has_one_name() {
        let names: HashSet<_> = ACTIONS.iter().map(|(name, _)| name).collect();
        let actions: HashSet<_> = ACTIONS.iter().map(|(_, action)| action).collect();
        assert_eq!(names.len(), ACTIONS.len());
        assert_eq!(actions.len(), ACTIONS.len());
        for &(name, action) in ACTIONS {
            assert_eq!(Action::named(name), Some(action));
        }
    }
}
