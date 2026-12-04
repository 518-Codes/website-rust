# 518 Codes website (Laravel Rust)

The Laravel Rust rebuild of [518-Codes/website](https://github.com/518-Codes/website), the PHP Laravel + Filament site behind 518.codes.

The migration is in progress. Requirements:

- Full parity with the PHP site: public pages, member profiles, JSON API, notifications and scheduled reminders, and every Filament admin screen rebuilt by hand.
- Runs against the existing production database with no destructive changes. It uses the same tables, columns, types, and enum values, and its migrations are a no-op on a database the PHP app created. Existing users log in with their current bcrypt passwords.
- Deploys to Laravel Cloud by following the [Laravel Rust deploy guide](https://cloud.laravel.com/docs/deploy-guides/laravel-rust). [docs/deploy.md](docs/deploy.md) lists every environment variable and Cloud resource, and has the runbook for attaching the existing production database.
- `scripts/screenshots/capture.sh` captures before and after screenshots of every page listed in `docs/screenshots/manifest.json`. They aren't committed.
