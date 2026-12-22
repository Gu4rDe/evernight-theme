#!/usr/bin/env bash
set -euo pipefail

die() { printf 'Error: %s\n' "$*" >&2; exit 1; }
exists() { [[ -e $1 || -L $1 ]]; }

action=$1
shift
root=$(cd "$(dirname "$0")/.." && pwd -P)
config=${XDG_CONFIG_HOME:-$HOME/.config}
shell=${SHELL:-bash}
shell=${shell##*/}
ghostty=0 starship=0 opencode=0
mode=copy
dry=0
yes=0
case $(uname -s) in Linux|Darwin) ;; *) die "Requires Linux or macOS";; esac
for arg in "$@"; do
    case $arg in
        --starship) starship=1 ;;
        --ghostty) ghostty=1 ;;
        --opencode) opencode=1 ;;
        --shell=bash|--shell=zsh) shell=${arg#*=} ;;
        --dry-run) dry=1 ;;
        --yes|-y) yes=1 ;;
        --symlink) mode='link' ;;
        --check) [[ $action == install ]] || die "Use install.sh --check"; action=check ;;
        --help|-h)
            echo "Usage: ./$action.sh [--starship] [--ghostty] [--opencode] [--shell=bash|--shell=zsh] [--dry-run]"
            echo "Select evernight in OpenCode via /themes."
            echo "Install: --symlink or --check. Uninstall: --yes."
            exit 0 ;;
        *) die "Unknown option: $arg" ;;
    esac
