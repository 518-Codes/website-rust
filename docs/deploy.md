# Deploying to Laravel Cloud

This site runs on [Laravel Cloud](https://cloud.laravel.com) and follows its
[Laravel Rust deploy guide](https://cloud.laravel.com/docs/deploy-guides/laravel-rust). It attaches to the
PHP site's existing production database and object storage bucket, so moving from the PHP app is a
configuration change, not a data migration. This page covers how Cloud builds and runs the app, every
environment variable it reads, every Cloud resource it needs, and a step-by-step cutover.

- [How Cloud builds and runs the app](#how-cloud-builds-and-runs-the-app)
- [Cloud resources](#cloud-resources)
- [Object storage](#object-storage)
- [Environment variables](#environment-variables)
- [Queues](#queues)
- [Scheduler](#scheduler)
- [What the Cloudflare keys are for](#what-the-cloudflare-keys-are-for)
- [Cutover runbook](#cutover-runbook)
- [Rolling back](#rolling-back)
- [Differences users and organizers will notice](#differences-users-and-organizers-will-notice)

## How Cloud builds and runs the app

Cloud detects the app from `laravel-rust` in the root `Cargo.toml`, and takes the toolchain from
`rust-toolchain.toml` (Rust 1.100.1). It pre-fills these build commands, which must finish within 15 minutes:

```shell
npm ci --audit false
npm run build
cargo build --release
```

It copies the release binary into `/var/www/bin/website` and starts it with no arguments. The binary has the
migrations compiled in, but it reads `public/` (the Vite build), `resources/views/`, and `storage/` from the
directory it starts in, so the checkout must stay next to it. If Cloud ever starts it from another directory,
set `APP_BASE_PATH=/var/www`.

| Setting | Value |
| --- | --- |
| Start command | `/var/www/bin/website` (Cloud's default) |
| Deploy command | `/var/www/bin/website migrate --force` (Cloud uncomments it when a database is attached) |
| Startup and readiness health checks | Custom endpoint `/up` (the app registers it with `.health("/up")`); liveness stays on Cloud's default |
| Queue worker | A managed queue, or `website queue:work`; see [Queues](#queues) |
| Scheduler | The App cluster's **Scheduler** toggle, which runs `website schedule:work` |

`migrate --force` is safe to run on every deploy. Against a database the PHP app created, it adds only the
`rust_*` tables the first time (sessions, cache, and queue storage) and does nothing afterwards.

### Cargo features

Cloud refuses to deploy when `laravel-rust` lacks a feature for an attached resource.
[`Cargo.toml`](../Cargo.toml) enables:

| Feature | Why |
| --- | --- |
| `database-postgres` | The production database is Serverless Postgres 18 |
| `sqs` | Cloud's managed queues are SQS queues; without it, attaching one fails the deploy |
| `database-sqlite` | Local development and the screenshot scripts use SQLite, as the PHP app's local setup did |

The `redis` feature is **not** enabled, because production has no cache resource: sessions, rate limits, and
scheduler locks use the database. Attaching Laravel Valkey later means adding `redis` to the feature list.

## Cloud resources

The PHP site runs as application "518 Codes", environment `main`, in `us-east-2`, with hibernation on. Cloud
applications connect to exactly one Git repository, so the Rust site is a **new application** in the same
organization and region (`us-east-2`) connected to `518-codes/website-rust`. Databases and buckets belong to the
organization, not the application, so the new application attaches the same ones.

| Resource | Production setting | How to attach it to the Rust application |
| --- | --- | --- |
| Database | Laravel Serverless Postgres 18 cluster `518codes`, database `main`, the **direct** endpoint | **Add database**, choose the existing cluster and the `main` database. Cloud injects `DATABASE_URL`. Never switch to the `-pooler` host (below). |
| Object storage | Bucket `518_codes`, public, disk name `public`, the default disk | **Add bucket**, choose the existing bucket, name the disk `public`, and mark it the default disk. Cloud sets `LARAVEL_CLOUD_DISK_CONFIG` and `FILESYSTEM_DISK`. No Cargo feature is needed. See [Object storage](#object-storage). |
| Queue | One managed queue named `default`, marked as the default | **Add compute → Managed queue**, new and empty. Cloud sets `QUEUE_CONNECTION=cloud`. Never reuse the PHP application's queue; see [Queues](#queues). |
| Cache | None | Don't attach one. The cache is the `rust_cache` table. |
| Email | Cloud's Resend integration, sending as `hello@updates.518.codes`, "518 Codes" | **Add email** at cutover. Cloud sets `MAIL_MAILER=resend`, `RESEND_API_KEY`, and the sender. |
| Scheduler | On, on the App cluster | Turn the **Scheduler** toggle on at cutover, not before. |
| Health checks | `/up` | Startup and readiness: custom endpoint `/up`. |
| App cluster | flex-512mb, 1 replica, hibernation on | Start with the same. The Rust binary needs far less memory than PHP, so measure on the Cloud **Metrics** tab before sizing down. |
| Custom variables | `DISCORD_WEBHOOK_URL` (and see [environment variables](#environment-variables)) | Add under **General settings**. |

### Why the direct database endpoint

Every PostgreSQL connection runs `SET TIME ZONE 'America/New_York'` when it opens ([`src/config/database.rs`](../src/config/database.rs)).
The PHP app writes New York wall-clock time into `timestamp(0) without time zone` columns, and the Rust app
binds and stamps times the same way. Laravel Cloud's `-pooler` endpoint is PgBouncer in transaction pooling mode,
where a per-connection `SET` doesn't survive, so times would be written in UTC. Keep `DATABASE_URL` (or `DB_HOST`)
on the direct endpoint, such as `ep-example.us-east-2.pg.laravel.cloud`, and never on
`ep-example-pooler.us-east-2.pg.laravel.cloud`.

### How the app finds the database

Laravel Rust 0.2 reads only `DATABASE_URL`. Cloud sets it on a Laravel Rust application, but the PHP application's
environment gets `DB_HOST`, `DB_USERNAME`, `DB_PASSWORD`, and `DB_DATABASE` instead (and `DB_CONNECTION=pgsql`).
With no `DATABASE_URL`, the app builds `postgres://user:password@host:port/database` from `DB_HOST`, `DB_PORT`
(5432), `DB_DATABASE`, `DB_USERNAME`, and `DB_PASSWORD`, percent-encoding the credentials. `DB_URL` is also
accepted as a complete URL. A set `DATABASE_URL` always wins. So whichever set of variables Cloud injects, attaching
the existing database works without code or variable changes. Connections negotiate TLS (`sslmode=prefer`), as the
PHP app's did.

## Object storage

Cloud describes each attached bucket in `LARAVEL_CLOUD_DISK_CONFIG`, a JSON array with one entry per bucket (`disk`,
`is_default`, `bucket`, `access_key_id`, `access_key_secret`, `endpoint`, `url`, and so on). Laravel Rust reads it on
startup and adds a disk for each entry under the entry's `disk` name, **replacing any built-in disk with that name**.
The bucket marked `is_default` becomes the default disk, as `FILESYSTEM_DISK` says too. No credentials or endpoints
are in the code or its configuration.

The production bucket is attached with the disk name `public`, so on Cloud the framework's local `public` disk
(`storage/app/public`) is gone and `public` **is the bucket**:

- **Avatar uploads** go to `store("avatars").disk("public")`, so they land in the bucket under `avatars/`, as the PHP
  app's `store('avatars', 'public')` puts them there. Nothing is written to the instance's own disk.
- **URLs** for avatars and meetup photos come from the disk's `url` (`https://fls-….laravel.cloud/avatars/…`), in the
  pages and in the API's `avatar_url`, the same URL PHP's `Storage::url` gives.
- **`/storage/{path}`** is a route that serves the `public` disk. On Cloud it streams the file from the bucket
  through the app (and answers a missing one with the site's 404 page). The app never links to it on Cloud; it only
  keeps old `/storage/...` URLs working. Use the bucket's URL for anything new.
- Without `LARAVEL_CLOUD_DISK_CONFIG`, as in development and CI, `public` is the local directory `storage/app/public`
  served from `/storage`, and `FILESYSTEM_DISK` defaults to `local`.

- **Gallery photos and post images** go from the browser straight to the bucket with signed `PUT` URLs, under
  `gallery/` and `posts/{user_id}/`; the image bytes never pass through the app. The browser shrinks each image and
  drops its metadata first. This needs the bucket's CORS to allow `PUT` from the site's domains, which Laravel Cloud's
  default does for every domain of the attached environments. The app issues each key, then checks the object's
  size and content type (a `HEAD`, no download) when the photo or post is saved. Signed URLs last 10 minutes.
  `website uploads:prune` deletes issued uploads nothing used after 24 hours, only under those two folders.

**The disk must be named `public`.** If the bucket were attached under another name, avatar uploads would go to the
local `public` disk on the instance and disappear on the next deploy.

### Missing files

The database never checks that a file exists. When an avatar's file is missing from the bucket, the page shows the
member's initials, as it does for a member with no avatar: the `<img>` has an `onerror` handler that replaces it
with the initials (`data-initials`) in the browser. That costs nothing on the server, where checking every
avatar on every page view would mean one bucket request per avatar per view. The API's `avatar_url` is the stored
file's URL, as PHP's is. `users.avatar_path` is never changed.

### Checking the bucket on Cloud

`website storage:probe` stores a 1×1 PNG at `avatars/probe-<random>.png` on the `public` disk and prints which kind
of disk it is, the path, and the public URL. `Disk: public (Laravel Cloud bucket)` means Cloud's configuration was
read; `local directory` means it wasn't. Fetch the URL, then clean up with `website storage:probe --delete <path>`,
which only deletes probe files.

## Environment variables

"Cloud" means Cloud sets it when the matching resource is attached or on every deployment; don't set it by hand.
The defaults are the app's, which are the PHP app's where the PHP app had one.

### Application

| Variable | Purpose | Default | Production |
| --- | --- | --- | --- |
| `APP_NAME` | Site name: the layout, emails, the admin panel, and the default session cookie name and cache prefix | `Laravel` | `518 Codes` (set it; Cloud doesn't) |
| `APP_ENV` | Environment name | `production` | Cloud: `production` |
| `APP_DEBUG` | Detailed error pages. Never `true` in production | `false` | Cloud: `false` |
| `APP_URL` | Base URL for emails, Discord links, and URLs built outside a request | `http://localhost` | Cloud, from the primary domain on every deployment. Check it after the domain switch. |
| `APP_KEY` | Encryption key for cookies and signed URLs. The app stores nothing encrypted in the database, so the PHP key is not needed | none | Cloud generates one. Don't copy the PHP app's. |
| `APP_PREVIOUS_KEYS`, `APP_CIPHER`, `APP_SIGNED_URL_IGNORE` | Key rotation, cipher, signed-URL query parameters | none, `aes-256-cbc`, none | unset |
| `APP_BASE_PATH` | Directory holding `public/`, `resources/`, `storage/` | `.` | unset; set to `/var/www` only if Cloud starts the binary elsewhere |
| `LARAVEL_CLOUD` | Makes the app listen on `::` and the `PORT` Cloud gives it, and trust Cloud's load balancers as proxies | `false` | Cloud: `1` |

### Server

| Variable | Purpose | Default | Production |
| --- | --- | --- | --- |
| `SERVER_HOST`, `SERVER_PORT` | Address to listen on | `127.0.0.1`, `8000` | unset; on Cloud the app uses `::` and `PORT` |
| `PORT` | The port Cloud assigns | none | Cloud |
| `SERVER_SHUTDOWN_TIMEOUT` | Seconds to finish requests when stopping | `20` | unset |
| `SERVER_MAX_CONNECTIONS` | Concurrent TCP connections | `8192` | unset |
| `SERVER_MAX_FILE_UPLOADS`, `SERVER_MAX_INPUT_VARS` | Upload and form-field limits | `20`, `1000` | unset |

### Database

| Variable | Purpose | Default | Production |
| --- | --- | --- | --- |
| `DATABASE_URL` | Connection URL; the driver comes from its scheme | none | Cloud, on attaching the database. Direct endpoint only. |
| `DB_CONNECTION` | Name of the default connection. The driver is chosen by the URL, so `pgsql` (the PHP app's value) works | `postgres` | Cloud may set `pgsql`; leave it |
| `DB_HOST`, `DB_PORT`, `DB_DATABASE`, `DB_USERNAME`, `DB_PASSWORD` | Used only when `DATABASE_URL` is unset | none, `5432`, `laravel`, `postgres`, none | Cloud, if it injects these instead of `DATABASE_URL` |
| `DB_URL` | A complete URL, used when `DATABASE_URL` is unset | none | unset |
| `DB_TIME_PRECISION` | Digits of fractional seconds. Must stay `0` to match the PHP schema's `timestamp(0)` columns | `0` | unset (don't change) |
| `DB_MAX_CONNECTIONS` | Pool size per process | `10` | unset. The web server, queue worker, and scheduler each hold their own pool; lower it if the Neon compute's connection limit gets close |
| `DB_READ_HOSTS`, `DB_WRITE_URL`, `DB_STICKY` | Read replicas | none | unset |

### Sessions, cache, queue

Sessions, the cache, and the queue use `rust_*` tables, never the PHP app's `sessions`, `cache`, `cache_locks`,
`jobs`, `failed_jobs`, or `job_batches`, whose columns and payloads differ.

| Variable | Purpose | Default | Production |
| --- | --- | --- | --- |
| `SESSION_DRIVER` | Session storage | `database` (the framework's own default is a cookie) | unset |
| `SESSION_TABLE` | Session table | `rust_sessions` | unset |
| `SESSION_LIFETIME` | Minutes | `120` | unset |
| `SESSION_COOKIE` | Cookie name | slug of `APP_NAME` + `_session`, so `518_codes_session` | unset |
| `SESSION_SECURE_COOKIE`, `SESSION_DOMAIN`, `SESSION_PATH`, `SESSION_HTTP_ONLY`, `SESSION_SAME_SITE`, `SESSION_ENCRYPT`, `SESSION_EXPIRE_ON_CLOSE` | Cookie attributes | secure when `APP_URL` is `https`, none, `/`, `true`, `lax`, `false`, `false` | unset |
| `CACHE_STORE` | Cache store. Rate-limit counters and the scheduler's locks live here, so it must be shared by every instance and process | `database` (the framework's own default is per-process memory) | unset |
| `DB_CACHE_TABLE`, `DB_CACHE_LOCK_TABLE`, `CACHE_PREFIX` | Cache tables and key prefix | `rust_cache`, `rust_cache_locks`, slug of `APP_NAME` | unset |
| `REDIS_URL` | Valkey connection, only with `CACHE_STORE=redis` and the `redis` feature | none | unset (no cache attached) |
| `QUEUE_CONNECTION` | Queue driver | `database` | Cloud: `cloud`, once a managed queue exists |
| `DB_QUEUE_TABLE`, `DB_QUEUE`, `DB_QUEUE_FAILED_TABLE` | Database queue tables and queue name | `rust_jobs`, `default`, `rust_failed_jobs` | unset |
| `LARAVEL_CLOUD_MANAGED_QUEUES_CONFIG`, `CLOUD_QUEUE_OVERFLOW_*` | Describes the managed queue | none | Cloud |

### Mail, notifications, files, logging

| Variable | Purpose | Default | Production |
| --- | --- | --- | --- |
| `MAIL_MAILER` | `log` writes emails to the log, `resend` sends them | `log` | Cloud's email integration: `resend` |
| `MAIL_FROM_ADDRESS`, `MAIL_FROM_NAME` | Sender | `hello@example.com`, `APP_NAME` | Cloud's email integration: `hello@updates.518.codes`, `518 Codes`. Check both arrived; set them by hand if not. |
| `RESEND_API_KEY` | Resend credentials | none | Cloud's email integration |
| `MAIL_QUEUE_CONNECTION`, `MAIL_QUEUE`, `MAIL_LOGO_URL` | Queue for queued mail, logo in the mail theme | default connection, none, none | unset |
| `DISCORD_WEBHOOK_URL` | Organizers' Discord channel. New RSVPs, members, event proposals, and published meetups post here; blank posts nothing | none | The same secret the PHP app has |
| `FILESYSTEM_DISK` | Default disk | `local` | Cloud: `public`, the bucket |
| `LARAVEL_CLOUD_DISK_CONFIG` | Describes the attached buckets; each becomes a disk under its `disk` name, replacing a built-in disk with that name. See [Object storage](#object-storage) | none | Cloud |
| `LOG_CHANNEL`, `LARAVEL_CLOUD_LOG_SOCKET` | Where logs go | `stderr`, `unix:///tmp/cloud-init.sock` | Cloud: `laravel-cloud-socket` |
| `LOG_LEVEL` (or `RUST_LOG`), `LOG_FORMAT`, `LOG_DAILY_DAYS` | What is logged and how | `info`, text, `14` | unset |

### Security and framework settings

| Variable | Purpose | Default | Production |
| --- | --- | --- | --- |
| `BCRYPT_ROUNDS` | Password hash cost. Keep `12`, so the PHP and Rust apps verify each other's `$2y$` hashes and don't rehash on login | `12` | unset (don't change) |
| `SANCTUM_TOKEN_PREFIX` | Prefix for new API tokens, as the PHP app's `config/sanctum.php`. Keep both apps on one value | empty | match the PHP application (it sets none) |
| `INERTIA_SSR` | Server-side rendering of the admin panel | `false` | unset |
| `SENTRY_DSN` | Declared in `src/config/services.rs`, but nothing reads it | none | unset |

The framework reads other variables the site doesn't use (`REDIS_*`, `AWS_*`, `SES_*`, `OTEL_*`, `WORKFLOW_STORE`,
`BROADCAST_CONNECTION`, and so on); leave them unset. `CLOUDFLARE_ACCOUNT_ID` and `CLOUDFLARE_KEY` are not read; see
[below](#what-the-cloudflare-keys-are-for).

## Queues

**Give the Rust application its own managed queue.** Don't point it at the PHP application's `default` queue.
Both apps would pull the other's jobs from one SQS queue, and neither can run the other's payload: a PHP job is a
serialized PHP object, a Rust job is a serialized Rust type. A PHP worker would fail and retry the Rust jobs, and
the Rust worker would do the same to PHP's, until they land in failed jobs and the emails are never sent. A
managed queue belongs to one environment, so adding **Managed queue** to the new application creates a separate,
empty queue.

- Name it `default` and mark it as the environment's default. The app dispatches without a queue name, so no
  `onQueue` setting is involved.
- It needs the `sqs` Cargo feature, which `Cargo.toml` enables. Cloud sets `QUEUE_CONNECTION=cloud`, runs the
  workers itself, and lists permanently failed jobs in the dashboard, where they can be retried.
- Production hibernates. Cloud recommends managed queues over an App cluster worker for environments that scale to
  zero, because a background process on the App cluster stops when the sleep timeout passes, even mid-job.
- The jobs are tiny (a confirmation, reminder, or announcement email each), so the minimum worker settings are
  plenty.

The alternative is the database queue: leave `QUEUE_CONNECTION` unset (it defaults to `database`, the
`rust_jobs` table) and add a **queue worker** background process on the App cluster, which runs `website queue:work`.
That avoids the SQS dependency, but the worker shares compute with web traffic and is interrupted when the
environment hibernates, so use it only if hibernation is turned off.

While the Rust site is being verified, nothing should enqueue jobs. See the runbook.

## Scheduler

`website schedule:work` runs the two reminder commands, `notifications:send-reminders --timing=24h` and
`--timing=1h`, every 15 minutes, as the PHP app's `routes/console.php` does, and `uploads:prune` once a day, which
deletes photo and post-image uploads that were never attached to anything (nothing else is scheduled, so the
scheduler wakes a hibernating environment only for these). Their overlap and one-runner locks live in the
`rust_cache` table, so they hold across replicas and deploys.

**Run the scheduler in exactly one application.** Both apps select RSVPs whose `reminder_*_sent_at` column is empty
and mark them only after queueing the email, so two schedulers firing on the same quarter hour each send the
reminder. The two apps use separate queues, so nothing de-duplicates them afterwards.

## What the Cloudflare keys are for

Nothing at run time. The PHP app has `CLOUDFLARE_ACCOUNT_ID` and `CLOUDFLARE_KEY` in `config/services.php` and a
`cloudflare` mailer in `config/mail.php`, added in commit `4a9ac72` ("add Cloudflare Email Workers mailer
configuration"), and they are the only places the names appear: no code in `app/`, `routes/`, or `resources/`
reads them. They only matter when `MAIL_MAILER=cloudflare`, and production sends through Cloud's Resend integration
(`MAIL_MAILER=resend`), so the two variables are inert.

The Rust app has no Cloudflare mailer (Laravel Rust 0.2 ships `resend`, `ses`, `log`, and `failover`) and doesn't
read the variables, so don't copy them to the new application. Leave them on the PHP application until it's
deleted. Sending through Cloudflare Email Workers would need a custom mail transport; it isn't needed for the
migration.

## Cutover runbook

Each step says how to undo it. Steps 1 to 3 change nothing the PHP site uses. Steps 4 and 5 are done together in
one short window.

### 0. Before you start

- Merge the `deploy` pull request, and confirm CI on `main` is green.
- Note when Cloud last backed up the `518codes` database, or take a manual backup or branch, so you have a
  restore point before the first Rust deploy.
- Pick a quiet time, and tell the organizers admin edits will be briefly unavailable in step 4.

### 1. Create the Rust application (nothing live changes)

1. Create a new application from `518-codes/website-rust` in the same organization, in `us-east-2`.
   Create its environment on the `main` branch.
2. Keep the pre-filled build commands (`npm ci --audit false`, `npm run build`, `cargo build --release`). Confirm
   the deploy command `website migrate --force` is uncommented, and set the startup and readiness health checks to the
   custom endpoint `/up`.
3. Set the App cluster to flex-512mb, one replica, hibernation on. **Don't turn the Scheduler on.**
4. Set `APP_NAME` to `518 Codes`.
5. **Do not attach Email and do not set `DISCORD_WEBHOOK_URL` yet.** Without them the app logs mail and posts
   nothing, so a test write during verification can't email members or alert Discord.

*Undo: delete the application. Nothing else depends on it.*

### 2. Attach the existing database and bucket

1. Add the existing `518codes` database cluster, database `main`, on its direct endpoint. Check that Cloud's
   injected variables (`DATABASE_URL`, or `DB_HOST` and friends) don't mention `-pooler`.
2. Add the existing `518_codes` bucket, name its disk `public`, and mark it the default disk.
3. Add a managed queue named `default`, marked as the default. It starts empty and isolated from the PHP queue.

*Undo: detach each resource from the Rust application. They stay attached to the PHP application.*

### 3. Deploy and verify on the Rust application's own `laravel.cloud` domain

The first deploy runs `website migrate --force`, which adds the `rust_*` tables for sessions, the cache, and
the queue to the production database (three migrations, so three new rows in `migrations`). It changes no PHP table, and the PHP site is unaffected.
`/up` answering means the deploy went live.

Verify, without submitting any form except logging in:

- `/up`, `/`, `/events`, an event page whose gallery images come from the bucket, `/map`, `/members`, a member
  profile with an avatar, `/api/v1/events`, `/api/v1/members` (its `avatar_url` is the bucket's URL), `/api/docs`,
  `/code-of-conduct`.
- `website storage:probe` prints `Disk: public (Laravel Cloud bucket)` and a URL that opens in the bucket; then
  `website storage:probe --delete <the printed path>`. It touches no database row.
- Event times show New York time, matching the PHP site (a wrong offset means the connection is on the pooler).
- Log in as an organizer with their existing password, open `/admin` and a meetup edit page.
- Compare against the PHP site with the same pages. The Cloud logs show no errors.

*Undo: nothing to undo; logging in only writes a row in `rust_sessions`.*

### 4. Switch over, in one window

Do these back to back, so no more than a few minutes pass with neither scheduler running. A gap is harmless:
each reminder window is 30 minutes wide and checked every 15, and the `reminder_*_sent_at` columns are shared, so the
Rust scheduler sends only what hasn't been sent. An overlap is not harmless.

1. **Stop the PHP scheduler and queue worker.** On the PHP application's App cluster, turn the **Scheduler** off.
   Wait for its managed queue to drain (depth 0 on the **Queues** tab, so no queued reminder or confirmation is
   lost), then remove the managed queue (or set its workers to 0). Save and redeploy the PHP environment.
2. **Start the Rust ones.** On the Rust application, turn the **Scheduler** on, add **Email** (Resend, the same
   `updates.518.codes` sender), and add `DISCORD_WEBHOOK_URL` with the PHP application's value. Save and redeploy.
   Check that `MAIL_MAILER=resend`, `MAIL_FROM_ADDRESS`, and `MAIL_FROM_NAME` arrived.
3. **Move the domain.** Unset `518.codes` as the PHP environment's primary domain, detach it, and add it to the Rust
   environment (use Cloud's pre-verification records first if the hostname isn't proxied, to avoid a gap in HTTPS),
   set it as primary, and follow the DNS records Cloud shows. Redeploy the Rust environment so `APP_URL` becomes
   `https://518.codes`, and check it.
4. **Verify live.** Open `https://518.codes/up` and the home page. Sign in. Have an organizer RSVP to an
   upcoming event with a team email: the confirmation arrives, Discord posts, the **Queues** tab shows the job
   finishing. Delete that RSVP in `/admin/rsvps`. At the next `:00`, `:15`, `:30`, or `:45`, check the Rust logs for
   the `notifications:send-reminders` runs.

*Undo: see [Rolling back](#rolling-back).*

### 5. Afterwards

- Watch the logs and the Queues tab for a day. A failed job appears in the dashboard.
- After a week or two with no rollback, delete the PHP environment and remove its `CLOUDFLARE_*` variables.
  The PHP-only tables (`sessions`, `cache`, `cache_locks`, `jobs`, `failed_jobs`, `job_batches`) are harmless; leave
  them. Don't drop anything the PHP app used without a restore point.

## Rolling back

Each of these is independent, and the data is shared, so a rollback loses nothing:

1. **Domain:** unset `518.codes` as primary on the Rust environment, detach it, and re-add it on the PHP environment.
2. **Schedulers:** turn the Rust **Scheduler** off, wait for the Rust queue to drain, then turn the PHP **Scheduler**
   back on and re-add its managed queue. Do this in the same window, for the same reason as in step 4.
3. **Email and Discord:** remove them from the Rust application.
4. **Data:** nothing to restore. The Rust app writes the same tables in the same shapes, and people who signed up
   or RSVPed on the Rust site are visible to the PHP site. Optionally remove the `rust_*` tables and their three
   `migrations` rows; leave them if the PHP site's `php artisan migrate:rollback` is never going to run, since that
   command would try to roll back a batch whose migration files it doesn't have.

## Differences users and organizers will notice

- **Everyone signs in once more.** The Rust app keeps sessions in `rust_sessions` and signs its own cookies, so
  PHP sessions, and the PHP app's remember-me cookies, don't carry over. Passwords, API tokens, and everything else
  do. After a rollback people sign in again on the PHP site; its sessions are still in `sessions`.
- **Rate limits start empty.** The counters are in `rust_cache`, so a deploy or a second instance doesn't reset them.
  They are not shared with PHP's `cache` table.
- **Profile photos live in the bucket.** They upload to the `public` disk, as the PHP app's did, and on Cloud that disk
  is the bucket, so photos survive redeploys and PHP and Rust show the same files at the same URLs. A photo whose file
  is missing shows the member's initials instead of a broken image. See [Object storage](#object-storage).
- **Admin panel.** It is rebuilt in React under `/admin`, on Filament's URLs, but it isn't Filament, so it looks
  different.
- **Seed data.** `website db:seed team` and `website db:seed mock_map_events` are the PHP app's `TeamSeeder` and
  `MockMapEventsSeeder`. `TeamSeeder` gives a new account the password `password`; run it only on a development
  database.
