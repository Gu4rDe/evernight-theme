use crate::{theme::Config, Options};
use anyhow::{ensure, Context, Result};
use std::{
    fs, io,
    path::{Path, PathBuf},
    process::Command,
};
use tempfile::NamedTempFile;

#[derive(clap::Args)]
pub struct Args {
    #[arg(long)]
    ghostty: bool,
    #[arg(long)]
    starship: bool,
    #[arg(long)]
    opencode: bool,
    /// Only report availability
    #[arg(long)]
    check: bool,
    /// Preview changes without applying them
    #[arg(long)]
    dry_run: bool,
    /// Refresh installed theme copies using the latest stable GitHub release
    #[arg(long)]
    online: bool,
    /// Only upgrade the running CLI from GitHub
    #[arg(long, conflicts_with_all=["ghostty","starship","opencode","online"])]
    self_update: bool,
    #[arg(short, long)]
    yes: bool,
}

pub fn changes(plan: &str) -> impl Iterator<Item = &str> {
    plan.split_terminator('\0').filter_map(|row| {
        let (kind, path) = row.split_once('\t')?;
        (kind != "same").then_some(path)
    })
}

// Keep rollback copies next to each file so a restore only needs a rename.
// Installation originals belong to uninstall and are never touched here.
pub fn transaction(plan: &str, apply: impl FnOnce() -> Result<()>) -> Result<()> {
    let mut backups = Vec::new();
    for record in plan.split_terminator('\0') {
        let (kind, path) = record.split_once('\t').context("Invalid update plan")?;
        if kind == "same" {
            continue;
        }
        ensure!(
            matches!(kind, "live" | "update"),
            "Unexpected update: {kind}"
        );
        let state = if kind == "live" {
            PathBuf::from(format!("{path}.evernight"))
        } else {
            PathBuf::from(format!("{path}.evernight/installed"))
        };
        for file in [PathBuf::from(path), state] {
            let backup = match fs::symlink_metadata(&file) {
                Ok(meta) => {
                    ensure!(meta.is_file(), "Inspect {}", file.display());
                    let tmp = NamedTempFile::new_in(file.parent().unwrap())?;
                    fs::copy(&file, tmp.path())?;
                    Some(tmp)
                }
                Err(e) if e.kind() == io::ErrorKind::NotFound => None,
                Err(e) => return Err(e.into()),
            };
            backups.push((file, backup));
        }
    }
    if let Err(error) = apply() {
        let mut failed = Vec::new();
        for (file, backup) in backups.into_iter().rev() {
            let result = match backup {
                Some(tmp) => tmp.persist(&file).map(|_| ()).map_err(|e| e.error),
                None if !file.exists() => Ok(()),
                None => fs::remove_file(&file),
            };
            if result.is_err() {
                failed.push(file);
            }
        }
        ensure!(failed.is_empty(), "{error}; rollback failed: {failed:?}");
        return Err(error);
    }
    Ok(())
}

pub fn run(cfg: &Config, args: Args) -> Result<()> {
    let opts = Options {
        ghostty: args.ghostty,
        starship: args.starship,
        opencode: args.opencode,
        ..Default::default()
    };
    let release = if args.online || args.self_update {
        let Some(release) = Release::latest()? else {
            println!(
                "{}",
                cfg.tr("Нет нового релиза GitHub", "No newer GitHub release")
            );
            return Ok(());
        };
        println!("GitHub: {} → {}", env!("CARGO_PKG_VERSION"), release.tag);
        if args.self_update {
            println!("CLI: {}", std::env::current_exe()?.display());
        } else {
            println!(
                "{}",
                cfg.tr(
                    "Обновить выбранные установленные компоненты из релиза",
                    "Refresh selected installed components from release"
                )
            );
        }
        Some(release)
    } else {
        None
    };
    let plan = if release.is_none() {
        let plan = cfg.update_plan(&opts)?;
        if plan.is_empty() || changes(&plan).next().is_none() {
            println!(
                "{}",
                if plan.is_empty() {
                    cfg.tr("Нет установленных копий", "No installed copies")
                } else {
                    cfg.tr("Всё актуально", "Up to date")
                }
            );
            return Ok(());
        }
        for path in changes(&plan) {
            println!("{}: {path}", cfg.tr("Обновить", "Update"));
        }
        plan
    } else {
        String::new()
    };
    if args.check || args.dry_run {
        return Ok(());
    }
    if !args.yes {
        eprintln!(
            "{}",
            cfg.tr("Применить изменения? [y/N]", "Apply changes? [y/N]")
        );
        let mut answer = String::new();
        io::stdin().read_line(&mut answer)?;
        if !matches!(answer.trim(), "y" | "Y" | "yes" | "д" | "да") {
            return Ok(());
        }
    }
    if let Some(release) = release {
        release.apply((!args.self_update).then_some(&opts))?;
    } else {
        cfg.apply_update(&opts, &plan)?;
    }
    println!("{}", cfg.tr("Обновление завершено", "Update complete"));
    Ok(())
}

