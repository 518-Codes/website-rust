#!/usr/bin/env bash
# Build the compatibility fixture: databases created and seeded by the PHP app itself.
#
#   scripts/compat/fixture.sh [sqlite|pgsql|all]   (default: all)
#
# It checks out 518-Codes/website at the pinned commit into storage/compat/php, installs its
# Composer dependencies, copies tests/compat/php/CompatSeeder.php into it, and runs the PHP app's
# own migrations and the seeder against a local database for each engine. The migrations run in
# the same batches and order as production's `migrations` table, read from
# tests/fixtures/production-schema.sql, so ids and batches match the live database. Outputs, all
# gitignored:
#
#   storage/compat/fixture.sqlite         the SQLite database
#   database `website_fixture`            on the local PostgreSQL server
#   storage/compat/fixture-pgsql.sql      a dump of that database
#   storage/compat/fixture.json           FIXTURE_NOW, the logins, and the API tokens
#   storage/app/public/meetups/*.jpg      the seeded meetup photos, in each app's public disk
#
# Set FIXTURE_NOW (e.g. "2026-12-04 15:00:00", America/New_York) to reproduce a fixture exactly;
# by default it is the start of the current hour, so upcoming, past, and in-progress meetups are
# relative to when you build it. It only ever connects to 127.0.0.1.
set -euo pipefail

repo="$(cd "$(dirname "$0")/../.." && pwd)"
# shellcheck source=scripts/compat/common.sh
source "$repo/scripts/compat/common.sh"

engines="${1:-all}"
[ "$engines" = all ] && engines="sqlite pgsql"

ensure_php_checkout
cp "$repo/tests/compat/php/CompatSeeder.php" "$php_dir/database/seeders/CompatSeeder.php"

# The seeder's `images.path` values (meetups/<slug>-<order>.jpg) are on the public disk of both
# apps, which each serves at /storage: the PHP app through `storage:link`, the Rust app itself.
for app_storage in "$php_dir/storage/app/public" "$repo/storage/app/public"; do
    mkdir -p "$app_storage/meetups"
    cp "$repo"/tests/fixtures/images/meetups/*.jpg "$app_storage/meetups/"
done
[ -e "$php_dir/public/storage" ] || php_env sqlite /dev/null php artisan storage:link --no-interaction > /dev/null

export FIXTURE_NOW="${FIXTURE_NOW:-$(TZ=America/New_York date '+%Y-%m-%d %H:00:00')}"
mkdir -p "$out"

production_schema="$repo/tests/fixtures/production-schema.sql"

# The `migrations` rows from the production dump, as "<batch> <migration>" lines in id order.
production_migrations() {
    awk '/^COPY public.migrations /{rows=1; next} /^\\\.$/{rows=0} rows {print $3, $2}' "$production_schema" | sort -s -n -k1,1
}

# migrate_and_seed <engine> <database>: replay production's migration batches, then seed.
migrate_and_seed() {
    local engine="$1" database="$2" batch name
    local -a paths
    for batch in $(production_migrations | cut -d' ' -f1 | uniq); do
        paths=()
        while read -r name; do
            paths+=("--path=database/migrations/$name.php")
        done < <(production_migrations | awk -v batch="$batch" '$1 == batch {print $2}')
        php_env "$engine" "$database" php artisan migrate --force --no-interaction "${paths[@]}"
    done
    # Any migration production hasn't run would land here; at the pinned commit there are none.
    php_env "$engine" "$database" php artisan migrate --force --no-interaction
    php_env "$engine" "$database" php artisan db:seed --force --class=CompatSeeder --no-interaction
}

for engine in $engines; do
    echo "==> Building the $engine fixture (FIXTURE_NOW=$FIXTURE_NOW)"
    case "$engine" in
        sqlite)
            rm -f "$out/fixture.sqlite"
            touch "$out/fixture.sqlite"
            migrate_and_seed sqlite "$out/fixture.sqlite"
            ;;
        pgsql)
            require_local_servers
            psql -h 127.0.0.1 -U postgres -qtA -c "DROP DATABASE IF EXISTS website_fixture WITH (FORCE)" -c "CREATE DATABASE website_fixture"
            migrate_and_seed pgsql website_fixture
            pg_dump -h 127.0.0.1 -U postgres --no-owner --no-privileges website_fixture > "$out/fixture-pgsql.sql"
            ;;
        *)
            echo "unknown engine: $engine (expected sqlite or pgsql)" >&2
            exit 2
            ;;
    esac
done

cat > "$out/fixture.json" <<EOF
{
    "php_commit": "$php_commit",
    "fixture_now": "$FIXTURE_NOW",
    "timezone": "America/New_York",
    "logins": {
        "admin": { "email": "admin@518.codes", "password": "admin-password", "username": "ada" },
        "member": { "email": "grace@518.codes", "password": "member-password", "username": "grace" },
        "unverified": { "email": "unverified@518.codes", "password": "member-password", "username": "una" }
    },
    "admin_remember_token": "compat-admin-remember-token-0123456789abcdefghijklmnopqrstuv",
    "api_tokens": {
        "admin": "1|compat-admin-token-0000000000000000000000000",
        "member": "2|compat-grace-token-0000000000000000000000000",
        "expired": "3|compat-linus-token-0000000000000000000000000"
    }
}
EOF
echo "==> Fixture ready in $out"
