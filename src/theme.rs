use crate::Options;
use anyhow::{ensure, Result};
use serde::{Deserialize, Serialize};
use std::{
    env, fs,
    io::Write,
    path::Path,
    process::{Command, Output},
};
use tempfile::{NamedTempFile, TempDir};

#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PathStyle {
    #[default]
    Classic,
    Short,
    GitRoot,
    Hidden,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Config {
    pub auto_update_repo: Option<std::path::PathBuf>,
    pub opencode: crate::opencode::Preferences,
    pub ru: bool,
    pub animation: bool,
    pub hd: bool,
    pub pixel_perfect: bool,
    pub scale: u8,
    pub fps: u8,
    pub smoothing: bool,
    pub opacity: u8,
    pub blur: bool,
    pub font: u8,
    pub padding: u8,
    pub cursor: u8,
    pub blink: bool,
    pub user: bool,
    pub path_style: PathStyle,
    pub branch: bool,
    pub git: bool,
    pub time: bool,
    pub duration: bool,
    pub seconds: u8,
}
impl Default for Config {
    fn default() -> Self {
        let locale = ["LC_ALL", "LC_MESSAGES", "LANG"]
            .iter()
            .filter_map(|k| env::var(k).ok())
            .find(|v| !v.is_empty())
            .unwrap_or_default();
        Self {
            auto_update_repo: None,
            opencode: Default::default(),
            ru: locale.starts_with("ru"),
            animation: true,
            hd: true,
            pixel_perfect: true,
            scale: 0,
            fps: 0,
            smoothing: false,
            opacity: 85,
            blur: true,
            font: 13,
            padding: 16,
            cursor: 0,
            blink: true,
            user: true,
            path_style: PathStyle::Classic,
            branch: true,
            git: true,
            time: true,
            duration: true,
            seconds: 3,
        }
    }
}
pub const CURSORS: [&str; 3] = ["block", "bar", "underline"];
impl Config {
    pub fn tr<'a>(&self, ru: &'a str, en: &'a str) -> &'a str {
        if self.ru {
            ru
        } else {
            en
        }
    }
    pub fn load(path: &Path) -> Result<Self> {
        if !path.try_exists()? {
            return Ok(Self::default());
        }
        let c: Self = toml::from_str(&fs::read_to_string(path)?)?;
        ensure!(
            c.cursor < 3
                && c.opencode.fps <= 12
                && (10..=100).contains(&c.opencode.brightness)
                && c.scale <= 6
                && c.fps <= 10
                && (20..=100).contains(&c.opacity)
                && (8..=32).contains(&c.font)
                && c.padding <= 40
                && (1..=60).contains(&c.seconds),
            "Invalid preferences: {}",
            path.display()
        );
        Ok(c)
    }
    pub fn save(&self, path: &Path) -> Result<()> {
        let dir = path.parent().unwrap();
        fs::create_dir_all(dir)?;
        let mut tmp = NamedTempFile::new_in(dir)?;
        tmp.write_all(toml::to_string_pretty(self)?.as_bytes())?;
        tmp.persist(path)?;
        Ok(())
    }
    fn prompt(&self) -> String {
        let mut s = include_str!("../starship.toml").replace(
            "min_time = 3000",
            &format!("min_time = {}000", self.seconds),
        );
        match self.path_style {
            PathStyle::Classic => {}
            PathStyle::Short => {
                s = s
                    .replace("truncation_length = 3", "truncation_length = 2")
                    .replace("truncate_to_repo = true", "truncate_to_repo = false")
                    .replace(
                        "fish_style_pwd_dir_length = 1",
                        "fish_style_pwd_dir_length = 0",
                    );
            }
            PathStyle::GitRoot => {
                // Starship's directory truncation limit also applies inside repositories.
                s = s.replacen("$directory", "${custom.git_path}", 1);
                s.push_str(
                    r#"
[custom.git_path]
when = true
shell = ["sh"]
style = "bg:dir fg:fg bold"
format = "[\uE0B6](fg:dir)[$output]($style)[\uE0B4](fg:dir)"
command = '''
here=$(pwd -P)
if root=$(git rev-parse --show-toplevel 2>/dev/null); then
    printf '%s' "${root##*/}${here#"$root"}"
elif [ "$PWD" = "$HOME" ]; then
    printf '~'
else
    name=${PWD##*/}
    printf '%s' "${name:-/}"
fi
'''
"#,
                );
            }
            PathStyle::Hidden => s = s.replacen(" $directory", "", 1),
        }
        for (enabled, token) in [
            (self.user, "$username"),
            (self.branch, "$git_branch"),
            (self.git, "$git_status"),
            (self.duration, "$cmd_duration"),
            (self.time, " $time "),
        ] {
            if !enabled {
                s = s.replacen(token, if token == " $time " { " " } else { "" }, 1)
            }
        }
        s
    }
    fn terminal(&self) -> String {
        let mut out = String::new();
        for line in include_str!("../ghostty/config").lines() {
            let key = line.split(" = ").next().unwrap();
            let v = match key {
                "font-size" => self.font.to_string(),
                "background-opacity" => format!("{:.2}", self.opacity as f32 / 100.),
                "background-blur" => self.blur.to_string(),
                "cursor-style" => CURSORS[self.cursor as usize].into(),
                "cursor-style-blink" => self.blink.to_string(),
                "window-padding-x" | "window-padding-y" => self.padding.to_string(),
                _ => {
                    out.push_str(line);
                    out.push('\n');
                    continue;
                }
            };
            out.push_str(&format!("{key} = {v}\n"));
        }
        out
    }
    // Reuse the same backup and ownership checks as the shell entry points.
    fn bundle(&self) -> Result<TempDir> {
        let tmp = tempfile::tempdir()?;
        let root = tmp.path();
        fs::create_dir_all(root.join("ghostty/themes"))?;
        fs::create_dir(root.join("scripts"))?;
        fs::create_dir_all(root.join("opencode/themes"))?;
        fs::write(
            root.join("opencode/themes/evernight.json"),
            include_bytes!("../opencode/themes/evernight.json"),
        )?;
        fs::write(
            root.join("scripts/manage.sh"),
            include_bytes!("../scripts/manage.sh"),
        )?;
        fs::write(
            root.join("ghostty/themes/Evernight"),
            include_bytes!("../ghostty/themes/Evernight"),
        )?;
        fs::write(root.join("ghostty/config"), self.terminal())?;
        fs::write(root.join("starship.toml"), self.prompt())?;
        Ok(tmp)
    }
    pub fn inventory(&self) -> Result<Inventory> {
        let data = self.run_installer("inventory", &Options::default(), true, false)?;
        let has = |name: &str| data.lines().any(|line| line == name);
        Ok(Inventory {
            active: crate::opencode::active(&crate::config_home()?.join("opencode/cli.json")),
            live: has("opencode")
                && crate::opencode::installed(&crate::config_home()?.join("opencode/cli.json"))?,
            ghostty: has("ghostty"),
            opencode: has("opencode"),
            starship: has("starship") || has("bash") || has("zsh"),
            bash: has("bash"),
            zsh: has("zsh"),
        })
    }
    pub fn update_installed(&self) -> Result<bool> {
        let installed = self.inventory()?;
        if !installed.ghostty && !installed.starship && !installed.opencode {
            return Ok(false);
        }
        let opts = Options::default();
        let plan = self.update_plan(&opts)?;
        self.apply_update(&opts, &plan)?;
        Ok(true)
    }
    pub fn update_plan(&self, opts: &Options) -> Result<String> {
        self.run_installer("update", opts, true, true)
    }
    pub fn apply_update(&self, opts: &Options, plan: &str) -> Result<()> {
        ensure!(
            self.update_plan(opts)? == plan,
            "Changes detected. Check again."
        );
        crate::update::transaction(plan, || {
            self.run_installer("update", opts, false, false)?;
            Ok(())
        })
    }
    pub fn manage(&self, remove: bool, opts: &Options, dry: bool) -> Result<String> {
        self.run_installer(
            if remove { "uninstall" } else { "install" },
            opts,
            dry,
            false,
        )
    }
    pub fn plan(&self, remove: bool, opts: &Options) -> Result<String> {
        self.run_installer(
            if remove { "uninstall" } else { "install" },
            opts,
            true,
            true,
        )
    }
    fn run_installer(&self, action: &str, opts: &Options, dry: bool, plan: bool) -> Result<String> {
        let opencode = opts.opencode || (!opts.ghostty && !opts.starship);
        let remove = action == "uninstall";
        ensure!(
            !opts.live || (opts.opencode && action == "install"),
            "--live requires install --opencode"
        );
        ensure!(
            !opts.activate || (opencode && action == "install"),
            "--activate requires an OpenCode installation"
        );
        let cli = crate::config_home()?.join("opencode/cli.json");
        let installed = opencode && action != "inventory" && crate::opencode::installed(&cli)?;
        let live = opts.live || (installed && (remove || action == "update"));
        let prefs = live.then_some(&self.opencode);
        let select = opencode && (remove || opts.activate || live);
        let change = if select {
            crate::opencode::selection(&cli, remove, opts.activate, prefs, false)?
        } else {
            None
        };
        let tmp = self.bundle()?;
        if live {
            crate::opencode::bundle(tmp.path())?;
        }
        let mut cmd = Command::new("bash");
        cmd.env("EVERNIGHT_LIVE", if live { "1" } else { "0" });
        cmd.env("EVERNIGHT_CLI", "1");
        cmd.env("EVERNIGHT_PLAN", if plan { "1" } else { "0" });
        cmd.arg(tmp.path().join("scripts/manage.sh"))
            .arg(action)
            .arg("--yes");
        if opts.starship {
            cmd.arg("--starship");
        }
        if opts.ghostty {
            cmd.arg("--ghostty");
        }
        if opts.opencode {
            cmd.arg("--opencode");
        }
        if let Some(s) = &opts.shell {
            cmd.arg(format!("--shell={s}"));
        }
        if dry {
            cmd.arg("--dry-run");
        }
        let result = cmd.output()?;
        if plan {
            ensure!(
                result.status.success(),
                "{}",
                String::from_utf8_lossy(&result.stderr).trim()
            );
            let mut records = String::from_utf8(result.stdout)?;
            if let Some(kind) = change {
                records.push_str(&format!("{kind}\t{}\0", cli.display()));
            }
            return Ok(records);
        }
        let mut message = output(&result);
        ensure!(result.status.success(), "{message}");
        if select && !dry {
            crate::opencode::selection(&cli, remove, opts.activate, prefs, true)?;
        }
        if let Some(kind) = change {
            message.push_str(&format!("\n{kind} OpenCode: {}", cli.display()));
        }
        if opencode && action == "install" && !opts.activate && !dry {
            message.push_str("\nOpenCode: /themes → evernight");
        }
        Ok(message)
    }
    pub fn checks(&self, shell: Option<&str>) -> Result<[Output; 3]> {
        let tmp = self.bundle()?;
        let cli = crate::config_home()?.join("opencode/cli.json");
        let live = crate::opencode::installed(&cli)?;
        if live {
            crate::opencode::bundle(tmp.path())?;
        }
        let check = |flag: &str| {
            let mut cmd = Command::new("bash");
            cmd.env("EVERNIGHT_LIVE", if live { "1" } else { "0" });
            cmd.arg(tmp.path().join("scripts/manage.sh"))
                .args(["install", flag, "--check"]);
            if let Some(shell) = shell {
                cmd.arg(format!("--shell={shell}"));
            }
            cmd.output()
        };
        let mut result = check("--opencode")?;
        if live {
            let change =
                crate::opencode::selection(&cli, false, false, Some(&self.opencode), false)?;
            if change.is_some() {
                use std::os::unix::process::ExitStatusExt;
                result.status = std::process::ExitStatus::from_raw(1 << 8);
                result.stderr.extend_from_slice(
                    b"Missing or outdated Evernight plugin settings in cli.json\n",
                );
            } else {
                result
                    .stdout
                    .extend_from_slice(b"OpenCode --live: registered\n");
            }
        }
        Ok([check("--ghostty")?, check("--starship")?, result])
    }
    pub fn status(&self) -> Result<(bool, String)> {
        let [ghostty, starship, opencode] = self.checks(None)?;
        let mut ok = true;
        let mut text = String::new();
        for (name, result) in [
            ("Starship", starship),
            ("Ghostty", ghostty),
            ("OpenCode", opencode),
        ] {
            let success = result.status.success();
            ok &= success;
            text.push_str(&format!(
                "{} {name}\n{}\n",
                if success { "✓" } else { "!" },
                output(&result)
            ));
        }
        Ok((ok, text))
    }
}
#[derive(Default, Clone, Copy, PartialEq)]
pub struct Inventory {
    pub active: bool,
    pub live: bool,
    pub opencode: bool,
    pub ghostty: bool,
    pub starship: bool,
    pub bash: bool,
    pub zsh: bool,
}
fn output(result: &Output) -> String {
    format!(
        "{}{}",
        String::from_utf8_lossy(&result.stdout),
        String::from_utf8_lossy(&result.stderr)
    )
    .trim()
    .to_owned()
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn default_files_match() {
        let cfg = Config::default();
        assert_eq!(cfg.prompt(), include_str!("../starship.toml"));
        assert_eq!(cfg.terminal(), include_str!("../ghostty/config"));
    }
    #[test]
    fn path_styles() {
        let mut cfg: Config = toml::from_str("user = false").unwrap();
        assert_eq!(cfg.path_style, PathStyle::Classic);
        cfg.path_style = PathStyle::Short;
        let doc: toml::Value = toml::from_str(&cfg.prompt()).unwrap();
        assert_eq!(doc["directory"]["truncation_length"].as_integer(), Some(2));
        assert_eq!(
            doc["directory"]["fish_style_pwd_dir_length"].as_integer(),
            Some(0)
        );
        assert_eq!(doc["directory"]["truncate_to_repo"].as_bool(), Some(false));
        cfg.path_style = PathStyle::GitRoot;
        let doc: toml::Value = toml::from_str(&cfg.prompt()).unwrap();
        assert!(doc["format"]
            .as_str()
            .unwrap()
            .contains("${custom.git_path}"));
        assert!(doc["custom"]["git_path"]["command"].is_str());
        cfg.path_style = PathStyle::Hidden;
        let doc: toml::Value = toml::from_str(&cfg.prompt()).unwrap();
        assert_eq!(
            doc["format"].as_str(),
            Some("$hostname$git_branch$git_status$cmd_duration $time $character")
        );
    }
    #[test]
    fn preferences() {
        let cfg = Config {
            git: false,
            time: false,
            seconds: 9,
            opacity: 70,
            ..Config::default()
        };
        let doc: toml::Value = toml::from_str(&cfg.prompt()).unwrap();
        let format = doc["format"].as_str().unwrap();
        assert!(!format.contains("$git_status") && !format.contains("$time"));
        assert_eq!(doc["cmd_duration"]["min_time"].as_integer(), Some(9000));
        assert!(cfg.terminal().contains("background-opacity = 0.70"));
    }
}
