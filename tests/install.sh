#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/.."
sandbox=$(mktemp -d "${TMPDIR:-/tmp}/evernight.XXXXXXXX")
trap 'rm -rf "$sandbox"' EXIT
export HOME="$sandbox/home with spaces" SHELL=/bin/bash
export XDG_CONFIG_HOME="$HOME/config" ZDOTDIR="$HOME/zsh"
unset BASHRC STARSHIP_CONFIG
cfg=$XDG_CONFIG_HOME
rc=$HOME/.bashrc
mkdir -p "$HOME"
if ! command -v starship >/dev/null; then
    ln -s /bin/true "$sandbox/starship"
    export PATH="$sandbox:$PATH"
fi
reject() {
    if "$@" >/dev/null 2>&1; then echo "Unexpected success: $*" >&2; exit 1; fi
}
reject ./install.sh --invalid
./install.sh --dry-run
[[ ! -e $cfg && ! -e $rc ]]
./install.sh
./install.sh --check
./install.sh
[[ $(grep -c 'starship init' "$rc") == 1 ]]
./uninstall.sh --yes
[[ ! -e $rc && ! -e $cfg/starship.toml && ! -e $cfg/ghostty/config ]]

echo 'old' > "$HOME/old"
ln -s "$HOME/old" "$cfg/starship.toml"
echo 'legacy' > "$cfg/ghostty/config"
echo 'personal' > "$cfg/ghostty/config.ghostty"
echo 'alias a=true' > "$rc"
./install.sh --symlink
./install.sh --symlink
[[ -L $cfg/starship.toml && -L $cfg/ghostty/config.ghostty ]]
./install.sh --check
./install.sh
[[ ! -L $cfg/starship.toml && $(cat "$HOME/old") == old ]]
echo '# custom' >> "$cfg/starship.toml"
reject ./uninstall.sh --yes
reject ./install.sh
reject ./install.sh --check
cmp ghostty/config "$cfg/ghostty/config.ghostty"
cp starship.toml "$cfg/starship.toml"
echo 'alias b=true' >> "$rc"
./uninstall.sh --yes
[[ -L $cfg/starship.toml && $(cat "$cfg/starship.toml") == old ]]
[[ $(cat "$cfg/ghostty/config") == legacy && $(cat "$cfg/ghostty/config.ghostty") == personal ]]
[[ $(cat "$rc") == $'alias a=true\nalias b=true' ]]

./install.sh --starship --shell=zsh
grep -Fqx "eval \"\$(starship init zsh)\"" "$ZDOTDIR/.zshrc"
./uninstall.sh --starship --shell=zsh --yes
[[ ! -e $ZDOTDIR/.zshrc ]]
echo "eval \"\$(starship init bash)\"" >> "$rc"
cp "$rc" "$sandbox/original"
./install.sh --starship
./uninstall.sh --starship --yes
cmp "$rc" "$sandbox/original"
./install.sh --ghostty
[[ -L $cfg/starship.toml ]]
./uninstall.sh --ghostty --yes
echo "All installer checks passed."
