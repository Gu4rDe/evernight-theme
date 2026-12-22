# Evernight CLI

[По-русски](README.ru.md) · [Quick start](#quick-start) · [Commands](#cli-commands) · [Settings](#settings-and-preview) · [Without Rust](#install-without-rust) · [Recovery](#removal-and-recovery)

**`evn` is an interactive Rust CLI for managing the Evernight theme on Linux and macOS.** Choose any combination of Ghostty, Starship and OpenCode, preview your settings and review each file change before you confirm.

<p align="center">
  <img src="assets/cli.png" width="640" alt="Evernight CLI main menu with Manage theme and Edit preferences">
</p>

- **`/manage`** — check installation status, install individual components or restore your original files.
- **`/settings`** — preview the prompt, adjust terminal preferences and apply changes to installed copies.
- **`F1`** — see keyboard shortcuts from any screen. The menu is available in English and Russian.

## Quick start

Install [Rust and Cargo](https://rustup.rs/) and the apps you want to configure: [Ghostty](https://ghostty.org/), [Starship](https://starship.rs/) or [OpenCode V2](https://opencode.ai/docs/cli/). Then build the CLI and open the menu:

```bash
git clone https://github.com/Gu4rDe/evernight-theme.git
cd evernight-theme
cargo install --locked --path .
evn
```

The CLI bundles the theme files and installer. Run `evn` from any directory to return to the menu.

### Managing components

Open **Manage theme** (`/manage`). For example, if Ghostty and Starship are already installed, you can add just OpenCode:

```text
             [ Install ]  ↔  [ Remove ]

  ○ Ghostty                          Installed
  ○ Starship                         Installed
    └ Shell           —
❯ ● OpenCode                     Not installed
    ├ Activate         ‹ Yes ›
    └ Live background  ‹ No ›
```

1. Use ↑/↓ to select a row, Space to toggle a component and ←/→ to change its options.
2. Review the file list. Scroll with PgUp/PgDn or the mouse wheel.
3. Press Enter, choose Yes and press Enter again. The confirmation defaults to No. In the dialog, `y` applies changes immediately and Esc returns to the list.

Tab switches between Install and Remove. The bottom action depends on the checked components. Open a new terminal window after configuring Ghostty or Starship.

### OpenCode only

To install the theme and select it immediately:

```bash
evn install --opencode --activate
```

**By default, only the color theme is installed.** Without `--activate`, open `/themes` and select `evernight`. If the new theme hasn't appeared in the list, run `/reload`.

The **Activate** option in `/manage` works like `--activate`. The CLI updates `theme.name` in `opencode/cli.json` and records your previous choice in `cli.json.evernight`. The file must be plain JSON without comments. Other settings are preserved, though formatting may change.

### OpenCode live background

![Evernight home screen in Ghostty](assets/opencode-preview.png)

```bash
evn install --opencode --activate --live --dry-run
evn install --opencode --activate --live
```

In `/manage`, choose **Install → OpenCode → Live background**. You can also add it to an existing theme installation. `--live` registers a local TUI plugin in `cli.json` and preserves other plugins. All assets ship with `evn` for offline use. To preview the scene in a temporary profile, run `./scripts/preview-opencode.sh`.

Use `/settings` → **OpenCode** to adjust the background, animation, frame rate (original 12.5 or 1–12 FPS), brightness, layout, Pixel Perfect and pause on blur. Press `s` to save `[opencode]` in `evernight/config.toml`, or `a` to also apply preferences to installed components. Turning off animation keeps a still frame. Turning off the background keeps the color theme.

Tested in Ghostty and Kitty 0.45.0 with OpenCode 2.6.7. Graphics require the Kitty graphics protocol and at least 80×24 cells. The plugin stops drawing in chat. If terminal CPU usage is high, reduce FPS or turn off animation. `evn uninstall --opencode` removes the installed resources and plugin entry, restores the previous theme after automatic activation and keeps `evn` preferences.

### CLI commands

`evn` and `evernight` are interchangeable. **With no component flags, `install` and `uninstall` apply to all three components.** Combine `--ghostty`, `--starship` and `--opencode` to select a subset.

| Command | Action |
| --- | --- |
| `evn install --dry-run` | Review the installation plan without writing files. |
| `evn install --ghostty --starship --shell zsh` | Set up the terminal and Zsh prompt, leaving OpenCode untouched. |
| `evn settings` or `evn preview` | Edit preferences with a live preview. |
| `evn status` | Check all three components. Exit code `1` means at least one is missing or failed a check. |
| `evn update --check` | Compare installed copies with bundled resources and saved preferences. |
| `evn update --opencode --dry-run` | Preview changes to OpenCode and its previously installed live background. |
| `evn update` | Refresh installed copies after confirmation. Optionally select `--ghostty`, `--starship`, `--opencode`. |
| `evn uninstall --opencode` | Remove the OpenCode theme and restore the previous selection after automatic activation. |

Starship uses `$SHELL` by default. If you specify `--shell bash` or `--shell zsh`, use the same shell when uninstalling. Pass `--yes` to skip confirmation.

## Settings and preview

Open `/settings` in `evn`. Use ←/→ to adjust a value, `r` to reset the draft and `s` to save preferences for the next installation. **Press `a` to save and update installed copies only.** If the installer finds a managed symlink or a locally edited file, it saves your preferences and stops the update.

- **Ghostty:** adjust font size, opacity, blur, padding, cursor shape and blinking.
- **Starship:** choose which segments to show and when command durations appear. The path can use the classic format, show the last two directories (`…/dotfiles/linux`), start at the Git root (`dotfiles/linux`) or stay hidden.
- **Menu:** choose English or Russian and HD or Pixel Art animation. Press F1 for help or Esc to go back. When you leave settings with unsaved changes, you can save or discard them.

<details>
<summary>Animation and terminal support</summary>

The original speed is 10 FPS in the menu and 2 FPS in settings. Drag the slider or use ←/→ to set a shared rate of 1–10 FPS.

Ghostty and Kitty support scaling and frame caching when they report window dimensions in pixels. Scaling defaults to Auto, with Pixel Perfect on and smoothing off. Maximum scale is 6× in the menu and 2× in settings. Other terminals, tmux and screen use half-block characters.

Both animations are bundled with the CLI. The HD frames were upscaled from 128 to 512 pixels using Real-ESRGAN `realesrgan-x4plus-anime`.

</details>

## What the CLI configures

![Starship in Ghostty showing the Git branch, a red arrow after a failed command and the duration of a slow command](assets/preview.png)

| Component | What changes |
| --- | --- |
| [Ghostty](ghostty/config) | Terminal colors, font, padding and cursor. The background defaults to 85% opacity with blur enabled. |
| [Starship](starship.toml) | A single-line Bash or Zsh prompt with the current path, Git branch, clock and duration of commands that take at least three seconds. SSH sessions show the hostname. The arrow turns red after a failed command. |
| [OpenCode V2](opencode/themes/evernight.json) | A dark terminal UI theme with muted rose accents for syntax and Markdown. Diffs highlight additions in green and deletions in rose. |

Choose [JetBrainsMono Nerd Font Mono](https://www.nerdfonts.com/font-downloads) for the rounded prompt segments and icons. In Starship, `!2 +1 ?3 ↑1` means two modified files, one staged file, three untracked files and one commit ahead of the upstream branch.

## Install without Rust

The Bash scripts use the files in this repository and ignore saved `evn` preferences. For example, to install OpenCode alone:

```bash
git clone https://github.com/Gu4rDe/evernight-theme.git
cd evernight-theme
./install.sh --opencode --dry-run
./install.sh --opencode
./install.sh --opencode --check
```

Select `evernight` via `/themes` in OpenCode. To install all three components, run `./install.sh` without component flags. To remove them, run `./uninstall.sh` with the same component selection.

| Option | Effect |
| --- | --- |
| `--ghostty`, `--starship`, `--opencode` | Select components for installation, checks or removal. |
| `--shell=bash`, `--shell=zsh` | Specify the shell for Starship. |
| `--dry-run` | Preview installation or removal. |
| `--check` | Compare selected files with this checkout and verify shell initialization if Starship is selected. |
| `--symlink` | Link to the repository files instead of copying them. Keep the checkout in place; editing a linked file changes the source. |

## Updating

**Theme:** open `/manage`. Installed components are checked by default. Change the selection with Space or the mouse, review the files and press Update selected (Enter), then `y`. If you also select new components, Apply selected updates checked copies and installs new ones. Updates use bundled resources and saved preferences. Manual edits and symlinks block updates. If an update fails, `evn` attempts to restore previous copies.

**Repository:** run `evn` inside the Evernight clone or set `EVN_REPO` to its path. In `/settings`, jump to Updates (End), click Update repository, check the path and confirm (`y`). This runs `git pull --ff-only` on a clean `main` branch with `origin` pointing to `Gu4rDe/evernight-theme`.

Auto-update defaults to off. Enable it and press `s` to save the clone path. Each interactive launch updates this repository in the background. Noninteractive commands skip auto-update. To bundle new resources after pulling source changes, rebuild the CLI from the clone (`cargo install --locked --path .`), then update the theme in `/manage`.

**GitHub Releases:** `evn update --online --check` looks for a newer `vX.Y.Z` release for this platform. `evn update --online` runs a temporary copy of that release to update the theme. `evn update --self-update` replaces only the running executable. To upgrade both, upgrade the CLI first, then run `evn update`. Requires `curl`, either `shasum` or `sha256sum`, and a release binary named `evernight-<os>-<arch>` (e.g. `evernight-linux-x86_64`) with a SHA-256 digest in GitHub’s API.

If you used the scripts, rerun `./install.sh` with your original flags. Include `--symlink` to keep links. **Installing with `evn install` replaces managed symlinks with copies.**

## Removal and recovery

Preview the changes with `evn uninstall --dry-run`. Then run `evn uninstall` or specify a component. If the CLI activated OpenCode, use `evn uninstall --opencode` to restore your previous theme. If you have since switched away from `evernight`, your new choice stays active.

Removing the theme keeps the CLI and its preferences. To remove the Cargo-installed utility itself, run `cargo uninstall evernight` after restoring your files.

### File locations

Paths below are relative to `$XDG_CONFIG_HOME` (default `~/.config`).

| Component | Files |
| --- | --- |
| Evernight | `evernight/config.toml` stores CLI preferences. |
| Ghostty | `ghostty/themes/Evernight` and `ghostty/config.ghostty` if present, otherwise `ghostty/config`. If both exist, the older `config` may still affect the result. |
| Starship | `starship.toml`. The shell initialization block goes into `~/.bashrc` (override with `BASHRC`) or `${ZDOTDIR:-~}/.zshrc`. |
| OpenCode | `opencode/themes/evernight.json`. `--activate` and `--live` also use `opencode/cli.json` and `opencode/cli.json.evernight`. Plugin files: `evernight/live/`. |

The installer saves original files and symlinks in adjacent directories ending in `.evernight`. Keep these directories until removal. An existing identical shell initialization line stays in place. The installer refuses to edit a symlinked shell startup file.

If `/manage` shows **“! Check installation”**, run `evn status`. For a locally edited copy, save your changes elsewhere, compare the file with `installed` in its `.evernight` directory and restore the installed version before retrying. The `original` entry holds the file that was there before installation, if any.

## Palette

| Interface | Background | Text | Rose accent |
| --- | --- | --- | --- |
| [Ghostty](ghostty/themes/Evernight) and [Starship](starship.toml) | `#1C1C20` | `#FDE1D3` | `#EB8EAA` |
| [OpenCode](opencode/themes/evernight.json) | `#100F14` | `#D4CED3` | `#C88BA7` |

[Changelog](CHANGELOG.md) · [Local checks](README_AI.md) · [MIT license](LICENSE)
