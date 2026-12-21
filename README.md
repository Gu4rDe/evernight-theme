# Evernight

A single-line Starship prompt and matching Ghostty theme for Bash and Zsh on Linux and macOS. [По-русски](README.ru.md)

![Evernight in Ghostty: branch, failed command and duration](assets/preview.png)

The prompt abbreviates parent directories, highlights root, and shows the host over SSH. Git changes, sync counts and durations from three seconds appear when relevant. A red arrow indicates a failed command.

## Evernight CLI

In `evn settings`, click the FPS track or drag the slider with the left mouse button. You can also use ← →. Press `s` to save.

Choose HD (default) or the original Pixel Art in Graphics → Menu style. The HD frames were upscaled from 128 to 512 pixels with Real-ESRGAN `realesrgan-x4plus-anime`. Both animations are bundled. Press `s` to save, then Esc to view the menu. Scale wraps between Auto and 6×. The FPS slider starts at Original, followed by 1 through 10.

Open `evn settings` to adjust Graphics. Defaults: Pixel Perfect on, automatic scale, smoothing off, original playback speed (10 FPS on the home screen and 2 FPS in settings). You can override playback at 1–10 FPS. Scale limits enlargement to at most 6× on the home screen and 2× in settings. Oversized frames shrink to fit while preserving aspect ratio.

Pixel placement and frame caching require Ghostty or Kitty reporting window dimensions in pixels. Other terminals, tmux and screen use a half-block fallback without scale or filtering controls.

`evn` is shorthand for `evernight` and accepts the same arguments, e.g. `evn settings`.

![Interactive menu with an animated pixel character](assets/cli.png)

With Rust and Cargo installed, build from the checkout:

```bash
cargo install --locked --path .
evernight
```

Use ↑/↓ and Enter or type `/` and Tab to complete a command. Esc goes back, `q` exits. The interface follows your locale (English or Russian). In `/settings` use ←/→ to change values, `r` to reset the draft and `s` to save to `$XDG_CONFIG_HOME/evernight/config.toml` (default `~/.config/evernight/config.toml`). The sample prompt and Ghostty values below the settings update as you edit. `evn preview` opens the same screen.

The binary embeds the Bash installer and theme files. CLI installation uses copies, replacing existing managed links. The scripts below use repository defaults. `evernight uninstall` restores managed files and keeps the CLI and preferences. To remove a Cargo installation use `cargo uninstall evernight`.

```bash
evernight install --dry-run
evernight install --ghostty
evernight status
evernight uninstall
cargo test --locked
```

## Script installation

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
