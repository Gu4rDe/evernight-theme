use super::*;
use crate::{theme::Inventory, Options};

const GREEN: Color = Color::Rgb(159, 208, 171);
const ALERT: Color = Color::Rgb(255, 116, 130);

fn wrap_detail(text: &str, width: u16) -> Vec<String> {
    let mut rows = Vec::new();
    let mut line = String::new();
    let mut used = 0;
    for ch in text.chars().map(|c| if c.is_control() { '�' } else { c }) {
        let size = Line::from(ch.to_string()).width();
        if used + size > usize::from(width) {
            // Keep directories and words intact unless a single name exceeds the row.
            let split = line.rfind(['/', ' ']).filter(|&i| i >= 2);
            let rest = match split {
                Some(i) if !ch.is_whitespace() && ch != '/' => line.split_off(i + 1),
                _ => String::new(),
            };
            rows.push(line.trim_end().to_owned());
            line = format!("  {rest}");
            used = Line::from(line.as_str()).width();
            if ch.is_whitespace() {
                continue;
            }
        }
        line.push(ch);
        used += size;
    }
    if !line.trim().is_empty() {
        rows.push(line);
    }
    rows
}

#[derive(Default, PartialEq)]
enum Stage {
    #[default]
    Edit,
    Confirm,
    Applying,
    Done,
}

#[derive(Default)]
pub(super) struct Manage {
    installed: Inventory,
    needs_check: [bool; 3],
    remove: bool,
    other_selection: [bool; 3],
    update: bool,
    outdated: [bool; 3],
    blocked: [bool; 3],
    ghostty: bool,
    starship: bool,
    opencode: bool,
    activate: bool,
    live: bool,
    zsh: bool,
    field: u16,
    stage: Stage,
    yes_selected: bool,
    plan: String,
    error: Option<String>,
    scroll: usize,
    limit: usize,
}

struct Layout {
    x: u16,
    width: u16,
    first: u16,
    list: u16,
    button: u16,
    hint: u16,
}

impl Layout {
    fn new(w: u16, h: u16) -> Self {
        let width = w - if w >= 52 { 10 } else { 6 };
        let first = 3 + u16::from(h >= 15) + u16::from(h >= 18) + u16::from(h >= 22);
        Self {
            x: (w - width) / 2,
            width,
            first,
            list: first + 6 + u16::from(h >= 16) + u16::from(h >= 22),
            button: h - 3 - u16::from(h >= 16) - u16::from(h >= 22),
            hint: h - 2 - u16::from(h >= 16),
        }
    }
    fn row(&self, y: u16) -> Rect {
        Rect::new(self.x, y, self.width, 1)
    }
}

impl Manage {
    pub(super) fn new(cfg: &Config, remove: bool) -> Result<Self> {
        let installed = cfg.inventory()?;
        let mut screen = Self::from_inventory(installed, remove);
        screen.check_installation(cfg)?;
        screen.check_updates(cfg);
        screen.refresh(cfg);
        Ok(screen)
    }

    fn check_installation(&mut self, cfg: &Config) -> Result<()> {
        if self.installed.ghostty || self.installed.starship || self.installed.opencode {
            let shell = if self.zsh { "zsh" } else { "bash" };
            self.needs_check = cfg
                .checks(Some(shell))?
                .map(|result| !result.status.success());
        }
        Ok(())
    }

    fn from_inventory(installed: Inventory, remove: bool) -> Self {
        let remove = remove && (installed.ghostty || installed.starship || installed.opencode);
        let existing = installed.ghostty || installed.starship || installed.opencode;
        let mut screen = Self {
            installed,
            remove,
            other_selection: [installed.ghostty, installed.starship, installed.opencode],
            activate: installed.active,
            ghostty: !existing || installed.ghostty,
            starship: !existing || installed.starship,
            opencode: !existing || installed.opencode,
            live: installed.live,
            zsh: if installed.bash != installed.zsh {
                installed.zsh
            } else {
                std::env::var("SHELL")
                    .unwrap_or_default()
                    .rsplit('/')
                    .next()
                    == Some("zsh")
            },
            ..Self::default()
        };
        screen.field = if screen.ghostty {
            0
        } else if screen.starship {
            1
        } else {
            3
        };
        screen
    }

