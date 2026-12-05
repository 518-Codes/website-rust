# 518.codes website (Laravel for Rust)

The Laravel for Rust rebuild of the PHP Laravel + Filament site at https://github.com/518-Codes/website,
pinned at commit `e11226c`. It must run against the PHP app's live production database (PostgreSQL 18
on Laravel Cloud, Neon), so it fits that schema rather than the other way around.

## Project Layout

- `src/app.rs` — Application configuration, migrations, auth, routing, and middleware.
- `src/routes/` — Route definitions (`web.rs`, `api.rs`, `channels.rs`).
- `src/http/handlers/` — Request handlers organized by resource; `admin/` for the admin panel.
- `src/http/middleware/` — `share_layout` (layout data for views), `require_admin`, `HandleInertiaRequests`.
- `src/listeners/`, `src/notifications.rs`, `src/mail.rs`, `src/services.rs` — The PHP observers and Discord alerts as model-event listeners, the queued mail notifications, their mailables (views in `resources/views/mail`, theme in `resources/views/vendor/laravel/mail`), and the Discord webhook. `src/console/` — `notifications:send-reminders` and `mail:preview`.
- `src/models/` — Models, enums, and factories, one file per domain. `local_time.rs` holds `LocalDateTime`.
- `src/config/` — `database.rs` (time precision, PostgreSQL time zone) and `drivers.rs` (the `rust_*` tables).
- `database/migrations/` — 21 migrations named exactly like the PHP ones, plus additive `rust_*` migrations.
- `resources/views/` — MiniJinja views for the public and member site (`layouts/app.html`, `partials/`, `errors/`).
- `resources/js/pages/admin/` — Inertia React pages for the admin panel.
- `tests/compat.rs` — Compatibility tests against a database the PHP app created. `tests/compat/php/CompatSeeder.php` seeds it.
- `tests/fixtures/production-schema.sql` — The live production schema (`php artisan schema:dump`, no data).
- `scripts/compat/` — Fixture, compatibility test, and schema diff scripts. `scripts/dev/` — local PostgreSQL and site.
- `scripts/screenshots/` and `docs/screenshots/manifest.json` — Capture before/after screenshots of every page (not committed).

## Commands

- Run tests: `cargo test` (needs PostgreSQL; in an orb run `amp orb services ensure` first, and set
  `DATABASE_URL=postgres://postgres@127.0.0.1:5432/laravel` the way CI does)
- Build the compatibility fixture: `scripts/compat/fixture.sh [sqlite|pgsql|all]`
  (`FIXTURE_NOW="2026-12-04 01:00:00"` reproduces one exactly)
- Run the compatibility tests: `scripts/compat/test.sh [sqlite|pgsql|all]`
- Diff two PostgreSQL schemas: `scripts/compat/schema-diff.sh tests/fixtures/production-schema.sql website_fixture`
- Run the site locally: `amp orb services ensure` (the `web` portal), or `scripts/dev/serve.sh`
- Run app commands: `cargo run -- <command>` (e.g. `cargo run -- route:list`)
- Lint Rust: `cargo clippy --all-targets -- -D warnings`; format: `cargo fmt`
- Typecheck, lint, and build the frontend: `npm run types:check`, `npm run check`, `npm run build`

Fixture logins: `admin@518.codes` / `admin-password` (admin, `ada`), `grace@518.codes` / `member-password`
(member), `unverified@518.codes` / `member-password` (unverified). API tokens are in `storage/compat/fixture.json`.

## Schema compatibility rules

These rules keep the Rust app safe to point at the production database. Breaking one can break the live PHP site.

- Never edit, rename, or remove a PHP-named migration (`0001_01_01_*`, `2026_05_*` through `2026_11_17_*`).
  The migrator skips a migration whose name is in the `migrations` table, so on production they never run.
  They exist so a fresh database gets the same schema. They mirror the PHP migrations exactly.
- New migrations are additive only: new tables or nullable or defaulted columns. Never drop, rename, or
  retype a column or table, or rewrite data, that the PHP app uses. Prefix tables only the Rust app uses
  with `rust_`. Record every additive migration in `ADDITIVE_MIGRATIONS` in `tests/compat.rs`.
- Keep the PHP shapes: `timestamp(0) without time zone`, `users.notification_preferences` as `json`
  (not `jsonb`), `meetups.latitude`/`longitude` as `numeric(10,7)` (use `Decimal`, not `f64`), and
  `meetups.status` as a `varchar` holding `draft`, `published`, or `cancelled` (`MeetupStatus`).
- Use `LocalDateTime` for every date or time column of a PHP table. The PHP app writes New York wall-clock
  time without an offset. A `Timestamp` field would read it as UTC. The connections keep whole seconds
  (`DB_TIME_PRECISION=0`). PostgreSQL connections run `SET TIME ZONE 'America/New_York'`, so the
  `created_at`/`updated_at` values Laravel stamps land as New York time too. Don't remove it.
- Keep `DATABASE_URL` on Laravel Cloud's direct Postgres endpoint, never the `<endpoint>-pooler` host:
  the per-connection `SET TIME ZONE` doesn't survive PgBouncer's transaction pooling.
  The same goes for `DB_HOST` when `DATABASE_URL` is unset: `src/config/database.rs` builds the URL from the
  `DB_*` variables the PHP app's Cloud environment injects. `docs/deploy.md` has every variable and the cutover runbook.