done
if (( !ghostty && !starship && !opencode )); then ghostty=1 starship=1 opencode=1; fi
theme=$config/opencode/themes/evernight.json
[[ $action == install || $mode == copy ]] || die "--symlink requires install"
[[ $config == /* ]] || die "Expected absolute config path"
target=$config/ghostty/config
if exists "$target.ghostty.evernight" || { exists "$target.ghostty" && ! exists "$target.evernight"; }; then
    target=$target.ghostty
fi
# Internal menu queries use ownership records, even when installed files differ.
if [[ $action == inventory ]]; then
    if exists "$target.evernight" || exists "$config/ghostty/themes/Evernight.evernight"; then echo ghostty; fi
    if exists "$config/starship.toml.evernight"; then echo starship; fi
    if exists "${BASHRC:-$HOME/.bashrc}.evernight"; then echo bash; fi
    if exists "${ZDOTDIR:-$HOME}/.zshrc.evernight"; then echo zsh; fi
    if exists "$theme.evernight"; then echo opencode; fi
    exit 0
fi
if [[ $starship == 1 && $action != update ]]; then
    case $shell in
        bash) rc=${BASHRC:-$HOME/.bashrc} ;;
        zsh) rc=${ZDOTDIR:-$HOME}/.zshrc ;;
        *) die "Choose --shell=bash or --shell=zsh" ;;
    esac
    [[ $rc == /* ]] || die "Expected absolute shell startup path"
    if [[ $action != uninstall ]]; then
        command -v starship >/dev/null || die "Install Starship first"
    fi
fi

# A private directory beside each target holds its original and last installed
# version. Renaming a symlink preserves the link without writing through it.
preview() {
    # The menu requests NUL-delimited records so paths can contain whitespace.
    if [[ ${EVERNIGHT_PLAN:-} == 1 && $dry == 1 ]]; then
        local kind=create
        if [[ $action == uninstall ]]; then
            if [[ $1 == startup ]] && ! cmp -s "$2" "$2.evernight/installed"; then kind=clean
            elif exists "$2.evernight/original"; then kind=restore
            else kind=remove
            fi
        elif [[ $1 == same ]]; then kind=same
        elif [[ -L $2 ]]; then kind='link'
        elif exists "$2"; then kind=update
        fi
        printf '%s\t%s\0' "$kind" "$2"
    elif [[ -n $3 ]]; then
        echo "$3: $2"
    fi
}

same() {
    if [[ -L $1 || -L $2 ]]; then
        [[ -L $1 && -L $2 && $(readlink "$1") == "$(readlink "$2")" ]]
    else
        [[ -f $1 && -f $2 ]] && cmp -s "$1" "$2"
    fi
}

manage() {
    local src=$1 dst=$2 state=$2.evernight saved=0
    if [[ $action == update ]]; then
        exists "$state" || return 0
        [[ ! -L $dst ]] || die "Refusing to replace a linked configuration: $dst"
    fi
    [[ -f $src ]] || die "Missing source: $src"
    if [[ ! -L $dst && $src -ef $dst && $action != check ]]; then
        die "Refusing to replace the source file: $dst"
    fi
    [[ ! -d $dst ]] || die "Unexpected directory: $dst"
    if exists "$state"; then
        [[ -d $state && ! -L $state && -f $state/managed ]] || die "Inspect $state"
        same "$dst" "$state/installed" || die "Modified or missing: $dst. Original retained in $state"
        saved=1
    fi
    if [[ $action == check ]]; then
        cmp -s "$src" "$dst" || die "Missing or outdated: $dst"
        echo "OK: $dst"
        return
    fi
    if [[ $action == uninstall ]]; then
        (( saved )) || return 0
        if (( !apply )); then preview restore "$dst" Restore; return; fi
        rm "$dst"
        if exists "$state/original"; then mv "$state/original" "$dst"; fi
        rm "$state/installed" "$state/managed"
        rmdir "$state"
        return
    fi
    if (( saved )); then
        if [[ $mode == copy && ! -L $dst ]] && cmp -s "$src" "$dst"; then
            preview same "$dst" ""
            return
        fi
        if [[ $mode == link && -L $dst && $(readlink "$dst") == "$src" ]]; then return; fi
    fi
    if (( !apply )); then preview change "$dst" "Install ($mode)"; return; fi
    mkdir -p "$(dirname "$dst")"
    if (( !saved )); then
        mkdir -m 700 "$state"
        touch "$state/managed"
    fi
    if [[ $mode == link ]]; then
        ln -s "$src" "$state/new"
        ln -s "$src" "$state/snapshot"
    else
        cp "$src" "$state/new"
        cp "$state/new" "$state/snapshot"
    fi
    if (( !saved )) && exists "$dst"; then mv "$dst" "$state/original"; fi
    mv -f "$state/new" "$dst"
    mv -f "$state/snapshot" "$state/installed"
}

startup() {
    local begin='# >>> Evernight >>>' end='# <<< Evernight <<<' init tmp
    local state=$rc.evernight
    init="eval \"\$(starship init $shell)\""
    [[ ! -e $rc || -f $rc ]] || die "Invalid startup file: $rc"
    if [[ -f $rc ]] && grep -Fxq "$begin" "$rc"; then
        awk -v b="$begin" -v e="$end" -v i="$init" '
            $0==b { count++; if ((getline) != 1 || $0!=i || (getline) != 1 || $0!=e) exit 1 }
            END { if(count!=1) exit 1 }
        ' "$rc" || die "Edited Evernight block in $rc"
        [[ -d $state && ! -L $state && -f $state/installed ]] || die "Unmanaged block: $rc"
        if [[ $action != uninstall ]]; then preview same "$rc" OK; return; fi
    else
        if exists "$state"; then die "Missing Evernight block: $rc. Inspect $state"; fi
        [[ $action != uninstall ]] || return 0
        if [[ -f $rc ]] && grep -Fxq "$init" "$rc"; then preview same "$rc" "Existing init"; return; fi
        [[ $action != check ]] || die "Missing initialization: $rc"
    fi
    [[ ! -L $rc ]] || die "Refusing to edit symlink: $rc. Set BASHRC or ZDOTDIR."
    if (( !apply )); then preview startup "$rc" "$action Starship block"; return; fi
    mkdir -p "$(dirname "$rc")"
    if [[ $action == uninstall ]] && cmp -s "$rc" "$state/installed"; then
        if [[ -f $state/original ]]; then mv "$state/original" "$rc"; else rm "$rc"; fi
        rm "$state/installed"
        rmdir "$state"
        return
    fi
    tmp=$(mktemp "$rc.XXXXXXXX")
    if [[ -f $rc ]]; then cp -p "$rc" "$tmp"; fi
    if [[ $action == uninstall ]]; then
        awk -v b="$begin" '$0==b {getline; getline; next} 1' "$rc" > "$tmp"
    else
        mkdir -m 700 "$state"
        if [[ -f $rc ]]; then cp -p "$rc" "$state/original"; fi
        if [[ -s $tmp && -n $(tail -c 1 "$tmp") ]]; then printf '\n' >> "$tmp"; fi
        printf '%s\n' "$begin" "$init" "$end" >> "$tmp"
        cp "$tmp" "$state/installed"
    fi
    mv "$tmp" "$rc"
    if [[ $action == uninstall ]]; then
        rm -f "$state/original" "$state/installed"
        rmdir "$state"
    fi
}

run() {
    if (( ghostty )); then
        manage "$root/ghostty/themes/Evernight" "$config/ghostty/themes/Evernight"
        manage "$root/ghostty/config" "$target"
    fi
    if (( starship )); then
        manage "$root/starship.toml" "$config/starship.toml"
        if [[ $action != update ]]; then startup; fi
    fi
    if (( opencode )); then
        if [[ $action == uninstall && ${EVERNIGHT_CLI:-} != 1 ]] && exists "$config/opencode/cli.json.evernight"; then
            die "Use evn uninstall --opencode to restore the previous OpenCode theme first"
        fi
        manage "$root/opencode/themes/evernight.json" "$theme"
        if [[ ${EVERNIGHT_LIVE:-0} == 1 ]]; then
            local live=$config/evernight/live
            local file dir
            for dir in "$config/evernight" "$live" "$live/assets" "$live/opencode" \
                       "$live/opencode/plugins" "$live/opencode/plugins/evernight"; do
                [[ ! -L $dir && ( ! -e $dir || -d $dir ) ]] || die "Inspect $dir"
            done
            for file in assets/evernight-concept.png assets/evernight-frames.bin \
                        opencode/plugins/evernight/{layout.ts,animation.ts,tui.ts,package.json}; do
                manage "$root/$file" "$live/$file"
            done
            if [[ $action == uninstall && $apply == 1 ]]; then
                rmdir "$live/opencode/plugins/evernight" "$live/opencode/plugins" \
                      "$live/opencode" "$live/assets" "$live" 2>/dev/null || :
            fi
        fi
    fi
}

# Validate every selected target before changing any of them.
apply=0
run
if (( dry )) || [[ $action == check ]]; then exit 0; fi
if [[ $action == uninstall && $yes == 0 ]]; then
    read -rp 'Restore the original files? [y/N] ' answer
    [[ $answer == y || $answer == Y || $answer == yes ]] || exit 0
fi
apply=1
run
if (( ghostty || starship )); then echo "Done. Restart the terminal and shell."; fi
if [[ $action == install && $opencode == 1 && ${EVERNIGHT_CLI:-} != 1 ]]; then echo "OpenCode: /themes → evernight"; fi
