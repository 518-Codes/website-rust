# Shared by the compatibility and screenshot scripts. Source it after setting `repo`.

php_repo="https://github.com/518-Codes/website"
php_commit="e11226c"
php_dir="${COMPAT_PHP_DIR:-$repo/storage/compat/php}"
# COMPAT_OUT moves the fixture databases, such as the screenshot scripts' fresh copy.
out="${COMPAT_OUT:-$repo/storage/compat}"
# A fixed key so encrypted values and the PHP site behave the same on every fixture build.
php_app_key="base64:NTE4LWNvZGVzLWNvbXBhdC1maXh0dXJlLWtleS0wMDA="

# PostgreSQL 18 clients, as production runs PostgreSQL 18.
export PATH="/usr/lib/postgresql/18/bin:$HOME/.local/bin:$PATH"

ensure_php_checkout() {
    if [ ! -d "$php_dir/.git" ]; then
        echo "==> Cloning $php_repo at $php_commit into $php_dir"
        git clone --quiet "$php_repo" "$php_dir"
    fi
    if [ "$(git -C "$php_dir" rev-parse --short=7 HEAD)" != "$php_commit" ]; then
        git -C "$php_dir" fetch --quiet origin
        git -C "$php_dir" checkout --quiet --force "$php_commit"
    fi
    if [ ! -f "$php_dir/.env" ]; then
        cp "$php_dir/.env.example" "$php_dir/.env"
        sed -i "s#^APP_KEY=.*#APP_KEY=$php_app_key#" "$php_dir/.env"
    fi
    if [ ! -f "$php_dir/vendor/autoload.php" ] || [ "$php_dir/composer.lock" -nt "$php_dir/vendor/autoload.php" ]; then
        echo "==> composer install (PHP app)"
        (cd "$php_dir" && composer install --no-interaction --no-progress --prefer-dist --quiet)
    fi
}

# php_env <engine> <database> <command...>: run a command in the PHP checkout against a local database.
php_env() {
    local engine="$1" database="$2"
    shift 2
    local -a env=(
        APP_ENV=local APP_DEBUG=true APP_KEY="$php_app_key" APP_TIMEZONE=America/New_York
        MAIL_MAILER=array QUEUE_CONNECTION=sync CACHE_STORE=array SESSION_DRIVER=database
        DISCORD_WEBHOOK_URL= BCRYPT_ROUNDS=12
        DB_CONNECTION="$engine" DB_DATABASE="$database" DB_HOST=127.0.0.1 DB_PASSWORD=
    )
    case "$engine" in
        pgsql) env+=(DB_PORT=5432 DB_USERNAME=postgres) ;;
    esac
    (cd "$php_dir" && env "${env[@]}" "$@")
}

require_local_servers() {
    "$repo/scripts/dev/db.sh" wait
}

# database_url <engine> <database>: the Rust app's DATABASE_URL for a local database.
database_url() {
    case "$1" in
        sqlite) echo "sqlite://$2" ;;
        pgsql) echo "postgres://postgres@127.0.0.1:5432/$2" ;;
    esac
}

# restore <engine> <name>: a fresh, writable copy of the fixture; prints its DATABASE_URL.
restore() {
    local engine="$1" name="$2"
    case "$engine" in
        sqlite)
            cp "$out/fixture.sqlite" "$out/$name.sqlite"
            database_url sqlite "$out/$name.sqlite"
            ;;
        pgsql)
            psql -h 127.0.0.1 -U postgres -qtA -c "DROP DATABASE IF EXISTS $name WITH (FORCE)" -c "CREATE DATABASE $name TEMPLATE website_fixture" >/dev/null
            database_url pgsql "$name"
            ;;
    esac
}
