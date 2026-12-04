#!/usr/bin/env bash
# Run tests/compat.rs against fresh copies of the PHP-built fixture on each engine.
#
#   scripts/compat/test.sh [sqlite|pgsql|all]   (default: all)
#
# Build the fixture first with scripts/compat/fixture.sh (it reuses the PHP checkout). Each
# engine gets its own restored copy (storage/compat/compat_test.sqlite, or database
# `website_compat_test`), because the tests migrate it and log in, a second one
# (`compat_write`) for the tests that write through HTTP requests, and a third (`compat_notify`)
# for the tests that send notifications. On PostgreSQL it first checks
# that the fixture still matches tests/fixtures/production-schema.sql. Afterwards it checks with PHP's
# own password_verify that the hash the Rust app rehashed still works for the PHP app.
set -euo pipefail

repo="$(cd "$(dirname "$0")/../.." && pwd)"
# shellcheck source=scripts/compat/common.sh
source "$repo/scripts/compat/common.sh"
# shellcheck disable=SC1091
[ -f "$HOME/.cargo/env" ] && source "$HOME/.cargo/env"

engines="${1:-all}"
[ "$engines" = all ] && engines="sqlite pgsql"
[ -f "$out/fixture.json" ] || { echo "no fixture: run scripts/compat/fixture.sh first" >&2; exit 1; }
fixture_now="$(python3 -c 'import json,sys; print(json.load(open(sys.argv[1]))["fixture_now"])' "$out/fixture.json")"
fixture_epoch="$(TZ=America/New_York date -d "$fixture_now" +%s)"

cd "$repo"
for engine in $engines; do
    echo "==> $engine"
    if [ "$engine" = pgsql ]; then
        require_local_servers
        "$repo/scripts/compat/schema-diff.sh" tests/fixtures/production-schema.sql website_fixture \
            || { echo "    the fixture no longer matches the production schema" >&2; exit 1; }
    fi
    if [ "$engine" = sqlite ]; then url="$(restore sqlite compat_test)"; else url="$(restore "$engine" website_compat_test)"; fi
    # Requests can't join a test's transaction, so tests that write through HTTP get their own copy.
    if [ "$engine" = sqlite ]; then write_url="$(restore sqlite compat_write)"; else write_url="$(restore "$engine" website_compat_write)"; fi
    # Notifications commit their writes, because model events and queued mail wait for the commit.
    if [ "$engine" = sqlite ]; then notify_url="$(restore sqlite compat_notify)"; else notify_url="$(restore "$engine" website_compat_notify)"; fi
    COMPAT_REQUIRED=1 COMPAT_DATABASE_URL="$url" COMPAT_WRITE_DATABASE_URL="$write_url" \
        COMPAT_NOTIFICATIONS_DATABASE_URL="$notify_url" \
        COMPAT_FIXTURE_NOW="$fixture_now" COMPAT_FIXTURE_EPOCH="$fixture_epoch" \
        cargo test --quiet --test compat -- --test-threads=4
    # The admin panel's writes commit, so they run after tests/compat.rs has counted the rows.
    COMPAT_REQUIRED=1 COMPAT_DATABASE_URL="$url" COMPAT_FIXTURE_NOW="$fixture_now" COMPAT_FIXTURE_EPOCH="$fixture_epoch" \
        cargo test --quiet --test compat_admin -- --test-threads=1

    case "$engine" in
        sqlite) hash="$(sqlite3 "$out/compat_test.sqlite" "select password from users where email='unverified@518.codes'")" ;;
        pgsql) hash="$(psql -h 127.0.0.1 -U postgres -qtA website_compat_test -c "select password from users where email='unverified@518.codes'")" ;;
    esac
    php -r 'exit(str_starts_with($argv[2], "$2y$13$") && password_verify($argv[1], $argv[2]) ? 0 : 1);' member-password "$hash" \
        && echo "    PHP's password_verify accepts the hash the Rust app rehashed ($engine)" \
        || { echo "    PHP rejected the Rust rehash on $engine" >&2; exit 1; }
done
