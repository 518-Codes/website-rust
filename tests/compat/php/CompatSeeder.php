<?php

namespace Database\Seeders;

use App\Enums\MeetupStatus;
use App\Models\Experience;
use App\Models\Image;
use App\Models\Meetup;
use App\Models\MeetupScheduleItem;
use App\Models\Project;
use App\Models\Rsvp;
use App\Models\Skill;
use App\Models\Tag;
use App\Models\User;
use Illuminate\Database\Console\Seeds\WithoutModelEvents;
use Illuminate\Database\Seeder;
use Illuminate\Support\Carbon;
use Illuminate\Support\Facades\DB;
use Illuminate\Support\Facades\Hash;
use Illuminate\Support\Str;
use Laravel\Sanctum\PersonalAccessToken;

/**
 * The compatibility fixture for the Laravel Rust rebuild (518-Codes/website-rust).
 *
 * The Rust repository keeps this file in tests/compat/php and copies it into a checkout of the
 * PHP app at the pinned commit, so the PHP app's own migrations, models, casts, and password
 * hashing produce the data. It is deterministic: Faker is seeded, the clock is frozen at
 * FIXTURE_NOW (default: the start of the current hour), and passwords and API tokens are fixed.
 * Model events are off, so no notifications, Discord alerts, or geocoding requests go out.
 *
 * Logins (all PHP-hashed with bcrypt, cost 12):
 *   admin@518.codes   / admin-password    (is_admin, remembered: has a remember_token)
 *   grace@518.codes   / member-password   (and every other member below)
 *   unverified@518.codes / member-password (email_verified_at is NULL)
 */
class CompatSeeder extends Seeder
{
    use WithoutModelEvents;

    public const ADMIN_PASSWORD = 'admin-password';

    public const MEMBER_PASSWORD = 'member-password';

    public function run(): void
    {
        $now = Carbon::parse(env('FIXTURE_NOW') ?: now()->startOfHour());
        Carbon::setTestNow($now);
        fake()->seed(518);
        mt_srand(518);

        $skills = $this->skills();
        $tags = $this->tags();
        $users = $this->users($skills);
        $this->meetups($now, $tags, $users);
        $this->tokens($now, $users);
        $this->frameworkRows($now, $users);

        Carbon::setTestNow();
    }

    /** @return array<string, Skill> */
    private function skills(): array
    {
        $skills = [];
        foreach (['PHP', 'Laravel', 'Rust', 'TypeScript', 'React', 'Go', 'Python', 'PostgreSQL', 'DevOps', 'Swift', 'Design', 'Machine Learning'] as $name) {
            $skills[$name] = Skill::create(['name' => $name, 'slug' => Str::slug($name)]);
        }

        return $skills;
    }

    /** @return array<string, Tag> */
    private function tags(): array
    {
        $tags = [];
        foreach (['happy hour', 'build night', 'talks', 'workshop', 'rust', 'ai', 'web', 'beginner friendly'] as $name) {
            $tags[$name] = Tag::create(['name' => $name, 'slug' => Str::slug($name)]);
        }

        return $tags;
    }

