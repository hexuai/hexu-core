#!/bin/sh
# Compare known cross-repo inputs without running sibling code or modifying it.
set -eu
cd "$(dirname "$0")/../.."
status=0
review() {
    printf 'REVIEW  %s\n' "$1"
    status=1
}
compare() {
    if ! cmp -s "$1" "$2"; then
        review "$1 differs from $2 or is missing"
    fi
}

for repo in brand site hexu hexu-backend hexu-cli hexu-cloud hexu-core hexu-paseo hexu-plugins hexu-runner hexu-server hexu-ui; do
    if [ -d "$repo" ] && rev=$(git -C "$repo" rev-parse --short HEAD 2>/dev/null); then
        printf '%-16s%s\n' "$repo" "$rev"
    else
        review "$repo unavailable"
    fi
done

for file in paseo_home.rs register-linux.sh register-windows.ps1 url_handlers.rs; do
    compare "hexu-cli/src/install_shared/$file" "hexu/installer/src/$file"
    compare "hexu-cli/src/install_shared/$file" "hexu-ui/install/$file"
done
compare hexu-cli/src/settings.json hexu-ui/testdata/cli-settings.json

if [ -r hexu-ui/manager-files.txt ]; then
    while IFS= read -r file || [ -n "$file" ]; do
        case "$file" in
            ""|/*|*..*) review "invalid Manager file name"; continue ;;
        esac
        compare "hexu/plugins/manager/$file" "hexu-ui/bundled-plugins/manager/$file"
    done < hexu-ui/manager-files.txt
else
    review "UI Manager pack list unavailable"
fi

if grep -q 'wasm-native.ts' hexu-server/scripts/wasm-package.test.ts &&
    [ ! -f hexu-paseo/packages/server/src/server/plugins/wasm-native.ts ]; then
    review "server packaging expects the Paseo wasm-native.ts bridge"
fi
if [ -f hexu/.gitmodules ]; then
    missing=$(git -C hexu submodule status | sed -n 's/^-[^ ]* //p')
    if [ -n "$missing" ]; then
        review "uninitialized submodules in hexu"
        printf '%s\n' "$missing"
    fi
fi
exit "$status"