    fn partial(&self) -> bool {
        self.installed.ghostty || self.installed.starship || self.installed.opencode
    }

    fn enabled(&self, field: u16) -> bool {
        match field {
            0 => !self.remove || self.installed.ghostty,
            1 => !self.remove || self.installed.starship,
            2 => {
                self.starship
                    && if self.remove {
                        self.installed.bash && self.installed.zsh
                    } else {
                        !self.installed.starship
                    }
            }
            3 => !self.remove || self.installed.opencode,
            4 => self.opencode && !self.remove,
            5 => self.opencode && !self.remove && !self.installed.live,
            6 => true,
            7 => self.partial(),
            _ => false,
        }
    }

    fn options(&self) -> Options {
        Options {
            ghostty: self.ghostty,
            starship: self.starship,
            opencode: self.opencode,
            activate: self.opencode && !self.remove && self.activate && !self.installed.active,
            live: self.opencode && !self.remove && self.live,
            shell: self
                .starship
                .then(|| if self.zsh { "zsh" } else { "bash" }.into()),
            ..Options::default()
        }
    }

    fn switch(&mut self, remove: bool, cfg: &Config) {
        if self.remove == remove {
            return;
        }
        self.remove = remove;
        std::mem::swap(&mut self.ghostty, &mut self.other_selection[0]);
        std::mem::swap(&mut self.starship, &mut self.other_selection[1]);
        std::mem::swap(&mut self.opencode, &mut self.other_selection[2]);
        self.field = 7;
        self.refresh(cfg);
    }

    fn check_updates(&mut self, cfg: &Config) {
        for (i, installed) in [
            self.installed.ghostty,
            self.installed.starship,
            self.installed.opencode,
        ]
        .into_iter()
        .enumerate()
        {
            if !installed {
                continue;
            }
            let opts = Options {
                ghostty: i == 0,
                starship: i == 1,
                opencode: i == 2,
                ..Default::default()
            };
            match cfg.update_plan(&opts) {
                Ok(plan) => {
                    self.outdated[i] = crate::update::changes(&plan).next().is_some();
                }
                Err(_) => self.blocked[i] = true,
            }
        }
    }

    // A new component needs installation; existing copies must go through
    // update so we never rewrite shell startup files or convert symlinks.
    fn selections(&self) -> (Option<Options>, Option<Options>) {
        let mut install = self.options();
        if self.remove {
            return (None, Some(install));
        }
        let update = Options {
            ghostty: self.ghostty && self.installed.ghostty,
            starship: self.starship && self.installed.starship,
            opencode: self.opencode
                && self.installed.opencode
                && !install.activate
                && (!self.live || self.installed.live),
            ..Default::default()
        };
        install.ghostty &= !update.ghostty;
        install.starship &= !update.starship;
        install.opencode &= !update.opencode;
        if !install.opencode {
            install.live = false;
        }
        if !install.starship {
            install.shell = None;
        }
        let selected = |o: Options| (o.ghostty || o.starship || o.opencode).then_some(o);
        (selected(update), selected(install))
    }

    fn preview(&self, cfg: &Config) -> Result<(String, String)> {
        let (update, install) = self.selections();
        let updates = update
            .map(|o| cfg.update_plan(&o))
            .transpose()?
            .unwrap_or_default();
        let installs = install
            .map(|o| cfg.plan(self.remove, &o))
            .transpose()?
            .unwrap_or_default();
        Ok((updates, installs))
    }

    fn refresh(&mut self, cfg: &Config) {
        self.scroll = 0;
        self.plan.clear();
        self.error = None;
        let (updates, installs) = self.selections();
        self.update = updates.is_some() && installs.is_none();
        if !self.starship && !self.ghostty && !self.opencode {
            self.error = Some(cfg.tr("Выбери компонент", "Select a component").into());
            return;
        }
        match self.preview(cfg) {
            Ok((updates, installs)) => self.plan = updates + &installs,
            Err(e) => self.error = Some(e.to_string()),
        }
    }

