use crate::{
    theme::{Config, PathStyle, CURSORS},
    Action,
};
use anyhow::Result;
use crossterm::event::{
    self, DisableMouseCapture, EnableMouseCapture, Event, KeyCode as Key, KeyEventKind,
    KeyModifiers, MouseButton, MouseEvent, MouseEventKind,
};
use ratatui::{
    layout::Rect,
    style::{Color, Stylize},
    text::Line,
    widgets::{Block, Clear, Paragraph, Wrap},
    Frame,
};
use std::{
    path::PathBuf,
    time::{Duration, Instant},
};
mod manage;
use manage::Manage;

const ROSE: Color = Color::Rgb(235, 142, 170);
const CREAM: Color = Color::Rgb(253, 225, 211);
const DIM: Color = Color::Rgb(171, 148, 156);
const RED: Color = Color::Rgb(143, 29, 45);
const REPO_BUTTON: usize = 27;
const AUTO_UPDATE: usize = 28;
const FIELD_COUNT: usize = 29;
const PATH_STYLES: [PathStyle; 4] = [
    PathStyle::Classic,
    PathStyle::Short,
    PathStyle::GitRoot,
    PathStyle::Hidden,
];
const GROUPS: [usize; 6] = [0, 1, 7, 13, 20, REPO_BUTTON];
const SLIDE: Duration = Duration::from_millis(180);
const FPS_LEFT: u16 = 15;
const FPS_RIGHT: u16 = 7;

#[derive(Default)]
struct Slider {
    auto_update: Option<Rect>,
    repo: Option<Rect>,
    track: Option<Rect>,
    dragging: bool,
}

impl Slider {
    fn mouse(&mut self, event: MouseEvent) -> Option<u8> {
        let track = self.track?;
        match event.kind {
            MouseEventKind::Down(MouseButton::Left) => {
                self.dragging = event.row == track.y
                    && (track.x - 9..track.right() + 3).contains(&event.column);
                if !self.dragging {
                    return None;
                }
            }
            MouseEventKind::Drag(MouseButton::Left) if self.dragging => (),
            MouseEventKind::Up(MouseButton::Left) if self.dragging => self.dragging = false,
            _ => return None,
        }
        let span = track.width - 1;
        let x = event.column.saturating_sub(track.x).min(span);
        Some(((10 * x + span / 2) / span) as u8)
    }
}
const MENU: [(&str, &str, &str); 2] = [
    ("manage", "Управление темой", "Manage theme"),
    ("settings", "Настроить оформление", "Edit preferences"),
];

#[derive(PartialEq, Clone, Copy)]
enum Page {
    Home,
    Settings,
    Info,
    Manage,
}
#[derive(Default)]
enum Repo {
    #[default]
    Idle,
    Confirm(PathBuf),
    Pulling(std::thread::JoinHandle<Result<bool>>),
    Message(String),
}
struct App {
    repo: Repo,
    help: bool,
    exit_choice: Option<ExitChoice>,
    cfg: Config,
    saved: Config,
    path: PathBuf,
    page: Page,
    cursor: usize,
    field: usize,
    input: String,
    text: String,
    scroll: u16,
    saved_at: Option<Instant>,
    fps_motion: Option<(Instant, f32)>,
    manage: Manage,
}

