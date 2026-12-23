mod app;
mod backup;
mod calendar;
mod clipboard;
mod config;
mod editor;
mod fx;
mod graph;
mod graph_ui;
mod keymap;
mod migration;
mod plugin;
mod settings;
mod theme;
mod ui;
mod vault;

pub(crate) use app::{
    AUTOSAVE_MS, App, BACK_MS, ENTER_MS, INK_MS, MODE_MS, OVERLAY_MS, Overlay, SAVE_MS, SCREEN_MS,
    SELECT_MS, Screen,
};
pub(crate) use editor::{Editor, Mode};
use graph_ui::UiChoice;
use std::{env, io, path::PathBuf, process::ExitCode};
use theme::ThemeId;
use vault::Vault;

const USAGE: &str = "Usage: notrium [VAULT_DIR] [--no-motion] [--theme mont-saint-michel|edinburgh|venice|dubrovnik|midnight-tokyo|mount-fuji|yozakura|kiyomizu|YOUR_THEME] [--ui european|japanese|YOUR_UI|theme]\n       notrium --import SOURCE_VAULT NEW_DESTINATION\n       notrium --add-theme [NAME...]\n       notrium --add-ui [NAME...]";

fn main() -> ExitCode {
    match run() {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("notrium: {error}");
            ExitCode::FAILURE
        }
    }
}

/// The local time of day, in seconds since midnight: the scenes' clock
/// starts there, so that the clock on Edinburgh's tower shows the hour it
/// is. The clock stands still while ambient motion does, so after a long
/// pause the tower falls behind by as long.
fn seconds_since_midnight() -> f64 {
    let now = time::OffsetDateTime::now_local().unwrap_or_else(|_| time::OffsetDateTime::now_utc());
    f64::from(now.hour()) * 3600.0
        + f64::from(now.minute()) * 60.0
        + f64::from(now.second())
        + f64::from(now.nanosecond()) / 1e9
}

fn run() -> io::Result<()> {
    let arguments: Vec<_> = env::args_os().skip(1).collect();
    let first = arguments.first().and_then(|arg| arg.to_str());
    if let Some(option @ ("--add-theme" | "--add-ui")) = first {
        let names: Vec<String> = arguments[1..]
            .iter()
            .map(|name| name.to_string_lossy().into_owned())
            .collect();
        let added = if option == "--add-theme" {
            theme::plugin::add(&names)
        } else {
            graph_ui::plugin::add(&names)
        };
        return added.map_err(io::Error::other);
    }
    if arguments.first().is_some_and(|arg| arg == "--import") {
        if arguments.len() != 3 {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                "Usage: notrium --import SOURCE_VAULT NEW_DESTINATION",
            ));
        }
        let report = migration::import_vault(
            std::path::Path::new(&arguments[1]),
            std::path::Path::new(&arguments[2]),
        )?;
        println!(
            "Imported {} notes and {} files into {}",
            report.notes,
            report.files,
            report.destination.display()
        );
        return Ok(());
    }
    let mut motion = true;
    let mut vault_path = None;
    let mut theme_name = None;
    let mut ui_name = None;
    let mut args = arguments.into_iter();
    while let Some(arg) = args.next() {
        if arg == "--help" || arg == "-h" {
            println!(
                "notrium {}\n\n{USAGE}\n\nOpen a local folder of Markdown notes; it is created if missing. Set default_vault in config.toml to omit VAULT_DIR. A theme of your own is a .rs file in the themes folder beside config.toml, and a ui of your own one in the ui folder. Import copies an Obsidian vault into a new directory while preserving its files. --add-theme lists the themes in yozakura-gallery, and with a NAME puts that theme in the themes folder and builds it; --add-ui does the same with uis. Ctrl+T switches themes, and u on the Graph switches the ui its town is drawn in.",
                env!("CARGO_PKG_VERSION")
            );
            return Ok(());
        } else if arg == "--version" || arg == "-V" {
            println!("notrium {}", env!("CARGO_PKG_VERSION"));
            return Ok(());
        } else if arg == "--no-motion" {
            motion = false;
        } else if arg == "--theme" {
            let value = args.next().ok_or_else(|| {
                io::Error::new(
                    io::ErrorKind::InvalidInput,
                    "--theme needs mont-saint-michel, edinburgh, venice, dubrovnik, midnight-tokyo, mount-fuji, yozakura, kiyomizu or a theme of your own",
                )
            })?;
            theme_name = Some(value.to_string_lossy().into_owned());
        } else if arg == "--ui" {
            let value = args.next().ok_or_else(|| {
                io::Error::new(
                    io::ErrorKind::InvalidInput,
                    "--ui needs european, japanese, a ui of your own, or theme for the theme's",
                )
            })?;
            ui_name = Some(value.to_string_lossy().into_owned());
        } else if arg.to_string_lossy().starts_with('-') {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                format!("Unknown option: {}", arg.to_string_lossy()),
            ));
        } else if vault_path.replace(PathBuf::from(arg)).is_some() {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                "Pass one vault directory",
            ));
        }
    }
    let config::Preferences {
        default_vault,
        keys,
        mut warnings,
    } = config::load();
    let vault_path = vault_path.or(default_vault).ok_or_else(|| {
        let config_path = config::path()
            .map(|path| path.display().to_string())
            .unwrap_or_else(|| "config.toml".into());
        let warning = warnings.first().map(|message| format!("{message}\n\n")).unwrap_or_default();
        io::Error::new(
            io::ErrorKind::InvalidInput,
            format!("{warning}Pass the folder of your notes, e.g. notrium ~/notes, or set default_vault in {config_path}\n\n{USAGE}"),
        )
    })?;
    // The writer's own uis and themes are built, when they need it, before
    // the screen opens, so that Cargo can be heard: the uis first, as a
    // theme may name one.
    warnings.extend(graph_ui::plugin::load());
    warnings.extend(theme::plugin::load());
    let theme_override = match theme_name {
        Some(name) => Some(ThemeId::parse(&name).ok_or_else(|| {
            io::Error::new(
                io::ErrorKind::InvalidInput,
                "Unknown theme; use mont-saint-michel, edinburgh, venice, dubrovnik, midnight-tokyo, mount-fuji, yozakura, kiyomizu or a theme in the themes folder beside config.toml",
            )
        })?),
        None => None,
    };
    let ui_override = match ui_name {
        Some(name) => Some(UiChoice::parse(&name).ok_or_else(|| {
            io::Error::new(
                io::ErrorKind::InvalidInput,
                "Unknown ui; use european, japanese, a ui in the ui folder beside config.toml, or theme for the theme's",
            )
        })?),
        None => None,
    };
    let vault = Vault::open(vault_path)?;
    let mut app = App::new(vault, motion);
    app.keys = keys;
    if let Some(first) = warnings.first() {
        let more = match warnings.len() {
            1 => String::new(),
            n => format!(" (and {} more)", n - 1),
        };
        app.warn(format!("{first}{more}"));
    }
    if let Some(theme) = theme_override {
        app.view.theme = theme;
    }
    if let Some(ui) = ui_override {
        app.view.ui = ui;
    }
    app.view.anim.clock = seconds_since_midnight();
    ratatui::run(|terminal| app.run(terminal))
}