const REPO: &str = "Gu4rDe/evernight-theme";

fn git(dir: &Path, args: &[&str]) -> Result<String> {
    let out = Command::new("git")
        .current_dir(dir)
        .env_remove("GIT_DIR")
        .env_remove("GIT_WORK_TREE")
        .env_remove("GIT_INDEX_FILE")
        .env("GIT_TERMINAL_PROMPT", "0")
        .args(["-c", "http.lowSpeedLimit=1", "-c", "http.lowSpeedTime=20"])
        .args(args)
        .output()
        .context("git")?;
    ensure!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr).trim()
    );
    Ok(String::from_utf8(out.stdout)?.trim().into())
}

pub fn repository() -> Result<PathBuf> {
    let dir = if let Some(path) = std::env::var_os("EVN_REPO") {
        PathBuf::from(path)
    } else {
        std::env::current_dir()?
    };
    let root = PathBuf::from(git(&dir, &["rev-parse", "--show-toplevel"]).context("Set EVN_REPO")?);
    check_origin(&root)?;
    Ok(root)
}

fn check_origin(root: &Path) -> Result<()> {
    ensure!(
        root.is_absolute() && Path::new(&git(root, &["rev-parse", "--show-toplevel"])?) == root,
        "Invalid repository root"
    );
    let origin = git(root, &["remote", "get-url", "origin"])?;
    let url = origin.trim_end_matches('/').trim_end_matches(".git");
    ensure!(
        [
            "https://github.com/",
            "git@github.com:",
            "ssh://git@github.com/"
        ]
        .iter()
        .any(|prefix| url.eq_ignore_ascii_case(&format!("{prefix}{REPO}"))),
        "Set EVN_REPO: {REPO}"
    );
    Ok(())
}

pub fn check_repo(root: &Path) -> Result<()> {
    check_origin(root)?;
    ensure!(
        git(root, &["branch", "--show-current"])? == "main",
        "Expected main"
    );
    ensure!(
        git(root, &["status", "--porcelain"])?.is_empty(),
        "Local changes"
    );
    Ok(())
}

pub fn pull(root: &Path) -> Result<bool> {
    check_repo(root)?;
    let before = git(root, &["rev-parse", "HEAD"])?;
    git(
        root,
        &[
            "pull",
            "--ff-only",
            "--no-rebase",
            "--no-autostash",
            "--no-recurse-submodules",
            "origin",
            "main",
        ],
    )?;
    Ok(before != git(root, &["rev-parse", "HEAD"])?)
}
pub struct Release {
    pub tag: String,
    asset: String,
    digest: String,
}

fn version(tag: &str) -> Result<[u32; 3]> {
    let parts = tag
        .split('.')
        .map(str::parse)
        .collect::<Result<Vec<u32>, _>>()?;
    parts
        .try_into()
        .map_err(|_| anyhow::anyhow!("Invalid release version"))
}

fn curl() -> Command {
    let mut cmd = Command::new("curl");
    cmd.args([
        "-q",
        "-fsSL",
        "--proto",
        "=https",
        "--max-time",
        "45",
        "--connect-timeout",
        "8",
    ]);
    cmd
}

