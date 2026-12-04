#!/usr/bin/env bash
# The local PostgreSQL server (production runs PostgreSQL) for tests, the compatibility fixture,
# and screenshots.
#
#   scripts/dev/db.sh init       create the data directory (idempotent; .agents/setup runs it)
#   scripts/dev/db.sh postgres   run PostgreSQL in the foreground on 127.0.0.1:5432
#   scripts/dev/db.sh wait       wait until it accepts connections
#
# .amp/services.yaml runs it as a supervised service, so in an orb start it with
# `amp orb services ensure`. It trusts local connections as `postgres` without a password, and is
# tuned for speed, not durability.
set -euo pipefail

# Production runs PostgreSQL 18 (Laravel Cloud), so the local server and clients are 18 too.
pg_bin=/usr/lib/postgresql/18/bin
data="${WEBSITE_DB_DATA:-$HOME/.local/share/website-rust}/postgres-18"

init_postgres() {
    [ -f "$data/PG_VERSION" ] && return
    mkdir -p "$data"
    "$pg_bin/initdb" -D "$data" -U postgres --auth=trust --encoding=UTF8 --locale=C.UTF-8 >/dev/null
    cat >> "$data/postgresql.conf" <<'EOF'
listen_addresses = '127.0.0.1'
port = 5432
unix_socket_directories = '/tmp'
fsync = off
synchronous_commit = off
full_page_writes = off
max_connections = 200
EOF
}


case "${1:-}" in
    init)
        init_postgres
        ;;
    postgres)
        init_postgres
        exec "$pg_bin/postgres" -D "$data"
        ;;
    wait)
        for _ in $(seq 1 60); do
            if "$pg_bin/pg_isready" -q -h 127.0.0.1 -U postgres; then
                exit 0
            fi
            sleep 1
        done
        echo "PostgreSQL is not accepting connections; run: amp orb services ensure" >&2
        exit 1
        ;;
    *)
        sed -n '2,11p' "$0" >&2
        exit 2
        ;;
esac