    // Render the applying state before running the installer, which rechecks all targets.
    pub(super) fn apply_if_ready(&mut self, cfg: &Config) -> bool {
        if self.stage != Stage::Applying {
            return false;
        }
        self.scroll = 0;
        match self.apply(cfg) {
            Ok(_) => self.stage = Stage::Done,
            Err(e) => {
                self.error = Some(e.to_string());
                self.stage = Stage::Edit;
            }
        }
        true
    }

    fn apply(&self, cfg: &Config) -> Result<()> {
        let (updates, installs) = self.preview(cfg)?;
        let (update, install) = self.selections();
        anyhow::ensure!(
            cfg.inventory()? == self.installed && format!("{updates}{installs}") == self.plan,
            "{}",
            cfg.tr(
                "Список изменений устарел. Открой /manage заново.",
                "Changes detected. Reopen /manage."
            )
        );
        if let Some(opts) = update {
            cfg.apply_update(&opts, &updates)?;
        }
        if let Some(opts) = install {
            cfg.manage(self.remove, &opts, false)?;
        }
        Ok(())
    }

    pub(super) fn key(&mut self, key: Key, cfg: &Config) -> bool {
        match key {
            Key::PageDown => self.scroll = (self.scroll + 1).min(self.limit),
            Key::PageUp => self.scroll = self.scroll.saturating_sub(1),
            Key::Esc if self.stage == Stage::Confirm => self.stage = Stage::Edit,
            Key::Esc => return true,
            Key::Enter if self.stage == Stage::Done => return true,
            Key::Left | Key::Right if self.stage == Stage::Confirm => {
                self.yes_selected = key == Key::Left;
            }
            Key::Enter if self.stage == Stage::Confirm => {
                self.stage = if self.yes_selected {
                    Stage::Applying
                } else {
                    Stage::Edit
                };
            }
            Key::Char('y' | 'Y' | 'д' | 'Д') if self.stage == Stage::Confirm => {
                self.stage = Stage::Applying
            }
            Key::Up | Key::Down if self.stage == Stage::Confirm => {
                self.scroll = if key == Key::Up {
                    self.scroll.saturating_sub(1)
                } else {
                    (self.scroll + 1).min(self.limit)
                };
            }
            _ if self.stage != Stage::Edit => (),
            Key::Tab if self.partial() => {
                self.switch(!self.remove, cfg);
            }
            Key::Char(ch @ ('i' | 'd')) if self.partial() => self.switch(ch == 'd', cfg),
            Key::Up | Key::Down => {
                let step = if key == Key::Up { 7 } else { 1 };
                loop {
                    self.field = (self.field + step) % 8;
                    if self.enabled(self.field) {
                        break;
                    }
                }
            }
            Key::Enter => {
                self.refresh(cfg);
                if self.update
                    && self.error.is_none()
                    && crate::update::changes(&self.plan).next().is_none()
                {
                    return false;
                }
                if self.error.is_none() {
                    self.yes_selected = false;
                    self.stage = Stage::Confirm;
                }
            }
            Key::Left | Key::Right | Key::Char(' ') => {
                if !self.enabled(self.field) {
                    return false;
                }
                match self.field {
                    0 => self.ghostty = !self.ghostty,
                    1 => self.starship = !self.starship,
                    2 if self.starship => {
                        self.zsh = !self.zsh;
                        if let Err(err) = self.check_installation(cfg) {
                            self.error = Some(err.to_string());
                            return false;
                        }
                    }
                    3 => self.opencode = !self.opencode,
                    4 => self.activate = !self.activate,
                    5 => self.live = !self.live,
                    6 if key == Key::Char(' ') => return self.key(Key::Enter, cfg),
                    7 => {
                        self.switch(
                            if key == Key::Char(' ') {
                                !self.remove
                            } else {
                                key == Key::Right
                            },
                            cfg,
                        );
                        return false;
                    }
                    _ => return false,
                }
                self.refresh(cfg);
            }
            _ => (),
        }
        false
    }

