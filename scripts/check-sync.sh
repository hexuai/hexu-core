#!/bin/sh
set -eu
cd "$(dirname "$0")/.."
status=0
check() {
    if ! diff -u "$1" "$2"; then
        status=1
    fi
}

check shared/settings.json ../hexu-cli/src/settings.json
check shared/standard-paseo.ts ../hexu-cli/standard-paseo.ts
check shared/standard-paseo.ts ../hexu-ui/standard-paseo.ts
check scripts/tp-wire-fixture.ts ../hexu-server/scripts/tp-wire-fixture.ts
check scripts/tp-wire-fixture.ts ../hexu-ui/scripts/tp-wire-fixture.ts
check crates/hexu-events/src/lib.rs ../hexu-server/src/projection/mod.rs
check crates/hexu-turbopaseo/src/line_diff.rs ../hexu-ui/src/line_diff.rs
check crates/hexu-turbopaseo/src/turbopaseo.rs ../hexu-ui/src/turbopaseo.rs
for file in ../hexu-ui/src/turbopaseo/*.rs; do
    case "$file" in */tests.rs) continue ;; esac
    check "crates/hexu-turbopaseo/src/turbopaseo/${file##*/}" "$file"
done
for version in 1 3; do
    check "crates/hexu-turbopaseo/testdata/tp$version.bin" "../hexu-ui/testdata/tp$version.bin"
done
sha256sum -c scripts/upstream.sha256 || status=1
if [ "${1:-}" = "--include-ui-settings" ]; then
    check shared/settings.json ../hexu-ui/testdata/cli-settings.json
fi
exit "$status"
