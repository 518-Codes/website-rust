#!/usr/bin/env bash
# Capture before/after screenshots of every page in docs/screenshots/manifest.json.
#
#   scripts/screenshots/capture.sh [--shots before|after|before,after] [slug ...]
#
# It builds a fresh SQLite fixture with the PHP app (scripts/compat/fixture.sh, FIXTURE_NOW = the
# current hour, so the in-progress meetup is in progress), then serves a copy of it to each site:
# the PHP app at the pinned commit (`php artisan serve`, before) and the Rust app
# (scripts/dev/serve.sh, after). Each site gets its own copy, so a page whose `steps` submit a form
# (an RSVP, say) changes only that site's data, the same way on both. scripts/screenshots/capture.mjs then saves
# docs/screenshots/<slug>/{before,after}-{desktop,mobile}.png, full page, each under 500 KB.
#
# Pass slugs to capture only those pages, and `--shots after` to recapture only the Rust site.
# PHP_PORT (default 8101) and RUST_PORT (default 8102) pick the local ports.
set -euo pipefail

repo="$(cd "$(dirname "$0")/../.." && pwd)"
# shellcheck source=scripts/compat/common.sh
source "$repo/scripts/compat/common.sh"

php_port="${PHP_PORT:-8101}"
rust_port="${RUST_PORT:-8102}"
work="$repo/storage/screenshots"
mkdir -p "$work"

echo "==> Building the screenshot fixture"
COMPAT_OUT="$work" "$repo/scripts/compat/fixture.sh" sqlite > "$work/fixture.log" 2>&1 \
    || { cat "$work/fixture.log" >&2; exit 1; }
php_database="$work/php.sqlite"
rust_database="$work/rust.sqlite"
cp "$work/fixture.sqlite" "$php_database"
cp "$work/fixture.sqlite" "$rust_database"

# The email pages: each app renders its notification emails from its own copy of the fixture into
# public/previews, which its site then serves as static files (php scripts/screenshots/emails.php
# on the PHP side, tests/email_previews.rs on the Rust side). The links in them point at that site.
echo "==> Rendering the emails"
fixture_epoch="$(TZ=America/New_York date -d "$(python3 -c 'import json,sys; print(json.load(open(sys.argv[1]))["fixture_now"])' "$work/fixture.json")" +%s)"
fixture_now="$(python3 -c 'import json,sys; print(json.load(open(sys.argv[1]))["fixture_now"])' "$work/fixture.json")"
rm -rf "$php_dir/public/previews" "$repo/public/previews"
cp "$work/fixture.sqlite" "$work/php-emails.sqlite"
cp "$work/fixture.sqlite" "$work/rust-emails.sqlite"
php_env sqlite "$work/php-emails.sqlite" env APP_NAME="518 Codes" APP_URL="http://127.0.0.1:$php_port" \
    FIXTURE_NOW="$fixture_now" PHP_APP_DIR="$php_dir" php "$repo/scripts/screenshots/emails.php" "$php_dir/public/previews" > "$work/emails-php.log" 2>&1 \
    || { cat "$work/emails-php.log" >&2; exit 1; }
(cd "$repo" && APP_NAME="518 Codes" APP_URL="http://127.0.0.1:$rust_port" COMPAT_DATABASE_URL="sqlite://$work/rust-emails.sqlite" \
    COMPAT_EMAIL_DIR="$repo/public/previews" COMPAT_FIXTURE_EPOCH="$fixture_epoch" COMPAT_FIXTURE_NOW="$fixture_now" \
    cargo test --quiet --test email_previews > "$work/emails-rust.log" 2>&1) \
    || { cat "$work/emails-rust.log" >&2; exit 1; }

# The gallery pages show the sample photos in scripts/screenshots/gallery, which the Rust site serves
# from its public disk, each with the 640px thumbnail the admin's uploads get. The `post-photos` article
# in the manifest shows some of them from the folder of member 3's post images.
echo "==> Installing the gallery's sample photos"
mkdir -p "$repo/storage/app/public/gallery/thumbs" "$repo/storage/app/public/posts/3"
for photo in "$repo"/scripts/screenshots/gallery/*.jpg; do
    cp "$photo" "$repo/storage/app/public/gallery/"
    cp "$photo" "$repo/storage/app/public/posts/3/"
    convert "$photo" -resize 640x -quality 78 "$repo/storage/app/public/gallery/thumbs/$(basename "$photo")"
done

[ -f "$php_dir/public/build/manifest.json" ] || (cd "$php_dir" && npm ci --silent && npm run build --silent)

pids=()
cleanup() {
    for pid in "${pids[@]}"; do kill "$pid" 2>/dev/null || true; done
    wait 2>/dev/null || true
}
trap cleanup EXIT

wait_for() {
    local url="$1" log="$2"
    for _ in $(seq 1 240); do
        curl -s -o /dev/null "$url" && return 0
        sleep 0.5
    done
    echo "$url didn't start; see $log" >&2
    exit 1
}

echo "==> Starting the PHP site on :$php_port and the Rust site on :$rust_port"
php_env sqlite "$php_database" env APP_URL="http://127.0.0.1:$php_port" PHP_CLI_SERVER_WORKERS=4 \
    php artisan serve --host=127.0.0.1 --port="$php_port" > "$work/php.log" 2>&1 &
pids+=($!)
PORT="$rust_port" WEBSITE_DB="$rust_database" PUBLIC_URL="http://127.0.0.1:$rust_port" \
    "$repo/scripts/dev/serve.sh" > "$work/rust.log" 2>&1 &
pids+=($!)
wait_for "http://127.0.0.1:$php_port/up" "$work/php.log"
wait_for "http://127.0.0.1:$rust_port/up" "$work/rust.log"

node "$repo/scripts/screenshots/capture.mjs" --php "http://127.0.0.1:$php_port" --rust "http://127.0.0.1:$rust_port" \
    --php-db "$php_database" --rust-db "$rust_database" "$@"
