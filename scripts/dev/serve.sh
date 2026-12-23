#!/usr/bin/env bash
# Run the Rust site locally against a SQLite database.
#
#   scripts/dev/serve.sh   (listens on $PORT, default 8000)
#
# .amp/services.yaml runs it as the `web` service with a portal. It builds the frontend assets
# when they're missing, runs the migrations on storage/dev.sqlite, and the first time seeds
# it with the test user, the organizers (password `password`), and a month of map meetups.
# Delete storage/dev.sqlite to start over.
set -euo pipefail

repo="$(cd "$(dirname "$0")/../.." && pwd)"
cd "$repo"
# shellcheck disable=SC1091
[ -f "$HOME/.cargo/env" ] && source "$HOME/.cargo/env"

[ -f public/build/manifest.json ] || npm run build
db="$repo/storage/dev.sqlite"
seed=false
if [ ! -f "$db" ]; then
    touch "$db"
    seed=true
fi

export APP_ENV=local APP_DEBUG=true APP_NAME=518.codes
export APP_KEY="${APP_KEY:-base64:NTE4LWNvZGVzLWRldi1rZXktMDAwMDAwMDAwMDAwMDA=}"
export APP_URL="${PUBLIC_URL:-http://localhost:${PORT:-8000}}"
export DB_CONNECTION=sqlite DATABASE_URL="sqlite://$db"
export SESSION_DRIVER=database CACHE_STORE=database QUEUE_CONNECTION=sync
export SERVER_HOST=127.0.0.1 SERVER_PORT="${PORT:-8000}"

cargo build --quiet
target/debug/website migrate --force
if $seed; then
    for seeder in database team mock_map_events; do
        target/debug/website db:seed "$seeder" --force
    done
fi
exec target/debug/website
