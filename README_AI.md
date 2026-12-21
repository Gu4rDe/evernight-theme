# Evernight maintenance

See [README](README.md) for paths, flags and recovery. `install.sh` and
`uninstall.sh` share `scripts/manage.sh`. Keep the scripts compatible with
Bash 3.2 and preserve unmanaged startup lines and original symlinks.

`evernight` and `evn` share `src/lib.rs`. `src/theme.rs` embeds the installer
and theme files at build time. Rebuild both binaries after changing these files.
The CLI applies saved preferences when installing copies. The standalone scripts
use the checkout defaults and also support symlinks.

Run checks from the repository root:

```bash
cargo fmt --check
cargo test --locked
cargo build --release --locked --bins
target/release/evernight --version
target/release/evn --version
shellcheck install.sh uninstall.sh scripts/*.sh tests/*.sh
bash tests/install.sh
XDG_CONFIG_HOME="$PWD" ghostty +validate-config
TERM=xterm-256color STARSHIP_CONFIG="$PWD/starship.toml" starship prompt --status 1 --cmd-duration 4000
```

The installer tests use a temporary HOME and simulate startup file selection.
Verify interactive Bash and Zsh separately on each target OS. Do not point
the installer at the checkout as a configuration directory.

Before tagging, compare both version outputs with the `evernight` entries in
`Cargo.toml` and `Cargo.lock`. Update both READMEs and [the changelog](CHANGELOG.md).
In `evn settings`, check the FPS slider with the mouse and arrow keys, save,
and reopen the menu to verify the selected animation.
