# Evernight

A single-line Starship prompt and matching Ghostty theme for Bash and Zsh on Linux and macOS. [По-русски](README.ru.md)

![Evernight in Ghostty: branch, failed command and duration](assets/preview.png)

The prompt abbreviates parent directories, highlights root, and shows the host over SSH. Git changes, sync counts and durations from three seconds appear when relevant. A red arrow indicates a failed command.

## Install

Install [Starship](https://starship.rs/) for the prompt and [Ghostty](https://ghostty.org/) for the terminal theme. Use [JetBrainsMono Nerd Font Mono](https://www.nerdfonts.com/font-downloads) for the rounded separators. The scripts do not install dependencies.

```bash
git clone https://github.com/Gu4rDe/evernight-theme.git
cd evernight-theme
./install.sh --dry-run
./install.sh
./install.sh --check
```

Restart the terminal and shell. `./install.sh` replaces the old platform scripts. It copies both components by default. Re-run after updating the checkout.

| Option | Effect |
| --- | --- |
| `--starship` or `--ghostty` | Select one component for install, check or removal. |
| `--shell=bash` or `--shell=zsh` | Override `$SHELL`. Use the same shell when uninstalling. |
| `--symlink` | Link configs to this checkout. Keep it in place; editing a linked config changes the source. |
| `--dry-run` | Preview installation or removal. |
| `--check` | Compare installed files with this checkout and check shell initialization. |

## Files and recovery

Under `${XDG_CONFIG_HOME:-~/.config}` the installer manages `starship.toml`, `ghostty/themes/Evernight` and `ghostty/config.ghostty` if present, otherwise `ghostty/config`. When both Ghostty files exist, the older `config` remains in place and may affect the result. The shell block goes into `~/.bashrc` (override: `BASHRC`) or `${ZDOTDIR:-~}/.zshrc`. An existing identical init line stays untouched.

Run `./uninstall.sh` to restore originals. `--yes` skips confirmation. Only files managed by this installer are restored. Empty directories can remain. Old timestamped backups stay untouched.

Each managed file has a private sibling directory ending in `.evernight`. Keep it until removal. If a managed copy changes, save your edits elsewhere, compare it with `installed` in that directory and restore the installed version before retrying. The previous file, if any, is `original`. Symlinks are backed up as links; the installer refuses to edit a symlinked shell startup file.

## Palette

| Background | Text | Rose | Scarlet | Burgundy |
| --- | --- | --- | --- | --- |
| `#1C1C20` | `#FDE1D3` | `#EB8EAA` | `#C42332` | `#8F1D2D` |

[ANSI colors](ghostty/themes/Evernight) · [Prompt](starship.toml) · [Local checks](README_AI.md) · [MIT](LICENSE)
