//! Terminal event loop and time based redraw scheduling.

use std::{
    io,
    time::{Duration, Instant},
};

use crossterm::event::{self, Event, KeyEventKind};

use crate::{
    AUTOSAVE_MS, App, BACK_MS, ENTER_MS, MODE_MS, Mode, OVERLAY_MS, SAVE_MS, SCREEN_MS, SELECT_MS,
    Screen, ui,
};

impl App {
    /// Slow, continuous decoration: the light on the arcade, the walkers in the
    /// cloister, and the water behind the page. Paused under a pop-up.
    pub(crate) fn ambient_motion(&self) -> bool {
        self.view.motion
            && self.view.overlay.is_none()
            && (self.view.screen != Screen::Scriptorium || self.editor.mode != Mode::Insert)
    }

    /// 0..=1 progress of an animation that started at `at`; 1 when motion is off.
    pub(crate) fn progress(&self, at: Option<Instant>, duration_ms: u64) -> f32 {
        match at {
            Some(at) if self.view.motion => {
                (at.elapsed().as_secs_f32() * 1000.0 / duration_ms as f32).min(1.0)
            }
            _ => 1.0,
        }
    }

    fn transitioning(&self) -> bool {
        let anim = &self.view.anim;
        self.view.motion
            && (self.progress(anim.screen_at, SCREEN_MS) < 1.0
                || self.progress(anim.overlay_at, OVERLAY_MS) < 1.0
                || self.progress(anim.mode_at, MODE_MS) < 1.0
                || self.progress(anim.select_at, SELECT_MS) < 1.0
                || self.progress(anim.saved_at, SAVE_MS) < 1.0
                || self.progress(anim.enter_at, ENTER_MS) < 1.0
                || self.progress(anim.leave_at, ENTER_MS) < 1.0
                || self.progress(anim.back_at, BACK_MS) < 1.0)
    }

    fn frame_interval(&self) -> Duration {
        let waiting = self.view.last_edit.is_some() && self.editor.modified
            || self
                .view
                .status_until
                .is_some_and(|until| until > Instant::now());
        Duration::from_millis(if self.transitioning() {
            16
        } else if self.ambient_motion() || (self.view.motion && waiting) {
            45
        } else {
            250
        })
    }

    /// Run autosave and message expiry without depending on a terminal.
    pub(crate) fn service_timers(&mut self, now: Instant) -> io::Result<bool> {
        let mut changed = false;
        if self.editor.modified
            && self.view.last_edit.is_some_and(|when| {
                now.checked_duration_since(when)
                    .is_some_and(|elapsed| elapsed >= Duration::from_millis(AUTOSAVE_MS))
            })
        {
            self.save_current()?;
            changed = true;
        }
        if self.view.status_until.is_some_and(|until| until <= now) {
            self.view.status_until = None;
            changed = true;
        }
        if self.settings.backup.enabled
            && self.backup.due(now, self.settings.backup.interval_seconds)
        {
            match self.commit_backup() {
                Ok(count) if count > 0 => self.set_status(format!("Git backup: {count} note(s)")),
                Ok(_) => {}
                Err(error) => {
                    self.backup.postpone(now);
                    self.set_status(format!("Git backup pending: {error}"));
                }
            }
            changed = true;
        }
        Ok(changed)
    }

    pub(crate) fn run(&mut self, terminal: &mut ratatui::DefaultTerminal) -> io::Result<()> {
        // A paste arrives whole, not as keys that would each be acted on.
        let _ = crossterm::execute!(io::stdout(), event::EnableBracketedPaste);
        let mut last_frame = Instant::now();
        let mut cursor_mode = None;
        let mut needs_draw = true;
        while !self.view.should_quit {
            let now = Instant::now();
            if self.ambient_motion() {
                self.view.anim.clock += (now - last_frame).as_secs_f64().min(0.1);
            }
            last_frame = now;
            let mode = (self.view.screen == Screen::Scriptorium && self.view.overlay.is_none())
                .then_some(self.editor.mode);
            if cursor_mode != Some(mode) {
                cursor_mode = Some(mode);
                set_cursor_shape(mode);
            }
            if needs_draw {
                let mut metrics = ui::ViewMetrics::default();
                terminal.draw(|frame| metrics = ui::draw_with_metrics(frame, self))?;
                if let Some(rows) = metrics.editor_rows {
                    self.view.view_rows = rows;
                }
                if let Some(width) = metrics.editor_width {
                    self.view.view_width = width;
                }
                if let Some(storeys) = metrics.graph_storeys {
                    self.view.graph_storeys = storeys;
                }
                self.view.help_hidden = metrics.help_hidden.unwrap_or(0);
                needs_draw = false;
                // A theme or a ui of the writer's own that panicked has
                // stopped drawing; say why.
                if let Some(trouble) =
                    crate::theme::plugin::trouble().or_else(crate::graph_ui::plugin::trouble)
                {
                    self.warn(trouble);
                    needs_draw = true;
                }
            }
            if event::poll(self.frame_interval())? {
                match event::read()? {
                    Event::Key(key)
                        if key.kind == KeyEventKind::Press || key.kind == KeyEventKind::Repeat =>
                    {
                        self.handle_key(key)?;
                        needs_draw = true;
                    }
                    Event::Paste(text) => {
                        self.handle_paste(&text);
                        needs_draw = true;
                    }
                    Event::Resize(_, _) => needs_draw = true,
                    _ => {}
                }
            }
            needs_draw |= self.service_timers(Instant::now())?;
            needs_draw |= self.transitioning()
                || self.ambient_motion()
                || self.view.last_edit.is_some() && self.editor.modified
                || self
                    .view
                    .status_until
                    .is_some_and(|until| until > Instant::now());
        }
        let _ = crossterm::execute!(
            io::stdout(),
            crossterm::cursor::SetCursorStyle::DefaultUserShape,
            event::DisableBracketedPaste
        );
        self.save_current()?;
        self.commit_backup().map_err(|error| {
            io::Error::other(format!("Notes saved; Git backup is pending: {error}"))
        })?;
        Ok(())
    }
}

/// A block in Normal mode, a thin bar while writing, an underline on the command line.
fn set_cursor_shape(mode: Option<Mode>) {
    use crossterm::cursor::SetCursorStyle;
    let style = match mode {
        Some(Mode::Insert) => SetCursorStyle::SteadyBar,
        Some(Mode::Command) => SetCursorStyle::SteadyUnderScore,
        Some(Mode::Normal | Mode::Visual) => SetCursorStyle::SteadyBlock,
        None => SetCursorStyle::DefaultUserShape,
    };
    let _ = crossterm::execute!(io::stdout(), style);
}
