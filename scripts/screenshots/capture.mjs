// Capture the pages in docs/screenshots/manifest.json with agent-browser. Run it through
// scripts/screenshots/capture.sh, which starts both sites against the same fixture first.
//
//   node scripts/screenshots/capture.mjs --php <url> --rust <url> --php-db <sqlite> --rust-db <sqlite> \
//       [--shots before,after] [slug ...]
//
// Each page is captured full page at every viewport in the manifest into
// docs/screenshots/<slug>/{before,after}-{desktop,mobile}.png: before from the PHP site's
// `php_path`, after from the Rust site's `rust_path` (skipped while it is null), each after the
// page's optional `steps`, agent-browser commands such as ["fill", "#title", "Rust Night"]. Pages that need a
// login share one browser session per site and login, which logs in once through that site's
// own login code with the fixture's credentials.
// A page's optional `setup` and `teardown` are SQL run on that site's SQLite database before and after
// its shots, for a state the fixture doesn't have, such as an avatar whose file is missing. A
// `setup` may name a list in the manifest's `fixtures` instead, for data several pages share, such as
// the forum's posts (the `rust_*` tables exist only on the Rust site, so those pages have no `php_path`).
// A step's `{repo}` is the repository's path, for a file to upload, such as the gallery's sample photos.
// A page's optional `viewports` limits it to some of the manifest's viewports, such as
// ["mobile"] for the admin panel's sidebar drawer.
import { execFileSync } from 'node:child_process';
import { mkdirSync, readFileSync, renameSync, rmSync, statSync } from 'node:fs';
import { join, resolve } from 'node:path';

const repo = resolve(import.meta.dirname, '../..');
const manifest = JSON.parse(readFileSync(join(repo, 'docs/screenshots/manifest.json'), 'utf8'));
const credentials = {
    member: { email: 'grace@518.codes', password: 'member-password' },
    admin: { email: 'admin@518.codes', password: 'admin-password' },
};
const maxBytes = 450 * 1024;

const options = { shots: ['before', 'after'], slugs: [] };
for (let args = process.argv.slice(2); args.length > 0;) {
    const arg = args.shift();
    if (arg === '--php') options.php = args.shift();
    else if (arg === '--rust') options.rust = args.shift();
    else if (arg === '--php-db') options.phpDatabase = args.shift();
    else if (arg === '--rust-db') options.rustDatabase = args.shift();
    else if (arg === '--shots') options.shots = args.shift().split(',');
    else options.slugs.push(arg);
}

const sites = {
    before: { base: options.php, database: options.phpDatabase, path: (page) => page.php_path, logIn: logInToPhp },
    after: { base: options.rust, database: options.rustDatabase, path: (page) => page.rust_path, logIn: logInToRust },
};

function browser(session, ...args) {
    return execFileSync('agent-browser', ['--session', session, ...args], {
        encoding: 'utf8',
        stdio: ['ignore', 'pipe', 'pipe'],
    });
}

/** Runs a page's `setup` or `teardown`: a list of statements, or the name of a list in the manifest's `fixtures`. */
function sql(database, statements = []) {
    if (typeof statements === 'string') statements = manifest.fixtures[statements];
    for (const statement of statements) execFileSync('sqlite3', [database, statement]);
}

/** PHP's /login is a Livewire component, so call its own `login` action, as its form does. */
function logInToPhp(session, base, { email, password }) {
    browser(session, 'open', `${base}/login`);
    browser(session, 'wait', '--fn', 'window.Livewire && Livewire.all().some((c) => c.name === "auth.login")');
    const login = `const wire = Livewire.all().find((c) => c.name === "auth.login").$wire;
        wire.email = ${JSON.stringify(email)}; wire.password = ${JSON.stringify(password)}; wire.login()`;
    browser(session, 'eval', login);
    browser(session, 'wait', '--fn', 'location.pathname !== "/login"');
}