pub fn run(cfg: Config, path: PathBuf, action: Option<Action>) -> Result<()> {
    let page = match action {
        Some(Action::Settings | Action::Preview) => Page::Settings,
        _ => Page::Home,
    };
    let mut app = App {
        repo: match cfg.auto_update_repo.clone() {
            Some(root) => Repo::Pulling(std::thread::spawn(move || crate::update::pull(&root))),
            None => Repo::Idle,
        },
        help: false,
        exit_choice: None,
        saved: cfg.clone(),
        cfg,
        path,
        page,
        cursor: 0,
        field: 0,
        input: String::new(),
        text: String::new(),
        scroll: 0,
        saved_at: None,
        fps_motion: None,
        manage: Manage::default(),
    };
    let mut portrait = crate::portrait::Portrait::load()?;
    let mut term = ratatui::try_init()?;
    let start = Instant::now();
    let mut capture = false;
    let mut slider = Slider::default();
    let result = (|| -> Result<()> {
        loop {
            if capture != matches!(app.page, Page::Settings | Page::Manage) {
                if capture {
                    crossterm::execute!(std::io::stdout(), DisableMouseCapture)?;
                } else {
                    crossterm::execute!(std::io::stdout(), EnableMouseCapture)?;
                }
                capture = !capture;
            }
            if app
                .saved_at
                .is_some_and(|at| at.elapsed() >= Duration::from_secs(2))
            {
                app.saved_at = None;
            }
            let animate =
                !app.help && app.cfg.animation && matches!(app.page, Page::Home | Page::Settings);
            let fps = if app.cfg.fps > 0 {
                app.cfg.fps
            } else if app.page == Page::Settings {
                2
            } else {
                10
            };
            let now = start.elapsed().as_millis();
            let tick = if animate {
                (now * u128::from(fps) / 1000) as usize
            } else {
                0
            };
            if app.fps_motion.is_some_and(|(at, _)| at.elapsed() >= SLIDE) {
                app.fps_motion = None;
            }
            portrait.begin(&app.cfg);
            slider.track = None;
            slider.repo = None;
            slider.auto_update = None;
            if matches!(&app.repo,Repo::Pulling(job) if job.is_finished()) {
                if let Repo::Pulling(job) = std::mem::take(&mut app.repo) {
                    let msg = match job.join() {
                        Ok(Ok(true)) => app.cfg.tr(
                            "Репо обновлено · пересобери evn",
                            "Repo updated · rebuild evn",
                        ),
                        Ok(Ok(false)) => {
                            app.cfg.tr("Репозиторий актуален", "Repository up to date")
                        }
                        _ => app
                            .cfg
                            .tr("Ошибка git pull --ff-only", "git pull --ff-only failed"),
                    };
                    app.repo = Repo::Message(msg.into());
                }
            }
            term.draw(|f| app.render(f, tick, &mut portrait, &mut slider))?;
            if slider.track.is_none() {
                slider.dragging = false;
            }
            portrait.flush()?;
            if app.page == Page::Manage && app.manage.apply_if_ready(&app.cfg) {
                continue;
            }
            let mut wait = if animate {
                let next = ((tick as u128 + 1) * 1000).div_ceil(u128::from(fps));
                next.saturating_sub(start.elapsed().as_millis()).max(1)
            } else {
                1000
            };
            let pulling = matches!(app.repo, Repo::Pulling(_));
            if app.saved_at.is_some() || pulling {
                wait = wait.min(100);
            }
            if app.fps_motion.is_some() {
                wait = wait.min(16);
            }
            if (animate || pulling || app.saved_at.is_some() || app.fps_motion.is_some())
                && !event::poll(Duration::from_millis(wait as u64))?
            {
                continue;
            }
            let event = event::read()?;
            if let Event::Mouse(mouse) = event {
                if app.help {
                    continue;
                }
                if app.exit_choice.is_some() {
                    let size = term.size()?;
                    if size.width >= 40 && size.height >= 13 {
                        if let Some(choice) = ExitChoice::click(mouse, size.width, size.height) {
                            app.finish_settings(choice);
                        }
                    }
                } else if app.page == Page::Manage {
                    let size = term.size()?;
                    if size.width >= 40 && size.height >= 13 {
                        if let Some(key) = app.manage.mouse(mouse, size.width, size.height) {
                            app.key(key)?;
                        }
                    }
                } else if mouse.kind == MouseEventKind::Down(MouseButton::Left)
                    && slider
                        .repo
                        .is_some_and(|r| r.contains((mouse.column, mouse.row).into()))
                {
                    app.field = REPO_BUTTON;
                    app.key(if matches!(app.repo, Repo::Confirm(_)) {
                        Key::Char('y')
                    } else {
                        Key::Enter
                    })?;
                } else if mouse.kind == MouseEventKind::Down(MouseButton::Left)
                    && slider
                        .auto_update
                        .is_some_and(|r| r.contains((mouse.column, mouse.row).into()))
                {
                    app.field = AUTO_UPDATE;
                    app.key(Key::Char(' '))?;
                } else if let Some(value) = slider.mouse(mouse) {
                    app.field = 4;
                    app.fps_motion = None;
                    app.cfg.fps = value;
                }
            } else if let Event::Resize(..) = event {
                slider.dragging = false;
            } else if let Event::Key(k) = event {
                if k.kind == KeyEventKind::Release {
                    continue;
                }
                slider.dragging = false;
                if k.code == Key::Char('c') && k.modifiers.contains(KeyModifiers::CONTROL) {
                    break;
                }
                let size = term.size()?;
                if (size.width < 40 || size.height < 13)
                    && !matches!(k.code, Key::Esc | Key::Char('q'))
                {
                    continue;
                }
                match app.key(k.code) {
                    Ok(true) => break,
                    Ok(false) => (),
                    Err(e) => {
                        app.saved_at = None;
                        app.page = Page::Info;
                        app.text = format!("! {e:#}");
                        app.scroll = 0;
                    }
                }
            }
        }
        Ok(())
    })();
    let mouse_cleanup = if capture {
        crossterm::execute!(std::io::stdout(), DisableMouseCapture)
    } else {
        Ok(())
    };
    let cleanup = portrait.clear();
    ratatui::restore();
    mouse_cleanup?;
    result?;
    Ok(cleanup?)
}

#[derive(Clone, Copy, PartialEq)]
enum ExitChoice {
    Save,
    Discard,
}

impl ExitChoice {
    fn click(mouse: MouseEvent, width: u16, height: u16) -> Option<Self> {
        if mouse.kind != MouseEventKind::Down(MouseButton::Left) || mouse.row != height / 2 {
            return None;
        }
        match mouse.column.checked_sub(width / 2 - 16)? {
            0..=14 => Some(Self::Save),
            17..=31 => Some(Self::Discard),
            _ => None,
        }
    }