    /**
     * @param  array<string, Skill>  $skills
     * @return array<string, User>
     */
    private function users(array $skills): array
    {
        $adminHash = Hash::make(self::ADMIN_PASSWORD);
        $memberHash = Hash::make(self::MEMBER_PASSWORD);

        $people = [
            'ada' => ['Ada Admin', 'admin@518.codes', true, 'Organizer, 518.codes', 'Runs the Wednesday happy hours and keeps the lights on.', '518.codes', ['Laravel', 'PHP', 'Rust', 'DevOps']],
            'grace' => ['Grace Hopper', 'grace@518.codes', false, 'Staff Engineer at Hudson Compute', 'Compilers, COBOL archaeology, and nanoseconds on a string.', 'Hudson Compute', ['Rust', 'Go', 'PostgreSQL']],
            'linus' => ['Linus Park', 'linus@518.codes', false, 'Kernel hacker in Troy', 'Mostly drivers. Occasionally a terminal emulator.', 'Collar City Labs', ['Rust', 'DevOps']],
            'margaret' => ['Margaret Chen', 'margaret@518.codes', false, 'Mobile lead', 'Ships iOS apps for the Capital Region\'s hospitals.', 'Albany Med Digital', ['Swift', 'TypeScript', 'Design']],
            'dennis' => ['Dennis Ortiz', 'dennis@518.codes', false, 'Full-stack developer', 'Laravel by day, synthesizers by night.', 'Freelance', ['Laravel', 'PHP', 'React', 'TypeScript']],
            'barbara' => ['Barbara Liskov', 'barbara@518.codes', false, 'Data scientist', 'Models that explain themselves.', 'Saratoga Analytics', ['Python', 'Machine Learning', 'PostgreSQL']],
        ];

        $preferences = [
            'ada' => ['rsvp_confirmation' => true, 'announcements' => true, 'reminders_enabled' => true, 'reminder_timing' => ['24h', '1h']],
            'grace' => ['rsvp_confirmation' => false, 'announcements' => true, 'reminders_enabled' => true, 'reminder_timing' => ['24h']],
            'linus' => ['rsvp_confirmation' => true, 'announcements' => false, 'reminders_enabled' => false, 'reminder_timing' => []],
            'margaret' => ['rsvp_confirmation' => true, 'announcements' => true, 'reminders_enabled' => true, 'reminder_timing' => ['1h']],
            'dennis' => null,
            'barbara' => ['rsvp_confirmation' => true, 'announcements' => true, 'reminders_enabled' => true, 'reminder_timing' => ['24h', '1h']],
        ];

        $users = [];
        foreach ($people as $username => [$name, $email, $admin, $headline, $bio, $company, $userSkills]) {
            $user = User::create([
                'name' => $name,
                'username' => $username,
                'email' => $email,
                'password' => $admin ? $adminHash : $memberHash,
                'headline' => $headline,
                'bio' => $bio,
                'company' => $company,
                'website_url' => "https://{$username}.example.com",
                'github_url' => "https://github.com/{$username}-518",
                'twitter_url' => $username === 'dennis' ? null : "https://x.com/{$username}518",
                'linkedin_url' => "https://www.linkedin.com/in/{$username}-518",
            ]);
            // Neither is fillable, as in the PHP app, so set them directly.
            $user->forceFill([
                'is_admin' => $admin,
                'email_verified_at' => now()->subDays(30),
                'remember_token' => $admin ? 'compat-admin-remember-token-0123456789abcdefghijklmnopqrstuv' : null,
            ]);
            if ($preferences[$username] !== null) {
                $user->notification_preferences = new \App\DTOs\NotificationPreferences(
                    rsvpConfirmation: $preferences[$username]['rsvp_confirmation'],
                    announcements: $preferences[$username]['announcements'],
                    remindersEnabled: $preferences[$username]['reminders_enabled'],
                    reminderTiming: $preferences[$username]['reminder_timing'],
                );
            }
            $user->save();

            $user->skills()->attach(collect($userSkills)->map(fn (string $skill) => $skills[$skill]->id));

            foreach (range(0, 1 + ($user->id % 2)) as $i) {
                $start = 2016 + $i * 3;
                Experience::create([
                    'user_id' => $user->id,
                    'title' => fake()->jobTitle(),
                    'company' => fake()->company(),
                    'start_year' => $start,
                    'end_year' => $i === 0 ? $start + 2 : null,
                    'description' => fake()->sentence(),
                ]);
            }

            foreach (range(0, $user->id % 3) as $i) {
                Project::create([
                    'user_id' => $user->id,
                    'title' => ucwords(fake()->words(3, true)),
                    'url' => $i === 0 ? "https://github.com/{$username}-518/".Str::slug(fake()->word()) : null,
                    'description' => fake()->sentence(),
                ]);
            }

            $users[$username] = $user;
        }

        $unverified = User::create([
            'name' => 'Una Verified',
            'username' => 'una',
            'email' => 'unverified@518.codes',
            'password' => $memberHash,
        ]);
        $users['una'] = $unverified;

        return $users;
    }