impl Release {
    pub fn latest() -> Result<Option<Self>> {
        let out = curl()
            .args(["--max-filesize", "2097152", "-w", "\n%{http_code}"])
            .arg(format!(
                "https://api.github.com/repos/{REPO}/releases/latest"
            ))
            .output()
            .context("curl required")?;
        let text = std::str::from_utf8(&out.stdout)?;
        let (body, status) = text.rsplit_once('\n').context("Invalid GitHub response")?;
        if status == "404" {
            return Ok(None);
        }
        ensure!(
            status != "403" && status != "429",
            "GitHub HTTP {status}: access denied or API rate limit reached"
        );
        ensure!(
            out.status.success(),
            "GitHub: {}",
            String::from_utf8_lossy(&out.stderr)
        );
        let asset = format!(
            "evernight-{}-{}",
            std::env::consts::OS,
            std::env::consts::ARCH
        );
        Self::parse(&serde_json::from_str(body)?, asset)
    }
    fn parse(data: &serde_json::Value, asset: String) -> Result<Option<Self>> {
        let tag = data["tag_name"].as_str().context("Missing release tag")?;
        let v = version(tag.strip_prefix('v').context("Expected vX.Y.Z")?)?;
        if v <= version(env!("CARGO_PKG_VERSION"))? {
            return Ok(None);
        }
        let digest = data["assets"]
            .as_array()
            .context("Missing assets")?
            .iter()
            .find(|a| a["name"] == asset)
            .with_context(|| format!("Missing {asset}"))?["digest"]
            .as_str()
            .and_then(|s| s.strip_prefix("sha256:"))
            .context("Missing SHA-256")?;
        ensure!(
            digest.len() == 64 && digest.bytes().all(|b| b.is_ascii_hexdigit()),
            "Invalid SHA-256"
        );
        Ok(Some(Self {
            tag: tag.into(),
            asset,
            digest: digest.into(),
        }))
    }
    pub fn apply(&self, opts: Option<&Options>) -> Result<()> {
        use std::os::unix::fs::PermissionsExt;
        let exe = std::env::current_exe()?;
        let tmp = if opts.is_some() {
            NamedTempFile::new()?
        } else {
            NamedTempFile::new_in(exe.parent().context("Missing executable directory")?)?
        }
        .into_temp_path();
        let url = format!(
            "https://github.com/{REPO}/releases/download/{}/{}",
            self.tag, self.asset
        );
        let out = curl()
            .args(["--max-filesize", "67108864", "-o"])
            .arg(&tmp)
            .arg(url)
            .output()?;
        ensure!(
            out.status.success(),
            "GitHub: {}",
            String::from_utf8_lossy(&out.stderr)
        );
        verify(&tmp, &self.digest)?;
        fs::set_permissions(&tmp, fs::Permissions::from_mode(0o700))?;
        if let Some(opts) = opts {
            let mut cmd = Command::new(&tmp);
            cmd.args(["update", "--yes"]);
            if opts.ghostty {
                cmd.arg("--ghostty");
            }
            if opts.starship {
                cmd.arg("--starship");
            }
            if opts.opencode {
                cmd.arg("--opencode");
            }
            let out = cmd.output()?;
            ensure!(
                out.status.success(),
                "{}",
                String::from_utf8_lossy(&out.stderr)
            );
            print!("{}", String::from_utf8_lossy(&out.stdout));
        } else {
            fs::set_permissions(
                &tmp,
                fs::Permissions::from_mode(fs::metadata(&exe)?.permissions().mode() & 0o777),
            )?;
            tmp.persist(&exe)?;
        }
        Ok(())
    }
}

fn verify(path: &Path, digest: &str) -> Result<()> {
    let out = Command::new("shasum")
        .args(["-a", "256"])
        .arg(path)
        .output()
        .or_else(|_| Command::new("sha256sum").arg(path).output())?;
    ensure!(
        out.status.success()
            && String::from_utf8_lossy(&out.stdout)
                .split_whitespace()
                .next()
                == Some(digest),
        "SHA-256 mismatch"
    );
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn rollback_keeps_managed_snapshot() -> Result<()> {
        let dir = tempfile::tempdir()?;
        let target = dir.path().join("theme");
        let state = dir.path().join("theme.evernight");
        fs::create_dir(&state)?;
        let installed = state.join("installed");
        fs::write(&target, "before")?;
        fs::write(&installed, "before")?;
        let result = transaction(&format!("update\t{}\0", target.display()), || {
            fs::write(&target, "after")?;
            fs::write(&installed, "after")?;
            anyhow::bail!("simulated failure")
        });
        assert!(result.is_err());
        assert_eq!(fs::read(target)?, b"before");
        assert_eq!(fs::read(installed)?, b"before");
        Ok(())
    }
    #[test]
    fn github_version_and_digest() -> Result<()> {
        let hash = "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855";
        let mut data = serde_json::json!({"tag_name":"v99.0.1","assets":[{"name":"evn","digest":format!("sha256:{hash}")}]});
        let release = Release::parse(&data, "evn".into())?.unwrap();
        let tmp = NamedTempFile::new()?;
        verify(tmp.path(), &release.digest)?;
        fs::write(tmp.path(), "damaged")?;
        assert!(verify(tmp.path(), &release.digest).is_err());
        assert!(Release::parse(&data, "other".into()).is_err());
        data["assets"][0]["digest"] = serde_json::Value::Null;
        assert!(Release::parse(&data, "evn".into()).is_err());
        data["tag_name"] = "v1.0.0".into();
        assert!(Release::parse(&data, "evn".into())?.is_none());
        Ok(())
    }
    #[test]
    fn reject_wrong_repo_or_dirty_tree() -> Result<()> {
        let dir = tempfile::tempdir()?;
        let root = dir.path();
        git(root, &["init", "-b", "main"])?;
        git(
            root,
            &[
                "remote",
                "add",
                "origin",
                "https://github.com/other/project",
            ],
        )?;
        assert!(check_repo(root).is_err());
        git(
            root,
            &[
                "remote",
                "set-url",
                "origin",
                "https://github.com/Gu4rDe/evernight-theme.git",
            ],
        )?;
        check_repo(root)?;
        fs::write(root.join("draft"), "local")?;
        assert!(pull(root).is_err());
        assert_eq!(fs::read(root.join("draft"))?, b"local");
        Ok(())
    }
}
