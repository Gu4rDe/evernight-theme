use crate::{
    theme::{Config, CURSORS},
    Action, Options,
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
    widgets::{Paragraph, Wrap},
    Frame,
};
use std::{
    path::PathBuf,
    time::{Duration, Instant},
};

const ROSE: Color = Color::Rgb(235, 142, 170);
const CREAM: Color = Color::Rgb(253, 225, 211);
const DIM: Color = Color::Rgb(171, 148, 156);
const RED: Color = Color::Rgb(143, 29, 45);
const FIELD_COUNT: usize = 19;
const GROUPS: [usize; 4] = [0, 1, 7, 13];
const SLIDE: Duration = Duration::from_millis(180);
const FPS_LEFT: u16 = 15;
const FPS_RIGHT: u16 = 7;

#[derive(Default)]
struct Slider {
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
const MENU: [(&str, &str, &str); 5] = [
    ("install", "Установить тему", "Install theme"),
    ("settings", "Настроить оформление", "Edit preferences"),
    ("status", "Проверить установку", "Check installation"),
    ("uninstall", "Восстановить файлы", "Restore originals"),
    ("help", "Справка", "Help"),
];

#[derive(PartialEq, Clone, Copy)]
enum Page {
    Home,
    Settings,
    Info,
    Confirm(bool),
}
struct App {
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
}

pub fn run(cfg: Config, path: PathBuf, action: Option<Action>) -> Result<()> {
    let page = match action {
        Some(Action::Settings | Action::Preview) => Page::Settings,
        _ => Page::Home,
    };
    let mut app = App {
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
    };
    let mut portrait = crate::portrait::Portrait::load()?;
    let mut term = ratatui::try_init()?;
    let start = Instant::now();
    let mut capture = false;
    let mut slider = Slider::default();
    let result = (|| -> Result<()> {
        loop {
            if capture != (app.page == Page::Settings) {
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
            let animate = app.cfg.animation && matches!(app.page, Page::Home | Page::Settings);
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
            term.draw(|f| app.render(f, tick, &mut portrait, &mut slider))?;
            if slider.track.is_none() {
                slider.dragging = false;
            }
            portrait.flush()?;
            let mut wait = if animate {
                let next = ((tick as u128 + 1) * 1000).div_ceil(u128::from(fps));
                next.saturating_sub(start.elapsed().as_millis()).max(1)
            } else {
                1000
            };
            if app.saved_at.is_some() {
                wait = wait.min(100);
            }
            if app.fps_motion.is_some() {
                wait = wait.min(16);
            }
            if (animate || app.saved_at.is_some() || app.fps_motion.is_some())
                && !event::poll(Duration::from_millis(wait as u64))?
            {
                continue;
            }
            let event = event::read()?;
            if let Event::Mouse(mouse) = event {
                if let Some(value) = slider.mouse(mouse) {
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

impl App {
    fn open(&mut self, index: usize) -> Result<()> {
        self.scroll = 0;
        self.input.clear();
        self.cursor = index;
        let tr = |r, e| self.cfg.tr(r, e);
        self.page = match index {
            0 | 3 => {
                let remove = index == 3;
                let plan = self.cfg.manage(remove, &Options::default(), true)?;
                self.text = if remove {
                    tr("Восстановить исходные файлы?", "Restore original files?").to_string()
                } else {
                    tr(
                        "Установить копии для Ghostty и Starship? Ссылки заменятся копиями.",
                        "Install Ghostty and Starship copies? Links will become copies.",
                    )
                    .to_string()
                };
                self.text += &format!("\n\n{plan}");
                Page::Confirm(remove)
            }
            1 => Page::Settings,
            2 => {
                self.text = self.cfg.status()?.1;
                Page::Info
            }
            _ => {
                self.text=tr("↑ ↓  Выбор   Enter  Открыть   Esc  Назад   q  Выход\n\nВведи / и название команды или нажми Tab для дополнения.\n\nВ настройках: ← → изменить, s сохранить, r сбросить. После сохранения выбери /install для применения темы. Перезапусти терминал.\n\nУдаление восстанавливает только файлы с резервными копиями Evernight.",
                "↑ ↓  Select   Enter  Open   Esc  Back   q  Quit\n\nType / followed by a command. Tab completes the name.\n\nSettings: ← → change, s save, r reset. Use /install after saving to apply the theme. Restart the terminal.\n\nUninstall restores only files managed by Evernight.").into();
                Page::Info
            }
        };
        Ok(())
    }
    fn key(&mut self, k: Key) -> Result<bool> {
        self.saved_at = None;
        if k == Key::Esc {
            if !self.input.is_empty() {
                self.input.clear()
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
                    if let Some(i) = MENU.iter().position(|item| item.0 == &self.input[1..]) {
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
                Key::Up => self.field = (self.field + FIELD_COUNT - 1) % FIELD_COUNT,
                Key::Down => self.field = (self.field + 1) % FIELD_COUNT,
                Key::Right | Key::Char(' ') | Key::Enter => self.change(1),
                Key::Left => self.change(-1),
                Key::Char('r') => self.cfg = Config::default(),
                Key::Char('s') => {
                    self.cfg.save(&self.path)?;
                    self.saved = self.cfg.clone();
                    self.saved_at = Some(Instant::now());
                }
                _ => (),
            },
            Page::Confirm(remove) if matches!(k, Key::Char('y' | 'Y' | 'д')) => {
                self.scroll = 0;
                self.page = Page::Info;
                self.text = self.cfg.manage(remove, &Options::default(), false)?;
            }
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
            14 => c.branch = !c.branch,
            15 => c.git = !c.git,
            16 => c.time = !c.time,
            17 => c.duration = !c.duration,
            18 => c.seconds = step(c.seconds, 1, 60),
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
        &self,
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
        let framed = matches!(self.page, Page::Home | Page::Settings);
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
                let spacing = if h < 22 { 10 } else { 11 };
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
                let hint = if self.input.is_empty() && w < 38 {
                    "↑↓ · Enter · / · q"
                } else if self.input.is_empty() {
                    tr(
                        "↑↓ Выбор · Enter · / Команда · q Выход",
                        "↑↓ Select · Enter · / Command · q Quit",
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
                let compact = a.width < 48;
                let mut spans = vec![];
                for (enabled, name, bg) in [
                    (c.user, "user", Color::Rgb(111, 36, 56)),
                    (true, if compact { "~" } else { "~/code" }, RED),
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
                    ("Git branch", switch(c.branch)),
                    ("Git status", switch(c.git)),
                    (tr("Время", "Time"), switch(c.time)),
                    (tr("Длительность", "Duration"), switch(c.duration)),
                    (tr("Порог", "Threshold"), format!("{}s", c.seconds)),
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
                while self.field - first
                    + 2
                    + GROUPS
                        .iter()
                        .filter(|&&g| g > first && g <= self.field)
                        .count()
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
                            _ => "Starship",
                        };
                        let rule = "─".repeat(list_width as usize - group.chars().count() - 4);
                        f.render_widget(
                            Line::from(vec![format!("✦ {group} ").bold().fg(ROSE), rule.fg(RED)]),
                            Rect::new(list_x, line_y, list_width, 1),
                        );
                        line_y += 1;
                    }
                    let active = i == self.field;
                    let line = if i == 4 {
                        slider.track = Some(Rect::new(
                            list_x + FPS_LEFT,
                            line_y,
                            list_width - FPS_LEFT - FPS_RIGHT,
                            1,
                        ));
                        self.fps_line(val, list_width, active)
                    } else {
                        let len = list_width as usize - 15;
                        Line::from(format!(
                            "{} {name:<len$}‹ {val:^9} ›",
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
                f.render_widget(Line::from(back).fg(DIM), row(h - 1));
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
                    let color = if frame < 2 || frame >= 18 { DIM } else { ROSE };
                    f.render_widget(
                        Line::from(format!("{glow} {mark} {} {glow}", tr("Сохранено", "Saved")))
                            .bold()
                            .fg(color)
                            .centered(),
                        row(h - 3),
                    );
                }
            }
            Page::Info | Page::Confirm(_) => {
                f.render_widget(
                    Paragraph::new(self.text.as_str())
                        .wrap(Wrap { trim: false })
                        .scroll((self.scroll, 0))
                        .fg(CREAM),
                    Rect::new(x, 2, w, h - 4),
                );
                let hint = if matches!(self.page, Page::Confirm(_)) {
                    tr("y Подтвердить · Esc Отмена", "y Confirm · Esc Cancel")
                } else {
                    back
                };
                f.render_widget(Line::from(hint).fg(ROSE), row(h - 1));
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
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn fps_drag() {
        use MouseEventKind::{Down, Drag, Up};
        let mut slider = Slider {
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
        };
        for c in "/set".chars() {
            app.key(Key::Char(c))?;
        }
        app.key(Key::Tab)?;
        app.key(Key::Enter)?;
        assert!(app.page == Page::Settings);
        app.key(Key::Down)?;
        app.key(Key::Right)?;
        assert!(!app.cfg.animation);
        app.key(Key::Esc)?;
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
        app.cfg.animation = true;
        app.field = 4;
        app.key(Key::Right)?;
        assert_eq!(app.cfg.fps, 1);
        assert!(app.fps_motion.is_some());
        for _ in 0..12 {
            app.key(Key::Right)?;
        }
        assert_eq!(app.cfg.fps, 10);
        Ok(())
    }
}
