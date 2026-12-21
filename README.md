# Evernight 2.0

A single-line Starship prompt and matching Ghostty and OpenCode themes for Linux and macOS. [По-русски](README.ru.md)

![Evernight in Ghostty: branch, failed command and duration](assets/preview.png)

The prompt abbreviates parent directories, highlights root, and shows the host over SSH. Git changes, sync counts and durations from three seconds appear when relevant. A red arrow indicates a failed command.

## Quick start

Install [Starship](https://starship.rs/) for the prompt and [Ghostty](https://ghostty.org/) for the terminal theme. Use [JetBrainsMono Nerd Font Mono](https://www.nerdfonts.com/font-downloads) for the rounded separators. Install these dependencies separately.

For the interactive menu, install Rust and Cargo, then run:

```bash
git clone https://github.com/Gu4rDe/evernight-theme.git
cd evernight-theme
cargo install --locked --path .
evn
```

Open **Manage theme** (`/manage`). Only Install is available on a fresh system. Once all three components are installed, only Remove is available. With a partial installation, press Tab to switch between Install and Remove.

Use ↑/↓ to select a row and Space to toggle a component or choose a shell. Review changes with PgUp/PgDn or the mouse wheel. Press Enter, select Yes (←) or No (→), then press Enter again. No is selected by default. Press `y` to confirm immediately or Esc to go back. Restart the terminal and shell. To install without Rust, follow the [script installation](#script-installation) instructions.

## Evernight CLI

`evn` and `evernight` accept the same commands. The menu follows your locale (English or Russian). Use ↑/↓ and Enter, or type `/` and press Tab to complete a command. F1 opens help from any screen. Press F1 or Esc to close it. Esc goes back and `q` quits.

`/manage` shows installation status next to Ghostty, Starship and OpenCode. If you see “! Check installation”, run `evn status` for details.

![Evernight main menu](assets/cli.png)

| Command | Action |
| --- | --- |
| `evn settings` or `evn preview` | Edit preferences with a live preview. |
| `evn install --dry-run` | Review changes without writing configuration files. |
| `evn install` | Install all three components using saved preferences. |
| `evn status` | Check all three components. Returns 1 if any check fails. |
| `evn uninstall` | Restore original files and keep the CLI and preferences. |

For `install` and `uninstall`, combine `--starship`, `--ghostty` and `--opencode` to select components, use `--shell bash` or `--shell zsh` to override the shell, and `--yes` to skip confirmation. The CLI bundles the Bash installer and theme files. **Installing with the CLI replaces managed symlinks with copies.** To remove the CLI itself, run `cargo uninstall evernight`.

### OpenCode V2

`evn install --opencode` installs the [dark theme](opencode/themes/evernight.json) in `${XDG_CONFIG_HOME:-~/.config}/opencode/themes/evernight.json`. Select `/themes` → `evernight` in OpenCode. Remove it with `evn uninstall --opencode`.

To select the theme automatically, enable **Activate** in `/manage` or run `evn install --opencode --activate`. The CLI updates `theme.name` in `opencode/cli.json` (plain JSON without comments) and records the previous choice in `cli.json.evernight`. Use `evn uninstall --opencode` to restore that choice if `evernight` is still selected. Other settings are preserved; JSON formatting may change.

`./install.sh --opencode` installs only the theme file. Select it manually via `/themes`.

### Settings and animation

Use ←/→ to change a value. Press `r` to reset the draft to defaults. Press `s` to save to `$XDG_CONFIG_HOME/evernight/config.toml` (default `~/.config/evernight/config.toml`).

If you have unsaved changes, Esc asks whether to save them. Select Save or Discard with ←/→ and press Enter, or click a button. Press Esc again to continue editing.

**Press `a` to save and apply.** This updates installed copies only. If nothing is installed, the preferences are saved for the first installation. If a managed file is a symlink or has local edits, your preferences are saved and the update stops before replacing it.

Under **Starship → Path style**, choose Classic (default), Short (last two directories, `…/dotfiles/linux`), Git root (`dotfiles/linux`, current directory outside repositories), or Hidden. The preview updates immediately.

Under **Graphics**, choose HD (default) or Pixel Art for the menu. Both animations are bundled. The HD frames were upscaled from 128 to 512 pixels with Real-ESRGAN `realesrgan-x4plus-anime`.

- **FPS:** click or drag the slider, or use ←/→. Original plays at 10 FPS in the menu and 2 FPS in settings. A manual value of 1–10 FPS applies to both.
- **Scale:** Auto by default, with Pixel Perfect on and smoothing off. Frames scale up to 6× in the menu and 2× in settings, shrinking proportionally to fit small windows.
- **Terminal support:** pixel placement and frame caching require Ghostty or Kitty reporting pixel dimensions. Other terminals, tmux and screen use half-blocks without scaling or filtering controls.

## Script installation

The scripts use the repository defaults and ignore saved CLI preferences. If you already cloned the repository, start with `./install.sh --dry-run` in its root.

```bash
git clone https://github.com/Gu4rDe/evernight-theme.git
cd evernight-theme
./install.sh --dry-run
./install.sh
./install.sh --check
```

Restart the terminal and shell. `./install.sh` replaces the old platform scripts. It copies all three components by default. Re-run after updating the checkout.

| Option | Effect |
| --- | --- |
| `--starship`, `--ghostty`, `--opencode` | Select components for install, check or removal. |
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

[Changelog](CHANGELOG.md) · [ANSI colors](ghostty/themes/Evernight) · [Prompt](starship.toml) · [Local checks](README_AI.md) · [MIT](LICENSE)
