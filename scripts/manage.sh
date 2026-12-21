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
component=all
mode=copy
dry=0
yes=0
case $(uname -s) in Linux|Darwin) ;; *) die "Requires Linux or macOS";; esac
for arg in "$@"; do
    case $arg in
        --starship|--ghostty)
            [[ $component == all ]] || die "Select one component or omit both flags"
            component=${arg#--} ;;
        --shell=bash|--shell=zsh) shell=${arg#*=} ;;
        --dry-run) dry=1 ;;
        --yes|-y) yes=1 ;;
        --symlink) mode='link' ;;
        --check) [[ $action == install ]] || die "Use install.sh --check"; action=check ;;
        --help|-h)
            echo "Usage: ./$action.sh [--starship|--ghostty] [--shell=bash|--shell=zsh] [--dry-run]"
            echo "Install: --symlink or --check. Uninstall: --yes."
            exit 0 ;;
        *) die "Unknown option: $arg" ;;
    esac
done
[[ $action == install || $mode == copy ]] || die "--symlink requires install"
[[ $config == /* ]] || die "Expected absolute config path"
if [[ $component != ghostty ]]; then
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
same() {
    if [[ -L $1 || -L $2 ]]; then
        [[ -L $1 && -L $2 && $(readlink "$1") == "$(readlink "$2")" ]]
    else
        [[ -f $1 && -f $2 ]] && cmp -s "$1" "$2"
    fi
}

manage() {
    local src=$1 dst=$2 state=$2.evernight saved=0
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
        if (( !apply )); then echo "Restore: $dst"; return; fi
        rm "$dst"
        if exists "$state/original"; then mv "$state/original" "$dst"; fi
        rm "$state/installed" "$state/managed"
        rmdir "$state"
        return
    fi
    if (( saved )); then
        if [[ $mode == copy && ! -L $dst ]] && cmp -s "$src" "$dst"; then return; fi
        if [[ $mode == link && -L $dst && $(readlink "$dst") == "$src" ]]; then return; fi
    fi
    if (( !apply )); then echo "Install ($mode): $dst"; return; fi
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
        if [[ $action != uninstall ]]; then echo "OK: $rc"; return; fi
    else
        if exists "$state"; then die "Missing Evernight block: $rc. Inspect $state"; fi
        [[ $action != uninstall ]] || return 0
        if [[ -f $rc ]] && grep -Fxq "$init" "$rc"; then echo "Existing init: $rc"; return; fi
        [[ $action != check ]] || die "Missing initialization: $rc"
    fi
    [[ ! -L $rc ]] || die "Refusing to edit symlink: $rc. Set BASHRC or ZDOTDIR."
    if (( !apply )); then echo "$action Starship block: $rc"; return; fi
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
    if [[ $component != starship ]]; then
        local target=$config/ghostty/config
        if exists "$target.ghostty.evernight" || { exists "$target.ghostty" && ! exists "$target.evernight"; }; then
            target=$target.ghostty
        fi
        manage "$root/ghostty/themes/Evernight" "$config/ghostty/themes/Evernight"
        manage "$root/ghostty/config" "$target"
    fi
    if [[ $component != ghostty ]]; then
        manage "$root/starship.toml" "$config/starship.toml"
        startup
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
echo "Done. Restart the terminal and shell."
