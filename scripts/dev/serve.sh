#!/usr/bin/env bash
# Run the Rust site locally against a copy of the PHP-built SQLite fixture.
#
#   scripts/dev/serve.sh   (listens on $PORT, default 8000)
#
# .amp/services.yaml runs it as the `web` service with a portal. It builds the frontend assets
# when they're missing, copies storage/compat/fixture.sqlite to storage/compat/dev.sqlite the first
# time (build the fixture with scripts/compat/fixture.sh sqlite), and runs the Rust migrations on
# the copy, which is a no-op apart from the additive rust_* tables.
set -euo pipefail

repo="$(cd "$(dirname "$0")/../.." && pwd)"
cd "$repo"
# shellcheck disable=SC1091
[ -f "$HOME/.cargo/env" ] && source "$HOME/.cargo/env"

[ -f public/build/manifest.json ] || npm run build
# WEBSITE_DB serves another SQLite database, such as the screenshot scripts' fixture copy.
db="${WEBSITE_DB:-$repo/storage/compat/dev.sqlite}"
if [ -z "${WEBSITE_DB:-}" ]; then
    [ -f storage/compat/fixture.sqlite ] || scripts/compat/fixture.sh sqlite
    [ -f "$db" ] || cp storage/compat/fixture.sqlite "$db"
fi

export APP_ENV=local APP_DEBUG=true APP_NAME=518.codes
export APP_KEY="${APP_KEY:-base64:NTE4LWNvZGVzLWRldi1rZXktMDAwMDAwMDAwMDAwMDA=}"
export APP_URL="${PUBLIC_URL:-http://localhost:${PORT:-8000}}"
export DB_CONNECTION=sqlite DATABASE_URL="sqlite://$db"
export SESSION_DRIVER=database CACHE_STORE=database QUEUE_CONNECTION=sync
export SERVER_HOST=127.0.0.1 SERVER_PORT="${PORT:-8000}"

cargo build --quiet
target/debug/website migrate --force
exec target/debug/website