    pub(super) fn mouse(&mut self, m: MouseEvent, w: u16, h: u16) -> Option<Key> {
        let l = Layout::new(w, h);
        match m.kind {
            MouseEventKind::ScrollUp => return Some(Key::PageUp),
            MouseEventKind::ScrollDown => return Some(Key::PageDown),
            MouseEventKind::Down(MouseButton::Left) => (),
            _ => return None,
        }
        if !(l.x..l.x + l.width).contains(&m.column) {
            return None;
        }
        if self.stage == Stage::Edit && m.row == l.first - 1 && self.partial() {
            let start = l.x + (l.width - 32) / 2;
            return match m.column.checked_sub(start)? {
                0..=13 => Some(Key::Char('i')),
                18..=31 => Some(Key::Char('d')),
                _ => None,
            };
        }
        if m.row == l.button && m.column.abs_diff(w / 2) <= 12 {
            return (self.stage != Stage::Confirm).then_some(Key::Enter);
        }
        if self.stage == Stage::Confirm && m.row == l.hint {
            let start = l.x + (l.width - 31) / 2;
            return match m.column.checked_sub(start)? {
                0..=9 => Some(Key::Char('y')),
                21..=30 => Some(Key::Esc),
                _ => None,
            };
        }
        if self.stage == Stage::Edit && (l.first..l.first + 6).contains(&m.row) {
            let field = m.row - l.first;
            if self.enabled(field) {
                self.field = field;
                return Some(Key::Char(' '));
            }
        }
        None
    }

