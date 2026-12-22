# evn · Evernight

[По-русски](README.ru.md) · [Quick start](#quick-start) · [Menu](#evn-menu) · [Commands](#evn-commands) · [Updates](#updates) · [Recovery](#removal-and-recovery)

**`evn` manages the Evernight theme for Ghostty, Starship and OpenCode V2 on Linux and macOS.** Pick your apps, adjust the theme and review the file changes before installing. You can restore your original files from the same menu.

<p align="center">
  <img src="assets/cli.png" width="640" alt="evn main menu with Manage theme and Edit preferences">
</p>

## Quick start

You’ll need Git, [Rust with Cargo](https://rustup.rs/) and at least one of [Ghostty](https://ghostty.org/), [Starship](https://starship.rs/) or [OpenCode V2](https://opencode.ai/docs/cli/).

```bash
git clone https://github.com/Gu4rDe/evernight-theme.git
cd evernight-theme
cargo install --locked --path .
evn
```

`cargo install` installs the utility. To apply the theme, open **`/manage`**, leave only the apps you want checked, press Enter and confirm with `y`. To customize the look first, open **`/settings`**.

`evn` bundles the theme files and installer. Once built, it works offline from any directory. If your shell can’t find `evn`, check that `$HOME/.cargo/bin` is in `PATH`.

## evn menu

Choose a section with the arrow keys and Enter, or type its `/` command in the main menu. `F1` opens help and Esc takes you back.

### `/manage` — install, update or remove

On the first installation, all three components are checked. On later visits, `evn` checks the installed components. **To change just one app, uncheck the others.**

| Task | What to do |
| --- | --- |
| Install the theme | On the Install tab, select apps with Space or the mouse. Use ←/→ to change nested options. |
| Update the theme | Check installed components and press **Update selected** at the bottom. If nothing needs updating, you’ll see **Up to date**. |
| Add an app and update existing ones | Check both new and installed components. Press **Apply selected**. |
| Restore original files | Press Tab to switch to Remove and choose the components to restore. |

Scroll through the file list with PgUp/PgDn or the mouse wheel. Enter opens a confirmation dialog with **No** selected. Press `y` to apply or Esc to return to the list. Switching tabs preserves each tab’s selection and your OpenCode options.

### `/settings` — customize and preview

Open this screen directly with `evn settings`. Use ↑/↓ to pick a setting and ←/→ to adjust it.

| Section | What you can change |
| --- | --- |
| Interface and graphics | English or Russian, HD or Pixel Art, menu animation, FPS, scale, Pixel Perfect and smoothing. |
| [Ghostty](ghostty/config) | Font size, opacity, blur, padding, cursor shape and blinking. |
| [Starship](starship.toml) | Bash or Zsh prompt segments, path format, Git branch and status, clock and command duration threshold. |
| [OpenCode](opencode/themes/evernight.json) | Home background, animation, FPS, brightness, layout, Pixel Perfect and pause on blur. |
| [Updates](#updates) | Manual and automatic repository updates. Press End to jump to this section. |

**`s`** saves preferences for the next installation. **`a`** saves and applies them to all installed copies. To apply settings selectively, press `s` and open `/manage`. **`r`** resets the draft to defaults.

### Ghostty and Starship

![Starship in Ghostty showing the path, Git branch, elapsed time and a red prompt arrow after an error](assets/preview.png)

Choose [JetBrainsMono Nerd Font Mono](https://www.nerdfonts.com/font-downloads) for icons and rounded segments. Open a new terminal window after installation. Ghostty defaults to 85% opacity with blur enabled. Starship shows the duration of commands that take at least three seconds and the hostname in SSH sessions.

### OpenCode live background

![Evernight on the OpenCode home screen](assets/opencode-preview.png)

In `/manage`, select **OpenCode → Activate → Yes**. Turn on **Live background** for animation. You can also add it later. Here’s the equivalent in your shell:

```bash
evn install --opencode --activate --live --dry-run
evn install --opencode --activate --live
```

Omit `--live` on first install for the color theme alone. If you omit `--activate`, select `evernight` in OpenCode’s `/themes` menu. Run `/reload` if it hasn’t appeared yet.

The animation runs on the home screen. Chat keeps the color theme. Graphics require a terminal with Kitty Graphics support and a window of at least 80×24 cells. Tested in Ghostty and Kitty 0.45.0 with OpenCode 2.6.7. In `/settings` → OpenCode, lower the original 12.5 FPS to 1–12 FPS or turn off animation to keep a still frame.

## evn commands

Run these commands in your shell. `evn` and `evernight` are interchangeable. **Without component flags, `install` and `uninstall` target all three apps.** Combine `--ghostty`, `--starship` and `--opencode` to select a subset.

| Command | Action |
| --- | --- |
| `evn` | Open the main menu. |
| `evn settings` or `evn preview` | Open preferences with a live preview. |
| `evn install --dry-run` | Review the installation plan without writing files. |
| `evn install --ghostty --starship --shell zsh` | Set up Ghostty and the Zsh prompt. |
| `evn install --opencode --activate` | Install and select the OpenCode color theme. |
| `evn status` | Check all three components. Exit code `1` means at least one is absent or failed a check. |
| `evn update --check` | Compare installed copies with bundled resources and saved preferences. |
| `evn update --opencode --dry-run` | Preview changes to OpenCode and its installed live background. |
| `evn update` | Refresh all installed copies after confirmation. |
| `evn uninstall --opencode` | Remove the OpenCode theme and restore the previous selection after automatic activation. |
| `evn update --help` | List the options for a specific command. |

Starship uses `$SHELL` by default. If you pass `--shell bash` or `--shell zsh` during installation, use the same shell for removal. `--yes` skips confirmation.

## Updates

**Theme:** choose **Update selected** in `/manage` or run `evn update`. The running version of `evn` supplies the files. Manual edits and symlinks block updates. If an update fails, `evn` attempts to restore the previous copies.

**Repository:** run `evn` inside the Evernight clone or set `EVN_REPO` to its path. In `/settings` → Updates, click **Update repository**, check the path and confirm with `y`. This runs `git pull --ff-only` on a clean `main` branch with `origin` pointing to `Gu4rDe/evernight-theme`.

**Auto-update** defaults to off. Enable it and press `s` to save the clone path. Each interactive launch updates that repository in the background. The installed theme and CLI stay unchanged.

**Utility:** to use new files from the repository, run these commands in the updated clone:

```bash
cargo install --locked --path .
evn update --check
evn update
```

<details>
<summary>Updating from GitHub Releases</summary>

`evn update --online --check` looks for a newer `vX.Y.Z` release for your platform. `evn update --online` runs a temporary copy of that release to update the theme. `evn update --self-update` replaces only the running executable. To upgrade both, update the CLI first, then run `evn update`.

Requires `curl`, either `shasum` or `sha256sum`, and a published binary named `evernight-<os>-<arch>` (e.g. `evernight-linux-x86_64`) with a SHA-256 digest in GitHub’s API.

</details>

## Removal and recovery

In `/manage`, press Tab, select components and review the restoration plan. To remove only the OpenCode theme from your shell:

```bash
evn uninstall --opencode --dry-run
evn uninstall --opencode
```

If `evn` activated the OpenCode theme, it restores the previous theme while `evernight` is still selected. If you switched themes yourself, your choice stays active. Removing the theme keeps the utility and its settings. After restoring your files, run `cargo uninstall evernight` to remove the utility itself.

If you see **! Check installation**, run `evn status`. Save manual edits elsewhere, compare the file with `installed` in its adjacent `.evernight` directory and restore the installed version before retrying. The `original` entry holds the previous file or symlink, if any. Keep these directories until removal.

<details>
<summary>Where evn stores files</summary>

Paths are relative to `$XDG_CONFIG_HOME` (default `~/.config`).

| Component | Files |
| --- | --- |
| evn | `evernight/config.toml` stores preferences, including the `[opencode]` section. |
| Ghostty | `ghostty/themes/Evernight` and `ghostty/config.ghostty` if present, otherwise `ghostty/config`. |
| Starship | `starship.toml`. Shell initialization goes in `~/.bashrc` (override with `BASHRC`) or `${ZDOTDIR:-~}/.zshrc`. An existing initialization line stays in place. |
| OpenCode | `opencode/themes/evernight.json`. `--activate` and `--live` also use `opencode/cli.json` and `opencode/cli.json.evernight`. Plugin files: `evernight/live/`. |

Activation and the live background require plain JSON without comments. `evn` preserves other OpenCode settings and plugins, though formatting may change.

</details>

## More options

<details>
<summary>Install the theme with Bash without Rust</summary>

The scripts use repository files and ignore saved `evn` preferences. For the OpenCode color theme:

```bash
git clone https://github.com/Gu4rDe/evernight-theme.git
cd evernight-theme
./install.sh --opencode --dry-run
./install.sh --opencode
./install.sh --opencode --check
```

Choose `evernight` in `/themes`. Rerun the installer to update or use `./uninstall.sh --opencode` to remove. Other flags include `--ghostty`, `--starship`, `--shell=bash` and `--shell=zsh`. Omitting component flags selects all three.

`--symlink` creates links to the checkout. Keep it in place and repeat the flag when updating. `evn install` replaces managed symlinks with copies.

</details>

<details>
<summary>Palette and graphics</summary>

| Interface | Background | Text | Rose accent |
| --- | --- | --- | --- |
| [Ghostty](ghostty/themes/Evernight) and [Starship](starship.toml) | `#1C1C20` | `#FDE1D3` | `#EB8EAA` |
| [OpenCode](opencode/themes/evernight.json) | `#100F14` | `#D4CED3` | `#C88BA7` |

The original `evn` animation runs at 10 FPS in the menu and 2 FPS in settings. The slider sets a shared rate of 1–10 FPS. Ghostty and Kitty support scaling and frame caching when they report window dimensions in pixels. Other terminals, tmux and screen use half-block characters. HD frames were upscaled from 128 to 512 pixels with Real-ESRGAN `realesrgan-x4plus-anime`.

To preview the OpenCode background in a temporary profile, run `./scripts/preview-opencode.sh` from the repository root.

</details>

[Changelog](CHANGELOG.md) · [Local checks](README_AI.md) · [MIT license](LICENSE)
