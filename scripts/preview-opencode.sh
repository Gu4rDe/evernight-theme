#!/usr/bin/env bash
# Run from a graphics-capable terminal. Keep the private service and all
# OpenCode state separate from the user's regular installation.
set -eu
root=$(cd "$(dirname "$0")/.." && pwd)
binary=$(command -v opencode)
dir=$(mktemp -d /tmp/evernight-preview.XXXXXXXX)
trap 'rm -rf -- "$dir"' EXIT
export HOME="$dir" XDG_CONFIG_HOME="$dir/config" XDG_CACHE_HOME="$dir/cache"
export XDG_DATA_HOME="$dir/data" XDG_STATE_HOME="$dir/state"
unset OPENCODE_CLI_CONFIG_CONTENT OPENCODE_CONFIG OPENCODE_CONFIG_CONTENT OPENCODE_CONFIG_DIR
config="$XDG_CONFIG_HOME/opencode"
mkdir -p "$config/themes"
cp "$root/opencode/themes/evernight.json" "$config/themes/"
ln -s "$root" "$dir/repo"
cd "$dir"
plugin="file://$dir/repo/opencode/plugins/evernight"
case "${1:-}" in
  "") plugins="\"$plugin\"" ;;
  --static) plugins="{\"package\":\"$plugin\",\"options\":{\"animation\":false}}" ;;
  --theme-only) plugins="" ;;
  *) echo "Usage: $0 [--static|--theme-only]" >&2; exit 2 ;;
esac
printf '{"theme":{"name":"evernight"},"plugins":[%s]}\n' "$plugins" > "$config/cli.json"
"$binary" --standalone
