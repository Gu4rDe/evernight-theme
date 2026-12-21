use anyhow::{ensure, Result};
use clap::{Parser, Subcommand};
use std::{
    io::{self, IsTerminal},
    path::PathBuf,
};
mod graphics;
mod portrait;
mod theme;
mod ui;

#[derive(Parser)]
#[command(version, about = "Evernight · Ghostty & Starship")]
struct Cli {
    #[command(subcommand)]
    command: Option<Action>,
}

#[derive(Subcommand)]
enum Action {
    /// Install copies of the configured theme
    Install(Options),
    /// Restore original files
    Uninstall(Options),
    /// Check installed files
    Status,
    /// Edit preferences
    Settings,
    /// Open settings with live preview
    Preview,
}

#[derive(clap::Args, Default)]
struct Options {
    #[arg(long, conflicts_with = "ghostty")]
    starship: bool,
    #[arg(long)]
    ghostty: bool,
    #[arg(long)]
    dry_run: bool,
    #[arg(long, short)]
    yes: bool,
    #[arg(long,value_parser=["bash","zsh"])]
    shell: Option<String>,
}

pub fn run() -> Result<()> {
    let action = Cli::parse().command;
    let base = match std::env::var_os("XDG_CONFIG_HOME").filter(|s| !s.is_empty()) {
        Some(path) => PathBuf::from(path),
        None => PathBuf::from(std::env::var("HOME")?).join(".config"),
    };
    ensure!(base.is_absolute(), "Expected absolute config directory");
    let path = base.join("evernight/config.toml");
    let cfg = theme::Config::load(&path)?;
    let remove = matches!(action, Some(Action::Uninstall(_)));
    match action {
        Some(Action::Install(opts) | Action::Uninstall(opts)) => {
            let plan = cfg.manage(remove, &opts, true)?;
            if opts.dry_run {
                println!("{plan}");
                return Ok(());
            }
            if !opts.yes {
                println!("{plan}");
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
            println!("{}", cfg.manage(remove, &opts, false)?);
        }
        Some(Action::Status) => {
            let (ok, text) = cfg.status()?;
            println!("{text}");
            if !ok {
                std::process::exit(1)
            }
        }
        _ => {
            ensure!(
                io::stdin().is_terminal() && io::stdout().is_terminal(),
                "Interactive terminal required"
            );
            ui::run(cfg, path, action)?;
        }
    }
    Ok(())
}
