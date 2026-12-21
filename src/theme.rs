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

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Config {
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
    pub fn manage(&self, remove: bool, opts: &Options, dry: bool) -> Result<String> {
        let tmp = self.bundle()?;
        let mut cmd = Command::new("bash");
        cmd.arg(tmp.path().join("scripts/manage.sh"))
            .arg(if remove { "uninstall" } else { "install" })
            .arg("--yes");
        if opts.starship {
            cmd.arg("--starship");
        }
        if opts.ghostty {
            cmd.arg("--ghostty");
        }
        if let Some(s) = &opts.shell {
            cmd.arg(format!("--shell={s}"));
        }
        if dry {
            cmd.arg("--dry-run");
        }
        let result = cmd.output()?;
        let message = output(&result);
        ensure!(result.status.success(), "{message}");
        Ok(message)
    }
    pub fn status(&self) -> Result<(bool, String)> {
        let tmp = self.bundle()?;
        let mut ok = true;
        let mut text = String::new();
        for (name, flag) in [("Starship", "--starship"), ("Ghostty", "--ghostty")] {
            let result = Command::new("bash")
                .arg(tmp.path().join("scripts/manage.sh"))
                .args(["install", flag, "--check"])
                .output()?;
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