- The session, cache, and queue drivers use the `rust_*` tables (`src/config/drivers.rs`). Never point them
  at PHP's `sessions`, `cache`, `cache_locks`, `jobs`, `failed_jobs`, or `job_batches`, whose columns differ.
- Passwords stay bcrypt `$2y$` at cost 12 (`BCRYPT_ROUNDS=12`), so the PHP app and the Rust app verify each
  other's hashes.
- When you add a model or column, extend `tests/compat.rs` so it reads (and, if the app writes it, writes)
  the PHP fixture's rows, and run `scripts/compat/test.sh all` before you push. On PostgreSQL that script
  also fails if the fixture drifts from `tests/fixtures/production-schema.sql`.
- Never connect to the production database. Test only against databases that `scripts/compat/fixture.sh`
  builds with the PHP app's own migrations.

## Rendering

- Public and member pages are server-rendered MiniJinja views that mirror the PHP app's Blade markup and CSS
  class for class (`resources/views/layouts/app.html` holds the ported layout CSS). Port a Blade view by
  copying its structure, not by redesigning it. Pages use `{% extends "layouts.app" %}` and set `title` and
  `description` for the head meta. Livewire interactions become plain forms, `fetch` calls, or small
  inline scripts.
- The admin panel (`/admin`, everything Filament did) is Inertia + React + TypeScript + Tailwind under
  `resources/js/pages/admin/`. It runs behind `Authenticate`, `require_admin` (403 unless `users.is_admin`),
  and the Inertia middleware. Only the admin group uses Inertia, so public errors stay HTML views.
- Every admin page you add goes in `ADMIN_PAGES` in `tests/compat.rs`. The test proves that an admin from
  the PHP database can open it, a member gets 403, and a guest is sent to `/login`.

## Screenshot workflow

Every page is reviewed as before (PHP site) and after (Rust site) screenshots against the same fixture, at
desktop (1440×900) and mobile (390×844), full page.

- `docs/screenshots/manifest.json` lists every page: `slug`, `title`, `area`, `php_path`, `rust_path`
  (null until the page is built), and `login` (`guest`, `member`, or `admin`). `setup` and `teardown` are SQL
  statements run on each site's SQLite database around the page's shots, for a state the fixture lacks.
  A `setup` may instead name a list under the manifest's `fixtures`, such as `posts`, the forum's seed.
- When you build a page, set its `rust_path`, then run `scripts/screenshots/capture.sh --shots after <slug> ...`.
  The script builds a fresh SQLite fixture with the PHP app, serves it with both sites, and saves
  `docs/screenshots/<slug>/{before,after}-{desktop,mobile}.png` (each under 500 KB).
  `scripts/screenshots/capture.sh` with no arguments recaptures everything.
- Inspect your after shots next to the before shots before calling a page done. Don't commit them: `.gitignore`
  keeps the PNGs out of the repository.

## Conventions

- Check the installed framework docs first. Never guess Laravel for Rust APIs from Laravel PHP or other Rust frameworks—use the `writing-laravel-rust-apps` skill to locate and read the exact Markdown docs for the installed `laravel-rust` version.
- Check sibling files before adding new code and match the application's existing patterns. Be disciplined about creating new folders—organize cleanly by domain, keep a model's factory and policy in the same file as the model, and group small sets of events or listeners together rather than splitting every type into its own file.
- Keep handlers lean and resource-oriented, using standard CRUD actions (`index`, `show`, `create`, `store`, `edit`, `update`, `destroy`). When an operation doesn't fit those verbs, create a focused sub-resource handler module rather than adding custom verb functions to an existing resource.
- Write expressive, direct, idiomatic Rust. Favor clear domain names, short cohesive functions, and shallow structure over layers of indirection (no speculative repositories or abstract wrappers). Use comments sparingly—only for a non-obvious *why*, never to narrate what the code does.
- Keep tests straightforward and focused on app behavior. Write HTTP feature tests (`app.get`, `app.post`, etc.) with subsystem fakes (`queue::fake`, `mail::fake`, etc.), and test jobs, listeners, and scheduled logic directly in their own test files. Verify changes with real tests rather than throwaway scripts, and do not test framework behavior itself.

## Skills

Load the relevant skill under `.agents/skills/` when working on these areas:

- `writing-laravel-rust-apps` — Locating version-matched framework docs, application structure, resource handlers, action functions, and Rust style.
- `database-and-models` — Models, typed queries, relationships, forward-only migrations, schema builder, and factories.
- `validation-and-input` — Typed request bodies (`Valid<T>`), query structs (`Query<T>`), authorization hooks, and custom rules.
- `auth-and-authorization` — Session/request authentication, auth pages, `#[policy]` structs, and permission checks.
- `queues-and-workflows` — Queued jobs, durable workflows, events, listeners, and scheduled tasks.
- `testing-laravel-rust-apps` — Writing feature tests, database/factory/seeder setup, faking subsystems, and testing jobs and scheduled code directly.
- `inertia-frontend` — Building Inertia v3 + React + TypeScript pages, forms, shared props, and Vite Plus assets.
- `upgrading-laravel-rust` — Upgrading `laravel-rust` to the latest release and applying applicable changes from the bundled `docs/upgrade.md`.