    /**
     * @param  array<string, Tag>  $tags
     * @param  array<string, User>  $users
     */
    private function meetups(Carbon $now, array $tags, array $users): void
    {
        $schedule = [
            ['time' => '6:30 PM', 'title' => 'Doors open', 'note' => 'Come in, get settled, grab a drink.'],
            ['time' => '7:00 PM', 'title' => 'Talks & demos', 'note' => 'Half-broken things especially welcome. No slides required.'],
            ['time' => '8:00 PM', 'title' => 'Open discussion', 'note' => null],
            ['time' => '9:00 PM', 'title' => 'Hallway track', 'note' => 'Continues wherever the group ends up.'],
        ];

        $venues = [
            ['The Hollow Bar + Kitchen, 79 N Pearl St, Albany, NY', 42.6527, -73.7520],
            ['Troy Music Hall, 30 2nd St, Troy, NY', 42.7284, -73.6918],
            ['Proctors Theatre, 432 State St, Schenectady, NY', 42.8145, -73.9397],
            ['Saratoga Springs City Center, 522 Broadway, Saratoga Springs, NY', 43.0831, -73.7846],
            ['Albany Pump Station, 19 Quackenbush Square, Albany, NY', 42.6571, -73.7499],
            ['miSci Museum, 15 Nott Terrace, Schenectady, NY', 42.8175, -73.9375],
        ];

        // [title, status, day offset (null: in progress), duration hours (null: no ends_at), tags, extras]
        $meetups = [
            ['Wednesday Happy Hour', MeetupStatus::Published, 2, 3, ['happy hour'], ['schedule', 'images', 'contact']],
            ['Rust Build Night', MeetupStatus::Published, 5, 3, ['build night', 'rust'], ['schedule', 'images']],
            ['Intro to Laravel Workshop', MeetupStatus::Published, 9, 2, ['workshop', 'web', 'beginner friendly'], ['schedule', 'contact']],
            ['AI Show and Tell', MeetupStatus::Published, 16, null, ['talks', 'ai'], ['schedule']],
            ['Winter Lightning Talks', MeetupStatus::Published, 30, 3, ['talks'], []],
            ['Capital Region Hack Day', MeetupStatus::Published, 45, 8, ['build night', 'web'], ['images']],
            ['Live: Monthly Build Night', MeetupStatus::Published, null, 3, ['build night'], ['schedule', 'images', 'contact']],
            ['Autumn Happy Hour', MeetupStatus::Published, -3, 3, ['happy hour'], ['images']],
            ['Postgres Deep Dive', MeetupStatus::Published, -10, 2, ['talks', 'workshop'], ['schedule']],
            ['Hacktoberfest Kickoff', MeetupStatus::Published, -40, 3, ['build night', 'beginner friendly'], []],
            ['Summer Rooftop Meetup', MeetupStatus::Published, -70, null, ['happy hour'], []],
            ['Draft: Spring Workshop Series', MeetupStatus::Draft, 60, 3, ['workshop'], ['contact']],
            ['Draft: Unannounced Venue Night', MeetupStatus::Draft, 20, null, [], ['no-coordinates']],
            ['Cancelled: Snowed-in Build Night', MeetupStatus::Cancelled, 12, 3, ['build night'], []],
            ['Cancelled: Summer Picnic', MeetupStatus::Cancelled, -25, 4, ['happy hour'], []],
        ];

        $members = collect($users)->except(['una'])->values();

        foreach ($meetups as $index => [$title, $status, $day, $hours, $meetupTags, $extras]) {
            $venue = $venues[$index % count($venues)];
            $startsAt = $day === null
                ? $now->copy()->subHour()
                : $now->copy()->startOfDay()->addDays($day)->setTime(18, 30);
            $endsAt = $hours === null ? null : $startsAt->copy()->addHours($hours);
            $noCoordinates = in_array('no-coordinates', $extras, true);

            $meetup = Meetup::create([
                'title' => $title,
                'slug' => Str::slug($title),
                'description' => '<p>'.implode('</p><p>', fake()->paragraphs(2)).'</p>',
                'what_to_expect' => in_array('schedule', $extras, true) ? '<p>'.fake()->paragraph().'</p><ul><li>Pizza and drinks</li><li>Laptops welcome</li></ul>' : null,
                'location' => $noCoordinates ? 'Somewhere in Albany, NY (TBA)' : $venue[0],
                'latitude' => $noCoordinates ? null : $venue[1],
                'longitude' => $noCoordinates ? null : $venue[2],
                'starts_at' => $startsAt,
                'ends_at' => $endsAt,
                'status' => $status,
                'contact_email' => in_array('contact', $extras, true) ? 'hello@518.codes' : null,
            ]);

            $meetup->tags()->attach(collect($meetupTags)->map(fn (string $tag) => $tags[$tag]->id));

            if (in_array('schedule', $extras, true)) {
                foreach ($schedule as $order => $item) {
                    MeetupScheduleItem::create(['meetup_id' => $meetup->id, 'order' => $order] + $item);
                }
            }

            if (in_array('images', $extras, true)) {
                foreach ([0, 1] as $order) {
                    Image::create([
                        'imageable_type' => Meetup::class,
                        'imageable_id' => $meetup->id,
                        'path' => "meetups/{$meetup->slug}-{$order}.jpg",
                        'alt' => "{$title} photo ".($order + 1),
                        'order' => $order,
                    ]);
                }
            }

            if ($status === MeetupStatus::Draft) {
                continue;
            }

            // Members RSVP to most events; guests fill the rest.
            foreach ($members as $m => $member) {
                if (($index + $m) % 3 === 0) {
                    continue;
                }
                $this->rsvp($meetup, $member->name, $member->email, $member->id, $startsAt, $now);
            }
            foreach (range(1, 2 + $index % 4) as $g) {
                $this->rsvp($meetup, fake()->name(), fake()->unique()->safeEmail(), null, $startsAt, $now);
            }
        }
    }

