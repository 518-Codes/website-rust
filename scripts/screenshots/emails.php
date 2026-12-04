<?php

/**
 * Renders the PHP app's notification emails from the screenshot fixture, for the "before" side of
 * the email screenshots: php scripts/screenshots/emails.php <out-dir>
 *
 * Run it inside the PHP checkout's environment (php_env in scripts/compat/common.sh) on a copy of
 * the fixture, with FIXTURE_NOW set and PHP_APP_DIR pointing at the checkout. It triggers each
 * email the way the site does, with real model writes and the notifications queued on the sync
 * connection, and the `array` mailer keeps them in memory, so nothing is sent. Each email lands in
 * <out-dir>/<slug>.html, .txt and .subject. The Rust side's tests/compat.rs renders the same
 * emails from the same rows, so both sides must change the same rows in the same order.
 */

use App\Enums\MeetupStatus;
use App\Models\Meetup;
use App\Models\Rsvp;
use App\Models\User;
use Illuminate\Contracts\Console\Kernel;
use Illuminate\Support\Carbon;
use Illuminate\Support\Facades\Artisan;
use Illuminate\Support\Facades\Http;
use Illuminate\Support\Facades\Mail;

$directory = rtrim($argv[1] ?? '', '/');
if ($directory === '') {
    fwrite(STDERR, "usage: php emails.php <out-dir>\n");
    exit(1);
}
@mkdir($directory, 0777, true);

chdir(getenv('PHP_APP_DIR') ?: getcwd());
require 'vendor/autoload.php';
$app = require 'bootstrap/app.php';
$app->make(Kernel::class)->bootstrap();
Http::fake();

Carbon::setTestNow(Carbon::parse(getenv('FIXTURE_NOW')));

$sent = 0;

/** Saves the first email sent since the last call. */
$save = function (string $slug) use ($directory, &$sent) {
    $messages = Mail::mailer('array')->getSymfonyTransport()->messages();
    $message = $messages[$sent]->getOriginalMessage();
    $sent = count($messages);
    file_put_contents("$directory/$slug.html", $message->getHtmlBody());
    file_put_contents("$directory/$slug.txt", $message->getTextBody());
    file_put_contents("$directory/$slug.subject", $message->getSubject());
    echo "saved $slug ($sent sent so far)\n";
};

$meetup = fn (string $slug) => Meetup::where('slug', $slug)->firstOrFail();

// A guest RSVPs, then a member (barbara has every preference on) RSVPs to the same event.
$build = $meetup('rust-build-night');
$build->update(['what_to_expect' => '<p>Bring a laptop if you&#039;ve got one.</p><ul><li>Pizza and drinks</li></ul>']);
Rsvp::create(['meetup_id' => $build->id, 'user_id' => null, 'name' => 'Katherine Johnson', 'email' => 'katherine@example.com']);
$save('email-rsvp-guest');

$barbara = User::where('email', 'barbara@518.codes')->firstOrFail();
Rsvp::create(['meetup_id' => $build->id, 'user_id' => $barbara->id, 'name' => $barbara->name, 'email' => $barbara->email]);
$save('email-rsvp-member');

// Publishing a draft announces it to every member who wants announcements.
$draft = $meetup('draft-spring-workshop-series');
$draft->update(['what_to_expect' => '<p>Hands-on exercises, &amp; snacks.</p>']);
$draft->update(['status' => MeetupStatus::Published]);
$save('email-announcement');

// The reminder windows: 24 hours and one hour before the happy hour.
$happyHour = $meetup('wednesday-happy-hour');
foreach (['24h' => $happyHour->starts_at->copy()->subDay(), '1h' => $happyHour->starts_at->copy()->subHour()] as $timing => $at) {
    Carbon::setTestNow($at);
    Artisan::call('notifications:send-reminders', ['--timing' => $timing]);
    $save("email-reminder-$timing");
}