    fn render(self, f: &mut Frame, cfg: &Config, error: &str) {
        let area = f.area();
        let w = (area.width - 4).min(46);
        let x = area.width / 2 - w / 2;
        let y = area.height / 2 - 3;
        let bg = Color::Rgb(42, 26, 36);
        let rule = "─".repeat(usize::from(w - 2));
        for i in 0..7 {
            let frame = match i {
                0 => format!("╭{rule}╮"),
                6 => format!("╰{rule}╯"),
                _ => format!("│{}│", " ".repeat(usize::from(w - 2))),
            };
            f.render_widget(Line::from(frame).fg(ROSE).bg(bg), Rect::new(x, y + i, w, 1));
        }
        let row = |i| Rect::new(x + 1, y + i, w - 2, 1);
        let title = cfg.tr("Сохранить изменения?", "Save changes?");
        f.render_widget(Line::from(title).centered().fg(CREAM).bg(bg).bold(), row(1));
        let button = |choice, text: &str| {
            let label = format!("[{text:^13}]");
            if self == choice {
                label.fg(CREAM).bg(RED).bold()
            } else {
                label.fg(DIM).bg(bg)
            }
        };
        let buttons = Line::from(vec![
            button(Self::Save, cfg.tr("Сохранить", "Save")),
            "  ".bg(bg),
            button(Self::Discard, cfg.tr("Не сохранять", "Discard")),
        ]);
        f.render_widget(buttons, Rect::new(area.width / 2 - 16, y + 3, 32, 1));
        let hint = cfg.tr(
            "←→ Выбор · Enter · Esc Назад",
            "←→ Select · Enter · Esc Back",
        );
        f.render_widget(Line::from(hint).centered().fg(DIM).bg(bg), row(5));
        if !error.is_empty() {
            f.render_widget(Line::from(error).fg(ROSE).bg(bg).centered(), row(4));
        }
    }
}

impl App {
    fn finish_settings(&mut self, choice: ExitChoice) {
        if choice == ExitChoice::Save {
            if let Err(err) = self.cfg.save(&self.path) {
                self.text = format!("{}: {err}", self.cfg.tr("Ошибка записи", "Save failed"));
                return;
            }
            self.saved = self.cfg.clone();
        } else {
            self.cfg = self.saved.clone();
        }
        self.exit_choice = None;
        self.page = Page::Home;
        self.scroll = 0;
    }

