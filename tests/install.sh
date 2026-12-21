#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/.."
sandbox=$(mktemp -d "${TMPDIR:-/tmp}/evernight.XXXXXXXX")
trap 'rm -rf "$sandbox"' EXIT
export HOME="$sandbox/home with spaces" SHELL=/bin/bash
export XDG_CONFIG_HOME="$HOME/config" ZDOTDIR="$HOME/zsh"
unset BASHRC STARSHIP_CONFIG
cfg=$XDG_CONFIG_HOME
theme=$cfg/opencode/themes/evernight.json
cli=$cfg/opencode/cli.json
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
inventory() { bash scripts/manage.sh inventory; }
[[ -z $(inventory) ]]
bash scripts/manage.sh update
check_plan() {
    EVERNIGHT_PLAN=1 ./install.sh --dry-run > "$sandbox/plan"
    printf '%s\t%s\0' "$1" "$cfg/ghostty/themes/Evernight" "$2" "$3" \
        "$4" "$cfg/starship.toml" "$5" "$rc" "$1" "$theme" > "$sandbox/expected"
    cmp "$sandbox/expected" "$sandbox/plan"
}
check_plan create create "$cfg/ghostty/config" create create
./install.sh --dry-run
[[ ! -e $cfg && ! -e $rc ]]
./install.sh
./install.sh --check
[[ $(inventory) == $'ghostty\nstarship\nbash\nopencode' ]]
EVERNIGHT_PLAN=1 ./uninstall.sh --dry-run > "$sandbox/remove"
printf 'remove\t%s\0' "$cfg/ghostty/themes/Evernight" "$cfg/ghostty/config" "$cfg/starship.toml" "$rc" "$theme" > "$sandbox/expected"
cmp "$sandbox/expected" "$sandbox/remove"
check_plan same same "$cfg/ghostty/config" same same
./install.sh
[[ $(grep -c 'starship init' "$rc") == 1 ]]
./uninstall.sh --yes
[[ ! -e $rc && ! -e $cfg/starship.toml && ! -e $cfg/ghostty/config ]]

echo 'old' > "$HOME/old"
ln -s "$HOME/old" "$cfg/starship.toml"
echo 'legacy' > "$cfg/ghostty/config"
echo 'personal' > "$cfg/ghostty/config.ghostty"
echo 'alias a=true' > "$rc"
check_plan create update "$cfg/ghostty/config.ghostty" link update
./install.sh --symlink
./install.sh --symlink
[[ -L $cfg/starship.toml && -L $cfg/ghostty/config.ghostty ]]
reject bash scripts/manage.sh update
check_plan link link "$cfg/ghostty/config.ghostty" link same
./install.sh --check
./install.sh
[[ ! -L $cfg/starship.toml && $(cat "$HOME/old") == old ]]
echo '# custom' >> "$cfg/starship.toml"
[[ $(inventory) == $'ghostty\nstarship\nbash\nopencode' ]]
reject bash scripts/manage.sh update
reject ./uninstall.sh --yes
reject ./install.sh
reject ./install.sh --check
cmp ghostty/config "$cfg/ghostty/config.ghostty"
cp starship.toml "$cfg/starship.toml"
echo 'alias b=true' >> "$rc"
EVERNIGHT_PLAN=1 ./uninstall.sh --dry-run > "$sandbox/remove"
printf 'remove\t%s\0restore\t%s\0restore\t%s\0clean\t%s\0remove\t%s\0' \
    "$cfg/ghostty/themes/Evernight" "$cfg/ghostty/config.ghostty" "$cfg/starship.toml" "$rc" "$theme" > "$sandbox/expected"
cmp "$sandbox/expected" "$sandbox/remove"
./uninstall.sh --yes
[[ -L $cfg/starship.toml && $(cat "$cfg/starship.toml") == old ]]
[[ $(cat "$cfg/ghostty/config") == legacy && $(cat "$cfg/ghostty/config.ghostty") == personal ]]
[[ $(cat "$rc") == $'alias a=true\nalias b=true' ]]

./install.sh --starship --shell=zsh
[[ $(inventory) == $'starship\nzsh' ]]
grep -Fqx "eval \"\$(starship init zsh)\"" "$ZDOTDIR/.zshrc"
./uninstall.sh --starship --shell=zsh --yes
[[ ! -e $ZDOTDIR/.zshrc ]]
echo "eval \"\$(starship init bash)\"" >> "$rc"
cp "$rc" "$sandbox/original"
./install.sh --starship
./uninstall.sh --starship --yes
cmp "$rc" "$sandbox/original"
./install.sh --ghostty
[[ $(inventory) == ghostty ]]
bash scripts/manage.sh update
[[ -L $cfg/starship.toml ]]
./uninstall.sh --ghostty --yes
[[ -z $(inventory) ]]
export SHELL=/bin/fish
./install.sh --ghostty --opencode
[[ ! -e $cli && $(inventory) == $'ghostty\nopencode' ]]
./uninstall.sh --ghostty --opencode --yes
echo '{"theme":{"name":"old","mode":"system"},"mouse":true}' > "$sandbox/preferences"
cp "$sandbox/preferences" "$cli"
reject ./install.sh --opencode --activate
./install.sh --opencode
./install.sh --opencode --check
cmp "$sandbox/preferences" "$cli"
echo 'edited' >> "$theme"
reject ./uninstall.sh --opencode --yes
cp opencode/themes/evernight.json "$theme"
./uninstall.sh --opencode --yes
cmp "$sandbox/preferences" "$cli"
[[ ! -e $cli.evernight && ! -e $theme ]]
echo "All installer checks passed."