    fn details(&self, cfg: &Config, width: u16) -> Vec<Line<'static>> {
        let tr = |r, e| cfg.tr(r, e);
        let mut lines = Vec::new();
        let mut add = |text: &str, color| {
            lines.extend(
                wrap_detail(text, width)
                    .into_iter()
                    .map(|s| Line::from(s).fg(color)),
            );
        };
        if let Some(error) = &self.error {
            for line in error.lines() {
                add(line, ALERT);
            }
        } else if self.stage == Stage::Done {
            if self.update {
                add(
                    tr("Обновлены выбранные копии.", "Selected copies updated."),
                    GREEN,
                );
            } else if self.opencode && !self.remove {
                add(
                    if self.activate {
                        tr(
                            "OpenCode: выбрана тема evernight.",
                            "OpenCode: evernight selected.",
                        )
                    } else {
                        "OpenCode: /themes → evernight"
                    },
                    CREAM,
                );
            }
            if self.ghostty || self.starship {
                add(
                    tr(
                        "Перезапусти терминал и оболочку.",
                        "Restart the terminal and shell.",
                    ),
                    CREAM,
                );
            }
        } else {
            let home = std::env::var("HOME").unwrap_or_default() + "/";
            for record in self.plan.split_terminator('\0') {
                let Some((kind, path)) = record.split_once('\t') else {
                    continue;
                };
                if self.update && kind == "same" {
                    continue;
                }
                let (label, color) = match kind {
                    "activate" => (tr("~ Активировать", "~ Activate"), ROSE),
                    "live" => (tr("+ Живой фон", "+ Live background"), GREEN),
                    "remove-live" => (tr("− Живой фон", "− Live background"), ALERT),
                    "restore-theme" => (tr("↶ Вернуть тему", "↶ Restore theme"), GREEN),
                    "restore" => (tr("↶ Вернуть", "↶ Restore"), GREEN),
                    "remove" => (tr("− Удалить", "− Remove"), ALERT),
                    "clean" => (tr("~ Убрать блок", "~ Remove block"), CREAM),
                    "same" => (tr("✓ Без изменений", "✓ Unchanged"), DIM),
                    "link" => (tr("! Ссылка → копия", "! Link → copy"), ALERT),
                    "create" => (tr("+ Создать", "+ Create"), GREEN),
                    _ => (tr("~ Обновить", "~ Update"), CREAM),
                };
                let short = path.strip_prefix(&home).map(|p| format!("~/{p}"));
                add(
                    &format!("{label}  {}", short.as_deref().unwrap_or(path)),
                    color,
                );
            }
            add(
                if self.update {
                    if crate::update::changes(&self.plan).next().is_none() {
                        tr("Всё актуально", "Up to date")
                    } else {
                        tr(
                            "Источник: встроенные файлы evn",
                            "Source: files bundled with evn",
                        )
                    }
                } else if self.remove {
                    tr(
                        "Настройки Evernight сохранятся.",
                        "Evernight preferences will be kept.",
                    )
                } else {
                    tr(
                        "Исходные файлы сохраняются в .evernight.",
                        "Originals are kept in .evernight directories.",
                    )
                },
                DIM,
            );
        }
        lines
    }

    pub(super) fn render(&mut self, f: &mut Frame, cfg: &Config) {
        let a = f.area();
        let l = Layout::new(a.width, a.height);
        let tr = |r, e| cfg.tr(r, e);
        let edit = self.stage == Stage::Edit;
        let done = self.stage == Stage::Done;
        if a.height >= 16 || done {
            let title = if done && self.update {
                tr("✓ Обновление завершено", "✓ Update complete")
            } else if done && self.remove {
                tr("✓ Удаление завершено", "✓ Removal complete")
            } else if done {
                tr("✓ Установка завершена", "✓ Installation complete")
            } else {
                tr("❀  Управление темой  ❀", "❀  Manage theme  ❀")
            };
            f.render_widget(
                Line::from(title)
                    .bold()
                    .fg(if done { GREEN } else { ROSE })
                    .centered(),
                l.row(l.first - if done { 1 } else { 2 }),
            );
        }
        let tab = |label: &str, remove: bool| {
            let label = format!("[ {label:^10} ]");
            if remove == self.remove {
                if edit && self.field == 7 {
                    label.fg(CREAM).bg(RED).bold()
                } else {
                    label.fg(ROSE).bold()
                }
            } else if self.partial() {
                label.fg(CREAM)
            } else {
                label.fg(DIM)
            }
        };
        let tabs = Line::from(vec![
            tab(tr("Установить", "Install"), false),
            "    ".fg(DIM),
            tab(tr("Удалить", "Remove"), true),
        ]);
        if !done {
            f.render_widget(
                tabs,
                Rect::new(l.x + (l.width - 32) / 2, l.first - 1, 32, 1),
            );
        }
        let shell = if !self.starship || (!self.remove && self.installed.starship) {
            "—"
        } else if self.zsh {
            "Zsh"
        } else {
            "Bash"
        };
        let mark = |on: bool| {
            if !on {
                "○"
            } else if done {
                "✓"
            } else {
                "●"
            }
        };
        let option = |field, name: &str, value: &str| {
            let branch = if field == 4 { "├" } else { "└" };
            if edit && self.enabled(field) {
                format!("  {branch} {name:<13} ‹ {value} ›")
            } else {
                format!("  {branch} {name:<13}   {value}")
            }
        };
        let activate = if !self.enabled(4) {
            "—"
        } else if self.activate {
            tr("Да", "Yes")
        } else {
            tr("Нет", "No")
        };
        let labels = [
            format!("{} Ghostty", mark(self.ghostty)),
            format!("{} Starship", mark(self.starship)),
            option(2, tr("Оболочка", "Shell"), shell),
            format!("{} OpenCode", mark(self.opencode)),
            option(4, tr("Активировать", "Activate"), activate),
            option(
                5,
                tr("Живой фон", "Live background"),
                if self.installed.live && !(done && self.remove && self.opencode) {
                    tr("Установлено", "Installed")
                } else if !self.enabled(5) {
                    "—"
                } else if self.live {
                    tr("Да", "Yes")
                } else {
                    tr("Нет", "No")
                },
            ),
        ];
        for (i, label) in labels.into_iter().enumerate() {
            let selected = edit && self.field == i as u16;
            let color = if selected {
                ROSE
            } else if !self.enabled(i as u16) {
                DIM
            } else {
                CREAM
            };
            let prefix = if selected { "❯" } else { " " };
            let description = match i {
                0 | 1 | 3 => {
                    let (installed, checked, index) = match i {
                        0 => (self.installed.ghostty, self.ghostty, 0),
                        1 => (self.installed.starship, self.starship, 1),
                        _ => (self.installed.opencode, self.opencode, 2),
                    };
                    let changed = done && checked;
                    let problem = if !self.remove {
                        self.blocked[index]
                    } else {
                        self.needs_check[index]
                    };
                    if installed && !changed && problem {
                        tr("! Проверь установку", "! Check installation")
                    } else if !self.remove && installed {
                        if self.outdated[index] && !changed {
                            tr("↑ Обновить", "↑ Update")
                        } else {
                            tr("✓ Актуально", "✓ Current")
                        }
                    } else if (changed && !self.remove) || (installed && !changed) {
                        tr("Установлено", "Installed")
                    } else {
                        tr("Не установлено", "Not installed")
                    }
                }
                2 if self.starship && (self.remove || !self.installed.starship) => {
                    tr("Запуск Starship", "Starship initialization")
                }
                _ => "",
            };
            let mut line = Line::from(format!("{prefix} {label}")).fg(color);
            if line.width() + description.chars().count() < l.width as usize {
                let pad = l.width as usize - line.width() - description.chars().count();
                line.spans
                    .push(format!("{}{description}", " ".repeat(pad)).fg(DIM));
            }
            f.render_widget(
                if selected { line.bold() } else { line },
                l.row(l.first + i as u16),
            );
        }
        let lines = self.details(cfg, l.width);
        let rows = (l.button - l.list) as usize;
        self.limit = lines.len().saturating_sub(rows);
        self.scroll = self.scroll.min(self.limit);
        if a.height >= 16 {
            let heading = if self.error.is_some() {
                tr("Ошибка", "Error")
            } else if done {
                tr("Готово", "Done")
            } else if self.remove {
                tr("Восстановление", "Restoration")
            } else {
                tr("Изменения · копии", "Changes · copies")
            };
            let rule = "─".repeat(l.width as usize - heading.chars().count() - 2);
            f.render_widget(
                Line::from(format!("{heading}  {rule}")).fg(ROSE),
                l.row(l.list - 1),
            );
        }
        for (i, line) in lines.into_iter().skip(self.scroll).take(rows).enumerate() {
            f.render_widget(line, l.row(l.list + i as u16));
        }
        let (button, hint) = match self.stage {
            Stage::Edit => (
                if self.error.is_some() {
                    tr("Повторить", "Retry")
                } else if self.update {
                    if crate::update::changes(&self.plan).next().is_none() {
                        tr("Всё актуально", "Up to date")
                    } else {
                        tr("Обновить выбранные", "Update selected")
                    }
                } else if self.remove {
                    tr("Удалить тему", "Remove theme")
                } else if self.selections().0.is_some() {
                    tr("Применить выбранное", "Apply selected")
                } else {
                    tr("Установить тему", "Install theme")
                },
                if self.partial() && l.width >= 54 {
                    tr(
                        "Tab Режим · ↑↓ Выбор · Space · Enter Далее · Esc Назад",
                        "Tab Mode · ↑↓ Select · Space · Enter Next · Esc Back",
                    )
                } else if self.partial() {
                    "Tab · ↑↓ · Space · Enter · Esc"
                } else if l.width >= 54 {
                    tr(
                        "↑↓ Выбор · Space Изменить · Enter Далее · Esc Назад",
                        "↑↓ Select · Space Change · Enter Continue · Esc Back",
                    )
                } else {
                    "↑↓ · Space · Enter · Esc"
                },
            ),
            Stage::Confirm if self.remove => (
                tr(
                    "Удалить выбранные компоненты?",
                    "Remove selected components?",
                ),
                "",
            ),
            Stage::Confirm => (tr("Применить изменения?", "Apply changes?"), ""),
            Stage::Applying if self.remove => (tr("Удаление…", "Removing…"), ""),
            Stage::Applying if self.update => (tr("Обновление…", "Updating…"), ""),
            Stage::Applying => (tr("Установка…", "Installing…"), ""),
            Stage::Done => (
                tr("В главное меню", "Main menu"),
                tr("✓ Готово · Enter Назад", "✓ Done · Enter Back"),
            ),
        };
        let active = !edit || self.field == 6;
        let title = if self.stage == Stage::Confirm {
            button.to_string()
        } else {
            format!("[ {button} ]")
        };
        let line = Line::from(title).centered().bold();
        f.render_widget(
            if active {
                line.fg(CREAM).bg(RED)
            } else {
                line.fg(ROSE)
            },
            l.row(l.button),
        );
        if self.stage == Stage::Confirm {
            let choice = |label: &'static str, selected: bool| {
                if selected {
                    label.fg(CREAM).bg(RED).bold()
                } else {
                    label.fg(DIM)
                }
            };
            let choices = Line::from(vec![
                choice(tr("[ y · Да ]", "[ y · Yes]"), self.yes_selected),
                "  ←→ Enter ".fg(ROSE),
                choice(tr("[Esc· Нет]", "[Esc · No]"), !self.yes_selected),
            ]);
            let start = l.x + (l.width - 31) / 2;
            f.render_widget(choices, Rect::new(start, l.hint, 31, 1));
            return;
        }
        let hint = if self.limit > 0 && edit && self.partial() {
            format!(
                "Tab · PgUp/Dn {}/{} · Enter · Esc",
                self.scroll + 1,
                self.limit + 1
            )
        } else if self.limit > 0 && edit {
            format!(
                "PgUp/Dn {}/{} · Space Enter Esc",
                self.scroll + 1,
                self.limit + 1
            )
        } else {
            hint.into()
        };
        f.render_widget(Line::from(hint).fg(DIM).centered(), l.row(l.hint));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ratatui::{backend::TestBackend, Terminal};

    #[test]
    fn actions_follow_component_ownership() {
        for ghostty in [true, false] {
            for opencode in [true, false] {
                for starship in [true, false] {
                    let installed = Inventory {
                        active: false,
                        live: false,
                        opencode,
                        ghostty,
                        starship,
                        bash: false,
                        zsh: starship,
                    };
                    for requested in [true, false] {
                        let mut screen = Manage::from_inventory(installed, requested);
                        assert_eq!(screen.partial(), ghostty || starship || opencode);
                        assert_eq!(screen.options().opencode, opencode || !screen.partial());
                        assert_eq!(
                            screen.remove,
                            requested && (ghostty || starship || opencode)
                        );
                        assert_eq!(screen.ghostty, ghostty || !screen.partial());
                        assert_eq!(screen.starship, starship || !screen.partial());
                        if screen.remove && screen.starship {
                            assert_eq!(screen.options().shell.as_deref(), Some("zsh"));
                        }
                        for _ in 0..8 {
                            assert!(screen.enabled(screen.field));
                            screen.key(Key::Down, &Config::default());
                        }
                    }
                }
            }
        }
    }

    #[test]
    fn tab_preserves_activation_and_live_draft() {
        let cfg = Config::default();
        let mut screen = Manage::from_inventory(
            Inventory {
                opencode: true,
                active: true,
                ..Default::default()
            },
            false,
        );
        assert!(screen.activate);
        assert!(screen.selections().1.is_none());
        screen.live = true;
        screen.ghostty = true;
        screen.key(Key::Tab, &cfg);
        assert!(screen.remove && !screen.ghostty);
        assert!(!screen.options().activate && !screen.options().live);
        screen.key(Key::Tab, &cfg);
        assert!(screen.ghostty && screen.activate && screen.live);
        screen.installed.active = false;
        screen.key(Key::Tab, &cfg);
        screen.key(Key::Tab, &cfg);
        assert!(screen.options().activate && screen.options().live);
    }

    #[test]
    fn bottom_action_updates_only_checked_copies() {
        for w in [40, 80] {
            let mut screen = Manage::from_inventory(
                Inventory {
                    opencode: true,
                    live: true,
                    ..Default::default()
                },
                false,
            );
            let click = MouseEvent {
                kind: MouseEventKind::Down(MouseButton::Left),
                column: w / 2,
                row: Layout::new(w, 22).first - 1,
                modifiers: KeyModifiers::NONE,
            };
            assert_eq!(screen.mouse(click, w, 22), None);
            assert_eq!(
                screen.mouse(
                    MouseEvent {
                        row: Layout::new(w, 22).button,
                        ..click
                    },
                    w,
                    22
                ),
                Some(Key::Enter)
            );
            assert!(screen.enabled(3));
            let (update, install) = screen.selections();
            let update = update.unwrap();
            assert!(update.opencode && !update.live && !update.activate && install.is_none());
            screen.ghostty = true;
            let (update, install) = screen.selections();
            assert!(update.unwrap().opencode && install.unwrap().ghostty);
            screen.opencode = false;
            assert!(screen.selections().0.is_none());
            screen.installed.ghostty = true;
            screen.installed.starship = true;
            screen.opencode = true;
            let (update, install) = screen.selections();
            let update = update.unwrap();
            assert!(update.opencode && update.ghostty && !update.starship && install.is_none());
        }
    }

    #[test]
    fn confirmation_requires_explicit_yes() {
        let cfg = Config::default();
        let mut screen = Manage {
            stage: Stage::Confirm,
            ..Manage::default()
        };
        screen.key(Key::Enter, &cfg);
        assert!(screen.stage == Stage::Edit);
        screen.stage = Stage::Confirm;
        screen.key(Key::Left, &cfg);
        assert!(screen.yes_selected);
        screen.key(Key::Right, &cfg);
        screen.key(Key::Enter, &cfg);
        assert!(screen.stage == Stage::Edit);
        screen.stage = Stage::Confirm;
        screen.key(Key::Left, &cfg);
        screen.key(Key::Enter, &cfg);
        assert!(screen.stage == Stage::Applying);
    }

    #[test]
    fn narrow_paths_wrap_at_directory_boundaries() {
        let path = "+ Создать  ~/.config/ghostty/themes/Evernight";
        assert_eq!(
            wrap_detail(path, 34),
            ["+ Создать  ~/.config/ghostty/", "  themes/Evernight"]
        );
        assert_eq!(wrap_detail(path, 70), [path]);
        assert_eq!(
            wrap_detail("~ Обновить  ~/.config/ghostty/config.ghostty", 34),
            ["~ Обновить  ~/.config/ghostty/", "  config.ghostty"]
        );
        let long = format!("+ Create  /{}/file", "界".repeat(48));
        let rows = wrap_detail(&long, 34);
        assert!(rows
            .iter()
            .all(|row| Line::from(row.as_str()).width() <= 34));
        assert_eq!(rows.join("").replace("  ", ""), long.replace("  ", ""));
    }

    #[test]
    fn sizes_and_confirmation() -> Result<()> {
        let mut cfg = Config::default();
        let mut screen = Manage {
            ghostty: true,
            starship: true,
            plan: format!("create\t/{}\0same\t/test\0", "тема/".repeat(50)),
            ..Manage::default()
        };
        for (w, h) in [(40, 13), (52, 16), (60, 22), (80, 24), (120, 40)] {
            let mut term = Terminal::new(TestBackend::new(w, h))?;
            let layout = Layout::new(w, h);
            for ru in [true, false] {
                cfg.ru = ru;
                screen.stage = Stage::Edit;
                term.draw(|f| screen.render(f, &cfg))?;
                if w == 40 {
                    screen.key(Key::PageDown, &cfg);
                    assert_eq!(screen.scroll, 1);
                    screen.key(Key::PageUp, &cfg);
                }
                screen.stage = Stage::Confirm;
                term.draw(|f| screen.render(f, &cfg))?;
                let click = |column, row| MouseEvent {
                    kind: MouseEventKind::Down(MouseButton::Left),
                    column,
                    row,
                    modifiers: KeyModifiers::NONE,
                };
                assert_eq!(screen.mouse(click(w / 2, layout.button), w, h), None);
                assert_eq!(
                    screen.mouse(click(w / 2 - 10, layout.hint), w, h),
                    Some(Key::Char('y'))
                );
                assert_eq!(
                    screen.mouse(click(w / 2 + 10, layout.hint), w, h),
                    Some(Key::Esc)
                );
                assert!(!screen.key(Key::Esc, &cfg));
                assert!(screen.stage == Stage::Edit);
            }
        }
        Ok(())
    }

    #[test]
    fn empty_selection_is_blocked() {
        let mut screen = Manage::default();
        let cfg = Config::default();
        screen.key(Key::Enter, &cfg);
        screen.key(Key::Char('y'), &cfg);
        assert!(screen.stage == Stage::Edit && screen.error.is_some());
        screen.ghostty = true;
        assert!(screen.options().ghostty && screen.options().shell.is_none());
        screen.starship = true;
        screen.zsh = true;
        let opts = screen.options();
        assert!(opts.ghostty && opts.starship && !opts.opencode);
        assert_eq!(opts.shell.as_deref(), Some("zsh"));
    }
}
