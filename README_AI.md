# Evernight maintenance

See [README](README.md) for paths, flags and recovery. `install.sh` and
`uninstall.sh` share `scripts/manage.sh`. Keep the scripts compatible with
Bash 3.2 and preserve unmanaged startup lines and original symlinks.

Run checks manually from the repository root:

```bash
shellcheck install.sh uninstall.sh scripts/*.sh tests/*.sh
bash tests/install.sh
XDG_CONFIG_HOME="$PWD" ghostty +validate-config
STARSHIP_CONFIG="$PWD/starship.toml" starship prompt --status 1 --cmd-duration 4000
```

The installer tests use a temporary HOME and simulate startup file selection.
Verify interactive Bash and Zsh separately on each target OS. Do not point
the installer at the checkout as a configuration directory.
