# Changelog

## Unreleased

- Added the OpenCode V2 dark theme with optional activation and restoration
  in `/manage` and the CLI. Shell scripts install the theme file only.
  Component flags can now be combined.

- Combined installation and removal in `/manage`. The menu shows available
  actions per component, previews file changes and defaults to No on confirmation.
- Added `a` in settings to save preferences and update installed copies only.

## 2.0.0

- Added the `evernight` and `evn` commands with English and Russian menus,
  a live settings preview and saved preferences.
- Added animated HD and Pixel Art menus with adjustable scaling and an FPS
  slider controlled by mouse or keyboard.
- Bundled the theme and Bash installer with the CLI. Use `evn install --dry-run`
  to review changes, `evn status` to check both components and `evn uninstall`
  to restore original files.

### Upgrading from the scripts

Existing script installations can keep using `./install.sh`. If you installed
with `--symlink`, running `evn install` replaces managed links with copies.
To keep tracking the checkout, continue using `./install.sh --symlink`.