    fn open(&mut self, index: usize) -> Result<()> {
        let remove = self.input == "/uninstall";
        self.scroll = 0;
        self.input.clear();
        self.cursor = index;
        self.page = match index {
            0 => {
                self.manage = Manage::new(&self.cfg, remove)?;
                Page::Manage
            }
            1 => Page::Settings,
            _ => unreachable!(),
        };
        Ok(())
    }
    fn key(&mut self, k: Key) -> Result<bool> {
        if k == Key::F(1) {
            self.help = !self.help;
            return Ok(false);
        }
        if self.help {
            if k == Key::Esc {
                self.help = false;
            }
            return Ok(false);
        }
        self.saved_at = None;
        if let Some(choice) = self.exit_choice {
            match k {
                Key::Left => self.exit_choice = Some(ExitChoice::Save),
                Key::Right => self.exit_choice = Some(ExitChoice::Discard),
                Key::Enter => self.finish_settings(choice),
                Key::Esc => self.exit_choice = None,
                _ => (),
            }
            return Ok(false);
        }
        if self.page == Page::Settings {
            if matches!(self.repo, Repo::Confirm(_)) {
                if let Repo::Confirm(root) = std::mem::take(&mut self.repo) {
                    if matches!(k, Key::Char('y' | 'Y' | 'д' | 'Д')) {
                        self.repo =
                            Repo::Pulling(std::thread::spawn(move || crate::update::pull(&root)));
                    }
                }
                return Ok(false);
            }
            if matches!(self.repo, Repo::Message(_)) {
                self.repo = Repo::Idle;
            }
            if self.field == REPO_BUTTON && matches!(k, Key::Enter | Key::Char(' ')) {
                if !matches!(self.repo, Repo::Idle) {
                    return Ok(false);
                }
                let root = self
                    .cfg
                    .auto_update_repo
                    .clone()
                    .map(Ok)
                    .unwrap_or_else(crate::update::repository);
                self.repo = match root.and_then(|path| {
                    crate::update::check_repo(&path)?;
                    Ok(path)
                }) {
                    Ok(path) => Repo::Confirm(path),
                    Err(e) => Repo::Message(
                        match e.to_string().as_str() {
                            "Local changes" => self
                                .cfg
                                .tr("Есть локальные изменения", "Local changes detected"),
                            "Expected main" => self.cfg.tr("Переключись на main", "Switch to main"),
                            _ => self
                                .cfg
                                .tr("Укажи путь в EVN_REPO", "Set EVN_REPO to the repo path"),
                        }
                        .into(),
                    ),
                };
                return Ok(false);
            }
            if self.field == AUTO_UPDATE
                && matches!(k, Key::Left | Key::Right | Key::Enter | Key::Char(' '))
            {
                if self.cfg.auto_update_repo.is_some() {
                    self.cfg.auto_update_repo = None;
                } else {
                    match crate::update::repository() {
                        Ok(root) => self.cfg.auto_update_repo = Some(root),
                        Err(_) => {
                            self.repo = Repo::Message(
                                self.cfg
                                    .tr("Укажи путь в EVN_REPO", "Set EVN_REPO to the repo path")
                                    .into(),
                            )
                        }
                    }
                }
                return Ok(false);
            }
        }
        if self.page == Page::Manage && k != Key::Char('q') {
            if self.manage.key(k, &self.cfg) {
                self.page = Page::Home;
            }
            return Ok(false);
        }
        if k == Key::Esc {
            if !self.input.is_empty() {
                self.input.clear()
            } else if self.page == Page::Settings && self.cfg != self.saved {
                self.exit_choice = Some(ExitChoice::Save);
                self.text.clear();
            } else {
                self.page = Page::Home;
                self.cfg = self.saved.clone();
                self.scroll = 0
            }
            return Ok(false);
        }
        if !self.input.is_empty() {
            match k {
                Key::Backspace => {
                    self.input.pop();
                }
                Key::Char(c) if c.is_ascii_alphabetic() && self.input.len() < 16 => {
                    self.input.push(c)
                }
                Key::Tab => {
                    if let Some(item) = MENU
                        .iter()
                        .find(|item| item.0.starts_with(&self.input[1..]))
                    {
                        self.input = format!("/{}", item.0)
                    }
                }
                Key::Enter => {
                    if matches!(self.input.as_str(), "/install" | "/uninstall") {
                        self.open(0)?
                    } else if let Some(i) = MENU.iter().position(|item| item.0 == &self.input[1..])
                    {
                        self.open(i)?
                    }
                }
                _ => (),
            }
            return Ok(false);
        }
        if k == Key::Char('q') {
            return Ok(true);
        }
        match self.page {
            Page::Home => match k {
                Key::Up => self.cursor = (self.cursor + MENU.len() - 1) % MENU.len(),
                Key::Down => self.cursor = (self.cursor + 1) % MENU.len(),
                Key::Char('/') => self.input.push('/'),
                Key::Enter => self.open(self.cursor)?,
                _ => (),
            },
            Page::Settings => match k {
                Key::End => self.field = AUTO_UPDATE,
                Key::Home => self.field = 0,
                Key::Up => self.field = (self.field + FIELD_COUNT - 1) % FIELD_COUNT,
                Key::Down => self.field = (self.field + 1) % FIELD_COUNT,
                Key::Right | Key::Char(' ') | Key::Enter => self.change(1),
                Key::Left => self.change(-1),
                Key::Char('r') => self.cfg = Config::default(),
                Key::Char('s' | 'a') => {
                    self.cfg.save(&self.path)?;
                    self.saved = self.cfg.clone();
                    self.text = if k == Key::Char('s') {
                        self.cfg.tr("Сохранено", "Saved")
                    } else if self.cfg.update_installed().map_err(|e| {
                        anyhow::anyhow!(
                            "{}: {e}",
                            self.cfg
                                .tr("Сохранено. Ошибка применения", "Saved. Apply failed")
                        )
                    })? {
                        self.cfg.tr("Сохранено и применено", "Saved and applied")
                    } else {
                        self.cfg
                            .tr("Сохранено · нет установки", "Saved · nothing installed")
                    }
                    .into();
                    self.saved_at = Some(Instant::now());
                }
                _ => (),
            },
            _ => match k {
                Key::Up => self.scroll = self.scroll.saturating_sub(1),
                Key::Down => self.scroll = self.scroll.saturating_add(1),
                Key::Char('n') | Key::Enter => self.page = Page::Home,
                _ => (),
            },
        }
        Ok(false)
    }
    fn change(&mut self, d: i16) {
        if self.field == 4 && self.cfg.animation {
            self.fps_motion = Some((Instant::now(), self.fps_position()));
        }
        let c = &mut self.cfg;
        let step = |n: u8, low, high| (n as i16 + d).clamp(low, high) as u8;
        match self.field {
            0 => c.ru = !c.ru,
            1 => c.animation = !c.animation,
            2 => c.pixel_perfect = !c.pixel_perfect,
            3 => c.scale = (i16::from(c.scale) + d).rem_euclid(7) as u8,
            4 => c.fps = step(c.fps, 0, 10),
            5 => c.smoothing = !c.smoothing,
            6 => c.hd = !c.hd,
            7 => c.opacity = step(c.opacity, 20, 100),
            8 => c.blur = !c.blur,
            9 => c.font = step(c.font, 8, 32),
            10 => c.padding = step(c.padding, 0, 40),
            11 => c.cursor = (c.cursor as i16 + d).rem_euclid(3) as u8,
            12 => c.blink = !c.blink,
            13 => c.user = !c.user,
            14 => {
                let i = PATH_STYLES.iter().position(|&p| p == c.path_style).unwrap();
                c.path_style =
                    PATH_STYLES[(i as i16 + d).rem_euclid(PATH_STYLES.len() as i16) as usize];
            }
            15 => c.branch = !c.branch,
            16 => c.git = !c.git,
            17 => c.time = !c.time,
            18 => c.duration = !c.duration,
            19 => c.seconds = step(c.seconds, 1, 60),
            20 => c.opencode.enabled = !c.opencode.enabled,
            21 => c.opencode.animation = !c.opencode.animation,
            22 => c.opencode.fps = step(c.opencode.fps, 0, 12),
            23 => {
                c.opencode.brightness =
                    (i16::from(c.opencode.brightness) + 5 * d).clamp(10, 100) as u8
            }
            24 => c.opencode.auto_layout = !c.opencode.auto_layout,
            25 => c.opencode.pixel_perfect = !c.opencode.pixel_perfect,
            26 => c.opencode.pause_on_blur = !c.opencode.pause_on_blur,
            REPO_BUTTON => (),
            _ => unreachable!(),
        }
    }
    fn fps_position(&self) -> f32 {
        let target = f32::from(self.cfg.fps);
        if let Some((at, from)) = self.fps_motion {
            let t = (at.elapsed().as_secs_f32() / SLIDE.as_secs_f32()).min(1.);
            target + (from - target) * (1. - t).powi(3)
        } else {
            target
        }
    }
    fn fps_line(&self, value: &str, width: u16, active: bool) -> Line<'static> {
        let len = usize::from(width - FPS_LEFT - FPS_RIGHT);
        let position = (self.fps_position() / 10. * (len - 1) as f32).round() as usize;
        let color = if active { ROSE } else { CREAM };
        let original = self.cfg.tr("Исходный", "Original");
        Line::from(vec![
            format!("{} FPS ", if active { "❯" } else { " " }).fg(color),
            format!("{original} ").fg(if self.cfg.fps == 0 { color } else { DIM }),
            "━".repeat(position).fg(ROSE),
            "●".fg(CREAM),
            "─".repeat(len - 1 - position).fg(DIM),
            " 10".fg(if self.cfg.fps == 10 { color } else { DIM }),
            format!(
                "{:>4}",
                if (1..10).contains(&self.cfg.fps) {
                    value
                } else {
                    ""
                }
            )
            .fg(color),
        ])
    }
    fn render(
        &mut self,
        f: &mut Frame,
        t: usize,
        portrait: &mut crate::portrait::Portrait,
        slider: &mut Slider,
    ) {
        let a = f.area();
        let c = &self.cfg;
        let tr = |r, e| c.tr(r, e);
        if a.width < 40 || a.height < 13 {
            f.render_widget(
                Paragraph::new(tr("Увеличь окно до 40 × 13", "Resize to 40 × 13")).fg(ROSE),
                a,
            );
            return;
        }
        let framed = matches!(self.page, Page::Home | Page::Settings | Page::Manage);
        let inset = if framed { 2 } else { 0 };
        let w = if framed {
            a.width - if a.width >= 52 { 10 } else { 6 }
        } else {
            a.width.min(84) - 2
        };
        let h = a.height - 2 * inset;
        let x = (a.width - w) / 2;
        let row = |y| Rect::new(x, inset + y, w, 1);
        let back = tr("Esc  Назад", "Esc  Back");
        match self.page {
            Page::Home => {
                let spacing = if h < 22 { 7 } else { 8 };
                let rows = h.saturating_sub(spacing).min(30);
                let top = 1 + h.saturating_sub(rows + spacing) / 2;
                let art = Rect::new(0, inset + top, a.width, if rows >= 4 { rows } else { 0 });
                portrait.home(f, a, art, t);
                let y = top + rows;
                let gap = if h < 11 {
                    0
                } else if h < 22 {
                    1
                } else {
                    2
                };
                if gap > 0 {
                    f.render_widget(
                        Line::from("❀  Evernight  ❀").bold().fg(ROSE).centered(),
                        row(y),
                    );
                }
                for (i, (cmd, ru, en)) in MENU.iter().enumerate() {
                    let selected = if self.input.is_empty() {
                        self.cursor == i
                    } else {
                        cmd.starts_with(&self.input[1..])
                    };
                    let line = Line::from(vec![
                        format!("{} /{cmd:<11}", if selected { "❯" } else { " " }).fg(ROSE),
                        tr(ru, en).fg(if selected { CREAM } else { DIM }),
                    ]);
                    f.render_widget(
                        if selected { line.bold() } else { line },
                        Rect::new(a.width / 2 - 17, inset + y + gap + i as u16, 34, 1),
                    );
                }
                let hint = if self.input.is_empty() && w < 51 {
                    tr(
                        "↑↓ · Enter · / · F1 Справка · q",
                        "↑↓ · Enter · / · F1 Help · q",
                    )
                } else if self.input.is_empty() {
                    tr(
                        "↑↓ Выбор · Enter · / Команда · F1 Справка · q Выход",
                        "↑↓ Select · Enter · / Command · F1 Help · q Quit",
                    )
                } else {
                    "Tab · Enter · Esc"
                };
                f.render_widget(Line::from(hint).centered().fg(DIM), row(h - 2));
                f.render_widget(
                    Line::from(vec![
                        "evernight ❯ ".fg(ROSE),
                        self.input.as_str().fg(CREAM),
                        "▏".fg(ROSE),
                    ]),
                    row(h - 1),
                );
            }
            Page::Settings => {
                let compact = a.width < 56;
                let (path_label, path_preview) = match c.path_style {
                    PathStyle::Classic => (
                        tr("Обычный", "Classic"),
                        if compact { "~/p" } else { "~/c/proj/src" },
                    ),
                    PathStyle::Short => (
                        tr("Сокращённый", "Short"),
                        if compact { "…/p/s" } else { "…/proj/src" },
                    ),
                    PathStyle::GitRoot => (
                        tr("От корня Git", "Git root"),
                        if compact { "p/s" } else { "proj/src" },
                    ),
                    PathStyle::Hidden => (tr("Скрытый", "Hidden"), ""),
                };
                let mut spans = vec![];
                for (enabled, name, bg) in [
                    (c.user, "user", Color::Rgb(111, 36, 56)),
                    (!path_preview.is_empty(), path_preview, RED),
                    (c.branch, " main", Color::Rgb(150, 57, 78)),
                    (
                        c.time,
                        if compact { "12:34" } else { "❀ 12:34" },
                        Color::Rgb(144, 57, 71),
                    ),
                ] {
                    if enabled {
                        spans.extend(["".fg(bg), name.fg(CREAM).bg(bg), " ".fg(bg)])
                    }
                    if name == " main" {
                        if c.git {
                            spans.push("!1 ".fg(ROSE))
                        }
                        if c.duration {
                            spans.push(format!("{}s ", c.seconds + 1).fg(CREAM))
                        }
                    }
                }
                spans.push("❯".fg(ROSE));
                let switch = |v| {
                    if v {
                        tr("вкл", "on").to_owned()
                    } else {
                        tr("выкл", "off").to_owned()
                    }
                };
                let fields: [(&str, String); FIELD_COUNT] = [
                    (tr("Язык", "Language"), tr("RU", "EN").into()),
                    (tr("Анимация", "Animation"), switch(c.animation)),
                    ("Pixel Perfect", switch(c.pixel_perfect)),
                    (
                        tr("Масштаб", "Scale"),
                        if c.scale == 0 {
                            tr("Авто", "Auto").into()
                        } else {
                            format!("×{}", c.scale)
                        },
                    ),
                    (
                        "FPS",
                        if c.fps == 0 {
                            tr("Исходный", "Original").into()
                        } else {
                            c.fps.to_string()
                        },
                    ),
                    (tr("Сглаживание", "Smoothing"), switch(c.smoothing)),
                    (
                        tr("Стиль меню", "Menu style"),
                        if c.hd { "HD" } else { "Pixel Art" }.into(),
                    ),
                    (tr("Непрозрачность", "Opacity"), format!("{}%", c.opacity)),
                    (tr("Размытие", "Blur"), switch(c.blur)),
                    (tr("Шрифт", "Font size"), c.font.to_string()),
                    (tr("Отступ", "Padding"), c.padding.to_string()),
                    (tr("Курсор", "Cursor"), CURSORS[c.cursor as usize].into()),
                    (tr("Мигание", "Blink"), switch(c.blink)),
                    (tr("Имя", "Username"), switch(c.user)),
                    (tr("Формат пути", "Path style"), path_label.into()),
                    ("Git branch", switch(c.branch)),
                    ("Git status", switch(c.git)),
                    (tr("Время", "Time"), switch(c.time)),
                    (tr("Длительность", "Duration"), switch(c.duration)),
                    (tr("Порог", "Threshold"), format!("{}s", c.seconds)),
                    (
                        tr("Живой фон", "Live background"),
                        switch(c.opencode.enabled),
                    ),
                    (tr("Анимация", "Animation"), switch(c.opencode.animation)),
                    (
                        "FPS",
                        if c.opencode.fps == 0 {
                            tr("Исходный", "Original").into()
                        } else {
                            c.opencode.fps.to_string()
                        },
                    ),
                    (
                        tr("Яркость", "Brightness"),
                        format!("{}%", c.opencode.brightness),
                    ),
                    (
                        tr("Масштаб", "Layout"),
                        if c.opencode.auto_layout {
                            tr("Авто", "Auto")
                        } else {
                            tr("Обрезка", "Crop")
                        }
                        .into(),
                    ),
                    ("Pixel Perfect", switch(c.opencode.pixel_perfect)),
                    (
                        tr("Пауза без фокуса", "Pause on blur"),
                        switch(c.opencode.pause_on_blur),
                    ),
                    (
                        tr("Обновить репозиторий", "Update repository"),
                        String::new(),
                    ),
                    (
                        tr("Автообновление", "Auto-update"),
                        switch(c.auto_update_repo.is_some()),
                    ),
                ];
                let side = a.width >= 70;
                let total = FIELD_COUNT + GROUPS.len();
                let panel_h = (h - 6).min(if side {
                    total as u16
                } else {
                    total as u16 + 16
                });
                let panel_w = a.width.min(if side { 80 } else { 52 });
                let panel = Rect::new(
                    (a.width - panel_w) / 2,
                    inset + 1 + (h - 6 - panel_h) / 2,
                    panel_w,
                    panel_h,
                );
                let above = if !side && panel_h >= 16 {
                    ((panel_h - 2) / 2).min(16)
                } else {
                    0
                };
                let available = panel_h - above;
                // A clipped group keeps its heading as the list scrolls.
                let mut first = 0;
                let last = if self.field == REPO_BUTTON {
                    AUTO_UPDATE
                } else {
                    self.field
                };
                while last - first + 2 + GROUPS.iter().filter(|&&g| g > first && g <= last).count()
                    > available as usize
                {
                    first += 1;
                }
                let mut line_y = panel.y + above + available.saturating_sub(total as u16) / 2;
                let list_width = (a.width - 4).min(40);
                let list_x = if side {
                    panel.right() - 44
                } else {
                    (a.width - list_width) / 2
                };
                let image_rows = if side {
                    panel_h.min((panel_w - 46) / 2)
                } else {
                    above
                };
                let image = if side {
                    Rect::new(
                        panel.x + 2,
                        panel.y + (panel_h - image_rows) / 2,
                        image_rows * 2,
                        image_rows,
                    )
                } else {
                    Rect::new(
                        a.width / 2 - image_rows,
                        panel.y,
                        image_rows * 2,
                        image_rows,
                    )
                };
                portrait.draw(f, a, image, t);
                f.render_widget(
                    Line::from(spans).centered(),
                    Rect::new(2, inset + h - 5, a.width - 4, 1),
                );
                f.render_widget(
                    Line::from(format!(
                        "Ghostty  ·  {}%  ·  {} pt  ·  {}",
                        c.opacity, c.font, CURSORS[c.cursor as usize]
                    ))
                    .centered()
                    .fg(DIM),
                    row(h - 4),
                );
                for (i, (name, val)) in fields.iter().enumerate().skip(first) {
                    if line_y >= panel.bottom() {
                        break;
                    }
                    if i == first || GROUPS.contains(&i) {
                        if line_y + 1 >= panel.bottom() {
                            break;
                        }
                        let group = match i {
                            0 => tr("Интерфейс", "Interface"),
                            1..=6 => tr("Графика", "Graphics"),
                            7..=12 => "Ghostty",
                            13..=19 => "Starship",
                            20..=26 => "OpenCode",
                            _ => tr("Обновления", "Updates"),
                        };
                        let rule = "─".repeat(list_width as usize - group.chars().count() - 4);
                        f.render_widget(
                            Line::from(vec![format!("✦ {group} ").bold().fg(ROSE), rule.fg(RED)]),
                            Rect::new(list_x, line_y, list_width, 1),
                        );
                        line_y += 1;
                    }
                    let active = i == self.field;
                    if i == AUTO_UPDATE {
                        slider.auto_update = Some(Rect::new(list_x, line_y, list_width, 1));
                    }
                    let line = if i == REPO_BUTTON {
                        let label = match self.repo {
                            Repo::Pulling(_) => tr("Обновление…", "Updating…").to_string(),
                            Repo::Confirm(_) => "[ y · git pull --ff-only ]".to_string(),
                            _ => format!("[ {name} ]"),
                        };
                        slider.repo = Some(Rect::new(list_x, line_y, list_width, 1));
                        Line::from(format!("{} {label}", if active { "❯" } else { " " }))
                            .fg(if active { ROSE } else { CREAM })
                            .bold()
                    } else if i == 4 {
                        slider.track = Some(Rect::new(
                            list_x + FPS_LEFT,
                            line_y,
                            list_width - FPS_LEFT - FPS_RIGHT,
                            1,
                        ));
                        self.fps_line(val, list_width, active)
                    } else {
                        let value_width = val.chars().count().max(9);
                        let len = list_width as usize - 6 - value_width;
                        Line::from(format!(
                            "{} {name:<len$}‹ {val:^value_width$} ›",
                            if active { "❯" } else { " " }
                        ))
                        .fg(if active { ROSE } else { CREAM })
                    };
                    f.render_widget(line, Rect::new(list_x, line_y, list_width, 1));
                    line_y += 1;
                }
                f.render_widget(
                    Line::from(if w < 38 {
                        tr("← → · s Сохранить · r Сброс", "← → · s Save · r Reset")
                    } else {
                        tr(
                            "← → Изменить · s Сохранить · r Сброс",
                            "← → Change · s Save · r Reset",
                        )
                    })
                    .fg(ROSE),
                    row(h - 2),
                );
                f.render_widget(
                    Line::from(tr(
                        "a Сохранить и применить · Esc",
                        "a Save and apply · Esc Back",
                    ))
                    .fg(DIM),
                    row(h - 1),
                );
                if let Some(at) = self.saved_at {
                    let frame = if c.animation {
                        at.elapsed().as_millis() / 100
                    } else {
                        6
                    };
                    let mark = match frame {
                        0 => "·",
                        1 => "◜",
                        2 => "◠",
                        3 => "◝",
                        _ => "✓",
                    };
                    let glow = match frame {
                        4 | 5 => "✦",
                        6 | 7 => "·",
                        _ => " ",
                    };
                    let color = if (2..18).contains(&frame) { ROSE } else { DIM };
                    f.render_widget(
                        Line::from(format!("{glow} {mark} {} {glow}", self.text))
                            .bold()
                            .fg(color)
                            .centered(),
                        row(h - 3),
                    );
                } else {
                    let label = match &self.repo {
                        Repo::Idle if self.field == AUTO_UPDATE => {
                            tr("Репозиторий при запуске · s", "Repo at startup · s to save")
                        }
                        Repo::Idle => "",
                        Repo::Confirm(root) => {
                            f.render_widget(Clear, row(h - 4));
                            f.render_widget(
                                Line::from(root.to_string_lossy().to_string())
                                    .fg(CREAM)
                                    .centered(),
                                row(h - 4),
                            );
                            tr("y Подтвердить · Esc Отмена", "y Confirm · Esc Cancel")
                        }
                        Repo::Pulling(_) => tr("Обновление репозитория…", "Updating repository…"),
                        Repo::Message(msg) => msg.as_str(),
                    };
                    f.render_widget(Line::from(label).fg(ROSE).centered(), row(h - 3));
                }
            }
            Page::Manage => {
                portrait.home(f, a, Rect::default(), 0);
                self.manage.render(f, c);
            }
            Page::Info => {
                f.render_widget(
                    Paragraph::new(self.text.as_str())
                        .wrap(Wrap { trim: false })
                        .scroll((self.scroll, 0))
                        .fg(CREAM),
                    Rect::new(x, 2, w, h - 4),
                );
                f.render_widget(Line::from(back).fg(ROSE), row(h - 1));
            }
        }
        // Paint text after the full-window background in half-block terminals.
        f.render_widget(
            Line::from(vec![
                "evernight".fg(ROSE).bold(),
                " · terminal theme".fg(DIM),
            ]),
            row(0),
        );
        f.render_widget(
            Line::from(concat!("v", env!("CARGO_PKG_VERSION")))
                .right_aligned()
                .fg(DIM),
            row(0),
        );
        if let Some(choice) = self.exit_choice {
            slider.track = None;
            choice.render(f, c, &self.text);
        }
        if self.help {
            let width = a.width.min(46);
            let area = Rect::new((a.width - width) / 2, (a.height - 13) / 2, width, 13);
            let lines = [
                tr("↑↓ Выбор · Enter Открыть", "↑↓ Select · Enter Open"),
                tr("/ Команда · Tab Дополнить", "/ Command · Tab Complete"),
                tr("Esc Назад · q Выход", "Esc Back · q Quit"),
                "/manage",
                tr(
                    "Tab Действие · Пробел Отметить",
                    "Tab Action · Space Toggle",
                ),
                tr("PgUp/PgDn Прокрутить изменения", "PgUp/PgDn Scroll changes"),
                "/settings",
                tr("← → Изменить · r Сбросить", "← → Change · r Reset"),
                tr(
                    "s Сохранить · a Сохранить и применить",
                    "s Save · a Save and apply",
                ),
                tr("End Раздел «Обновления»", "End Updates section"),
                tr("F1 / Esc Закрыть", "F1 / Esc Close"),
            ];
            let body = lines
                .into_iter()
                .map(|s| {
                    let line = Line::from(s).centered();
                    if matches!(s, "/manage" | "/settings") || s.starts_with("F1") {
                        line.fg(ROSE).bold()
                    } else {
                        line.fg(CREAM)
                    }
                })
                .collect::<Vec<_>>();
            f.render_widget(Clear, area);
            f.render_widget(
                Paragraph::new(body).block(
                    Block::bordered()
                        .fg(ROSE)
                        .bg(Color::Rgb(25, 6, 16))
                        .title(tr(" Справка ", " Help ")),
                ),
                area,
            );
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn fps_drag() {
        use MouseEventKind::{Down, Drag, Up};
        let mut slider = Slider {
            auto_update: None,
            repo: None,
            track: Some(Rect::new(25, 8, 18, 1)),
            dragging: false,
        };
        let mut input = |kind, column, row| {
            slider.mouse(MouseEvent {
                kind,
                column,
                row,
                modifiers: KeyModifiers::NONE,
            })
        };
        let left = MouseButton::Left;
        assert_eq!(input(Down(left), 25, 7), None);
        assert_eq!(input(Drag(left), 35, 8), None);
        assert_eq!(input(Down(left), 16, 8), Some(0));
        assert_eq!(input(Drag(left), 34, 9), Some(5));
        assert_eq!(input(Drag(left), 60, 9), Some(10));
        assert_eq!(input(Up(left), 0, 9), Some(0));
        assert_eq!(input(Drag(left), 42, 8), None);
        assert_eq!(input(Down(left), 44, 8), Some(10));
    }
    #[test]
    fn menu_and_drafts() -> Result<()> {
        let tmp = tempfile::tempdir()?;
        let cfg = Config::default();
        let mut app = App {
            repo: Repo::Idle,
            help: false,
            exit_choice: None,
            saved: cfg.clone(),
            cfg,
            path: tmp.path().join("config.toml"),
            page: Page::Home,
            cursor: 0,
            field: 0,
            input: String::new(),
            text: String::new(),
            scroll: 0,
            saved_at: None,
            fps_motion: None,
            manage: Manage::default(),
        };
        app.key(Key::Up)?;
        assert_eq!(app.cursor, 1);
        app.key(Key::Down)?;
        assert_eq!(app.cursor, 0);
        for c in "/set".chars() {
            app.key(Key::Char(c))?;
        }
        app.key(Key::F(1))?;
        assert!(app.help);
        app.key(Key::Enter)?;
        app.key(Key::Esc)?;
        assert!(!app.help && app.input == "/set");
        app.key(Key::Tab)?;
        app.key(Key::Enter)?;
        assert!(app.page == Page::Settings);
        app.key(Key::Down)?;
        app.key(Key::Right)?;
        assert!(!app.cfg.animation);
        app.key(Key::F(1))?;
        app.key(Key::Right)?;
        app.key(Key::F(1))?;
        assert!(!app.help && !app.cfg.animation && app.field == 1);
        app.key(Key::Esc)?;
        assert!(app.exit_choice == Some(ExitChoice::Save));
        app.key(Key::Esc)?;
        assert!(app.page == Page::Settings && !app.cfg.animation);
        app.key(Key::Esc)?;
        app.key(Key::Right)?;
        app.key(Key::Enter)?;
        assert!(app.cfg.animation && !app.path.exists());
        app.key(Key::Enter)?;
        app.key(Key::Right)?;
        app.key(Key::Char('s'))?;
        assert!(app.page == Page::Settings && app.saved_at.is_some());
        assert_eq!(app.field, 1);
        assert!(!Config::load(&app.path)?.animation);
        app.field = 3;
        app.key(Key::Left)?;
        assert_eq!(app.cfg.scale, 6);
        app.key(Key::Right)?;
        assert_eq!(app.cfg.scale, 0);
        app.key(Key::Esc)?;
        assert!(app.page == Page::Home && app.exit_choice.is_none());
        app.key(Key::Enter)?;
        app.cfg.animation = true;
        app.field = 4;
        app.key(Key::Right)?;
        assert_eq!(app.cfg.fps, 1);
        assert!(app.fps_motion.is_some());
        for _ in 0..12 {
            app.key(Key::Right)?;
        }
        assert_eq!(app.cfg.fps, 10);
        app.field = 14;
        app.key(Key::Left)?;
        assert_eq!(app.cfg.path_style, PathStyle::Hidden);
        for style in [PathStyle::Classic, PathStyle::Short, PathStyle::GitRoot] {
            app.key(Key::Right)?;
            assert_eq!(app.cfg.path_style, style);
        }
        app.key(Key::Esc)?;
        app.key(Key::Enter)?;
        assert!(app.page == Page::Home);
        assert_eq!(Config::load(&app.path)?, app.cfg);
        Ok(())
    }
}