    private function rsvp(Meetup $meetup, string $name, string $email, ?int $userId, Carbon $startsAt, Carbon $now): void
    {
        $past = $startsAt->lt($now);

        Rsvp::create([
            'meetup_id' => $meetup->id,
            'user_id' => $userId,
            'name' => $name,
            'email' => $email,
            'reminder_24h_sent_at' => $past ? $startsAt->copy()->subDay() : null,
            'reminder_1h_sent_at' => $past ? $startsAt->copy()->subHour() : null,
        ]);
    }

    /**
     * Sanctum tokens with known plain text. A client sends "{id}|{plain}"; Sanctum stores the
     * SHA-256 of the plain part. The fixture script writes the full bearer tokens to tokens.json.
     *
     * @param  array<string, User>  $users
     */
    private function tokens(Carbon $now, array $users): void
    {
        $tokens = [
            ['ada', 'cli', 'compat-admin-token-0000000000000000000000000', ['*'], $now->copy()->subHours(2), null],
            ['grace', 'iphone', 'compat-grace-token-0000000000000000000000000', ['*'], null, null],
            ['linus', 'expired', 'compat-linus-token-0000000000000000000000000', ['*'], $now->copy()->subDays(40), $now->copy()->subDays(10)],
        ];

        foreach ($tokens as [$username, $name, $plain, $abilities, $lastUsedAt, $expiresAt]) {
            PersonalAccessToken::forceCreate([
                'tokenable_type' => User::class,
                'tokenable_id' => $users[$username]->id,
                'name' => $name,
                'token' => hash('sha256', $plain),
                'abilities' => $abilities,
                'last_used_at' => $lastUsedAt,
                'expires_at' => $expiresAt,
            ]);
        }
    }

    /**
     * One row in each framework table the PHP app uses, so the Rust side can prove it leaves
     * them alone.
     *
     * @param  array<string, User>  $users
     */
    private function frameworkRows(Carbon $now, array $users): void
    {
        DB::table('sessions')->insert([
            'id' => 'compat-php-session-0000000000000000000000',
            'user_id' => $users['grace']->id,
            'ip_address' => '127.0.0.1',
            'user_agent' => 'CompatSeeder',
            'payload' => base64_encode(serialize(['_token' => 'compat'])),
            'last_activity' => $now->getTimestamp(),
        ]);
        DB::table('password_reset_tokens')->insert([
            'email' => $users['linus']->email,
            'token' => Hash::make('compat-reset-token'),
            'created_at' => $now,
        ]);
        DB::table('cache')->insert(['key' => 'laravel-cache-compat', 'value' => serialize('php'), 'expiration' => $now->getTimestamp() + 3600]);
        DB::table('cache_locks')->insert(['key' => 'laravel-cache-compat-lock', 'owner' => 'compat', 'expiration' => $now->getTimestamp() + 60]);
        DB::table('jobs')->insert(['queue' => 'default', 'payload' => '{"displayName":"Compat"}', 'attempts' => 0, 'reserved_at' => null, 'available_at' => $now->getTimestamp(), 'created_at' => $now->getTimestamp()]);
        DB::table('failed_jobs')->insert(['uuid' => '00000000-0000-4000-8000-000000000518', 'connection' => 'database', 'queue' => 'default', 'payload' => '{"displayName":"Compat"}', 'exception' => 'CompatException', 'failed_at' => $now]);
        DB::table('job_batches')->insert(['id' => '00000000-0000-4000-8000-000000000519', 'name' => 'compat', 'total_jobs' => 1, 'pending_jobs' => 0, 'failed_jobs' => 0, 'failed_job_ids' => '[]', 'options' => null, 'cancelled_at' => null, 'created_at' => $now->getTimestamp(), 'finished_at' => $now->getTimestamp()]);
    }
}