/** The Rust site's POST /login, sent from its own origin as the login page's terminal sends it. */
function logInToRust(session, base, { email, password }) {
    browser(session, 'open', `${base}/login`);
    const login = `fetch("/login", { method: "POST", headers: { "Content-Type": "application/x-www-form-urlencoded",
        "X-XSRF-TOKEN": decodeURIComponent((document.cookie.match(/XSRF-TOKEN=([^;]+)/) || [])[1] || "") },
        body: new URLSearchParams({ email: ${JSON.stringify(email)}, password: ${JSON.stringify(password)}, remember: "on" }) })
        .then((response) => String(response.status))`;
    const status = browser(session, 'eval', login).trim().replace(/"/g, '');
    if (!['200', '302'].includes(status)) throw new Error(`Rust login answered ${status}`);
}

/** Keep each PNG well under 500 KB: quantize it, then shrink it until it fits. */
function compress(file) {
    execFileSync(
        'pngquant',
        ['--force', '--skip-if-larger', '--quality', '55-85', '--speed', '1', '--output', file, file],
        { stdio: 'ignore' },
    );
    for (let scale = 90; statSync(file).size > maxBytes && scale >= 30; scale -= 10) {
        execFileSync('convert', [file, '-resize', `${scale}%`, file]);
        execFileSync('pngquant', ['--force', '--quality', '40-80', '--output', file, file], { stdio: 'ignore' });
    }
    return statSync(file).size;
}

let failures = 0;
for (const shot of options.shots) {
    const site = sites[shot];
    for (const login of ['guest', 'member', 'admin']) {
        const pages = manifest.pages.filter(
            (page) =>
                page.login === login &&
                site.path(page) &&
                (options.slugs.length === 0 || options.slugs.includes(page.slug)),
        );
        if (pages.length === 0) continue;

        const session = `screenshots-${shot}-${login}`;
        try {
            browser(session, 'close');
        } catch {}
        if (login !== 'guest') site.logIn(session, site.base, credentials[login]);

        for (const page of pages) {
            sql(site.database, page.setup);
            for (const [viewport, [width, height]] of Object.entries(manifest.viewports)) {
                if (page.viewports && !page.viewports.includes(viewport)) continue;
                const directory = join(repo, 'docs/screenshots', page.slug);
                const file = join(directory, `${shot}-${viewport}.png`);
                mkdirSync(directory, { recursive: true });
                try {
                    browser(session, 'set', 'viewport', String(width), String(height), '1');
                    // The region map orbits and sparks on its own unless motion is reduced, which
                    // leaves one still frame that both sites render the same.
                    browser(session, 'set', 'media', ...(page.area === 'map' ? ['dark', 'reduced-motion'] : ['light']));
                    browser(session, 'open', `${site.base}${site.path(page)}`);
                    browser(session, 'wait', '--load', 'networkidle');
                    // A state behind a form, such as a validation error: fill fields and click, the
                    // same selectors on both sites.
                    for (const step of page.steps ?? []) {
                        browser(session, ...step.map((arg) => arg.replaceAll('{repo}', repo)));
                        browser(session, 'wait', '--load', 'networkidle');
                    }
                    // A full-page shot of a scrolled page repeats the sticky nav mid-page.
                    if (page.steps) browser(session, 'eval', 'window.scrollTo(0, 0)');
                    // Let typing effects, fonts, and map tiles settle.
                    browser(session, 'wait', '1500');
                    const raw = `${file}.raw.png`;
                    browser(session, 'screenshot', '--full', raw);
                    renameSync(raw, file);
                    const size = compress(file);
                    console.log(`${shot} ${viewport.padEnd(7)} ${page.slug} (${Math.round(size / 1024)} KB)`);
                } catch (error) {
                    failures++;
                    rmSync(`${file}.raw.png`, { force: true });
                    console.error(`FAILED ${shot} ${viewport} ${page.slug}: ${error.stderr || error.message}`);
                }
            }
            sql(site.database, page.teardown);
        }
        browser(session, 'close');
    }
}
process.exit(failures === 0 ? 0 : 1);
