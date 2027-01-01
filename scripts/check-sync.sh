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
if [ "${1:-}" = "--include-ui-settings" ]; then
    check shared/settings.json ../hexu-ui/testdata/cli-settings.json
fi
exit "$status"
