#!/usr/bin/env bash
# Compare two PostgreSQL schemas, ignoring the Rust app's additive rust_* tables.
#
#   scripts/compat/schema-diff.sh <a> <b>
#
# Each side is a database name on the local server (such as website_fixture, which the PHP app
# built) or a .sql file from `pg_dump --schema-only` (such as the live database's dump). A file is
# loaded into a scratch database first, so both sides go through the same pg_dump and compare
# column types, nullability, defaults, indexes, constraints, and sequences. `migrations` rows are
# compared too (id, name, and batch) when both sides have them. Exits 1 when the schemas differ.
set -euo pipefail

repo="$(cd "$(dirname "$0")/../.." && pwd)"
# shellcheck source=scripts/compat/common.sh
source "$repo/scripts/compat/common.sh"
require_local_servers

psql_() { psql -h 127.0.0.1 -U postgres -v ON_ERROR_STOP=1 -qtA "$@"; }

database_for() {
    local side="$1" scratch="$2"
    if [ -f "$side" ]; then
        psql_ -c "DROP DATABASE IF EXISTS $scratch WITH (FORCE)" -c "CREATE DATABASE $scratch" >/dev/null
        # A dump from another server may name roles or extensions this one lacks; keep going.
        psql -h 127.0.0.1 -U postgres -q "$scratch" < "$side" >/dev/null 2>"$out/$scratch.load.log" || true
        echo "$scratch"
    else
        echo "$side"
    fi
}

normalize() {
    local database="$1"
    pg_dump -h 127.0.0.1 -U postgres --schema-only --no-owner --no-privileges --no-comments "$database" \
        | grep -v -E '^(--|SET |SELECT pg_catalog.set_config|\\(un)?restrict )' \
        | sed -E 's/[[:space:]]+$//' \
        | awk 'BEGIN { RS=""; ORS="\n\n" } !/rust_/' \
        | sed '/^$/N;/^\n$/D'
    if [ "$(psql_ "$database" -c "select to_regclass('public.migrations') is not null")" = t ]; then
        echo "-- migrations rows (id, migration, batch)"
        psql_ "$database" -c "select id || ' ' || migration || ' ' || batch from migrations where migration not like '%rust_%' order by id"
    fi
}

a="$(database_for "$1" schema_diff_a)"
b="$(database_for "$2" schema_diff_b)"
normalize "$a" > "$out/schema-a.sql"
normalize "$b" > "$out/schema-b.sql"
diff -u --label "$1" --label "$2" "$out/schema-a.sql" "$out/schema-b.sql" || exit 1
echo "The schemas match."
