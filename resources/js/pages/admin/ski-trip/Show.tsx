import { router, useForm, usePage } from '@inertiajs/react';
import { ArrowDownTrayIcon, ClipboardDocumentIcon } from '@heroicons/react/20/solid';
import { useEffect, useState } from 'react';
import { Badge, ViewLink } from '../../../components/admin/moderation';
import DataTable from '../../../components/admin/table';
import { Button, buttonClass, Field, inputClass, Section, SelectField } from '../../../components/admin/ui';
import AdminLayout from '../../../layouts/AdminLayout';
import type { Paginator, TableState } from '../../../types/admin';

type CarpoolRole = 'driver' | 'rider' | 'solo';

type Signup = {
    id: number;
    name: string;
    email: string;
    phone: string | null;
    discord_handle: string | null;
    community: string | null;
    dates: string[];
    tier: string;
    lesson_slot: string | null;
    carpool_role: CarpoolRole;
    carpool_seats: number | null;
    carries_gear: boolean;
    departure_area: string | null;
    notes: string | null;
    created_at: string;
};

type Choice = { value: string; label: string };

type Props = {
    trip: { path: string; status: string; banner_message: string | null; planned_date: string };
    statuses: (Choice & { message: string })[];
    headcount: { primary: number; backup: number; open_seats: number; riders: number; first_timers: number };
    signups: Paginator<Signup>;
    emails: string[];
    dates: Choice[];
    tiers: Choice[];
    filter: { date: string | null; tier: string | null; carpool_role: CarpoolRole | null };
    table: TableState;
};

const carpoolRoles: Choice[] = [
    { value: 'driver', label: 'Driver' },
    { value: 'rider', label: 'Rider' },
    { value: 'solo', label: 'Solo' },
];

const carpoolColors = { driver: 'green', rider: 'amber', solo: 'gray' } as const;

/** The ski trip: its go/no-go status, the totals, and the sign-ups with their filters and exports. */
export default function Show({ trip, statuses, headcount, signups, emails, dates, tiers, filter, table }: Props) {
    const query = usePage().url.split('?')[1];

    return (
        <AdminLayout title="Ski trip" actions={<ViewLink href={trip.path} />}>
            <StatusForm trip={trip} statuses={statuses} />

            <dl className="grid gap-4 sm:grid-cols-2 lg:grid-cols-5">
                <Stat label="Going Jan 30" value={headcount.primary} />
                <Stat label="Going Feb 6" value={headcount.backup} />
                <Stat label={`Open seats (${trip.planned_date})`} value={headcount.open_seats} />
                <Stat label={`Riders (${trip.planned_date})`} value={headcount.riders} />
                <Stat label={`First-timers (${trip.planned_date})`} value={headcount.first_timers} />
            </dl>

            <div className="grid gap-4">
                <div className="flex flex-wrap items-end gap-4">
                    <Filter name="date" label="Date" value={filter.date} options={dates} />
                    <Filter name="tier" label="Participation" value={filter.tier} options={tiers} />
                    <Filter name="carpool_role" label="Carpool" value={filter.carpool_role} options={carpoolRoles} />
                    <div className="flex flex-wrap gap-3 sm:ms-auto">
                        <CopyEmails emails={emails} />
                        <a href={`/admin/ski-trip/export${query ? `?${query}` : ''}`} className={buttonClass('gray')}>
                            <ArrowDownTrayIcon className="size-4 text-zinc-400" />
                            Export CSV
                        </a>
                    </div>
                </div>
                <DataTable
                    rows={signups}
                    state={table}
                    bulkDeleteUrl="/admin/ski-trip/signups"
                    emptyHeading="No sign-ups"
                    columns={[
                        {
                            key: 'name',
                            label: 'Name',
                            sortable: true,
                            render: (signup) => (
                                <Lines
                                    main={signup.name}
                                    details={[
                                        signup.email,
                                        signup.phone,
                                        [signup.discord_handle, signup.community].filter(Boolean).join(' · '),
                                    ]}
                                />
                            ),
                        },
                        {
                            key: 'dates',
                            label: 'Dates',
                            render: (signup) => (
                                <div className="grid justify-items-start gap-1">
                                    {signup.dates.map((date) => (
                                        <Badge key={date}>{date}</Badge>
                                    ))}
                                </div>
                            ),
                        },
                        {
                            key: 'tier',
                            label: 'Participation',
                            render: (signup) => <Lines main={signup.tier} details={[signup.lesson_slot]} />,
                        },
                        {
                            key: 'carpool',
                            label: 'Carpool',
                            render: (signup) => (
                                <div className="grid justify-items-start gap-1">
                                    <Badge color={carpoolColors[signup.carpool_role]}>{signup.carpool_role}</Badge>
                                    <Lines
                                        details={[
                                            signup.departure_area,
                                            signup.carpool_seats &&
                                                `${signup.carpool_seats} ${signup.carpool_seats === 1 ? 'seat' : 'seats'}${signup.carries_gear ? ', fits gear' : ''}`,
                                        ]}
                                    />
                                </div>
                            ),
                        },
                        {
                            key: 'notes',
                            label: 'Notes',
                            className: 'min-w-56 whitespace-normal',
                            render: (signup) => signup.notes,
                        },
                        {
                            key: 'created_at',
                            label: 'Signed up',
                            sortable: true,
                            render: (signup) => signup.created_at,
                        },
                    ]}
                />
            </div>
        </AdminLayout>
    );
}

function StatusForm({ trip, statuses }: Pick<Props, 'trip' | 'statuses'>) {
    const form = useForm({ status: trip.status, banner_message: trip.banner_message ?? '' });
    const standard = statuses.find((status) => status.value === form.data.status)?.message;

    return (
        <Section heading="Go / no-go banner">
            <form
                className="grid gap-6"
                onSubmit={(event) => {
                    event.preventDefault();
                    form.put('/admin/ski-trip', { preserveScroll: true });
                }}
            >
                <SelectField
                    label="Status"
                    value={form.data.status}
                    error={form.errors.status}
                    // A custom message was written for the old status, so it doesn't carry over.
                    onChange={(status) => form.setData({ status, banner_message: '' })}
                >
                    {statuses.map((status) => (
                        <option key={status.value} value={status.value}>
                            {status.label}
                        </option>
                    ))}
                </SelectField>
                <Field
                    label="Custom banner message"
                    htmlFor="banner_message"
                    error={form.errors.banner_message}
                    helper="Leave blank to show the standard message above in gray."
                >
                    <textarea
                        id="banner_message"
                        rows={3}
                        maxLength={500}
                        placeholder={standard}
                        value={form.data.banner_message}
                        onChange={(event) => form.setData('banner_message', event.target.value)}
                        className={inputClass(form.errors.banner_message)}
                    />
                </Field>
                <div>
                    <Button type="submit" disabled={form.processing}>
                        Save
                    </Button>
                </div>
            </form>
        </Section>
    );
}

function Stat({ label, value }: { label: string; value: number }) {
    return (
        <div className="rounded-xl bg-white p-5 shadow-sm ring-1 ring-zinc-950/5">
            <dt className="text-sm text-zinc-500">{label}</dt>
            <dd className="mt-1 text-3xl font-semibold tracking-tight">{value}</dd>
        </div>
    );
}

function Filter({
    name,
    label,
    value,
    options,
}: {
    name: string;
    label: string;
    value: string | null;
    options: Choice[];
}) {
    const select = (choice: string) => {
        const query = new URLSearchParams(window.location.search);
        query.delete('page');
        if (choice) query.set(name, choice);
        else query.delete(name);
        router.get(window.location.pathname, Object.fromEntries(query), {
            preserveState: true,
            preserveScroll: true,
            replace: true,
        });
    };

    return (
        <SelectField label={label} value={value ?? ''} onChange={select}>
            <option value="">All</option>
            {options.map((option) => (
                <option key={option.value} value={option.value}>
                    {option.label}
                </option>
            ))}
        </SelectField>
    );
}

/** Copies every filtered email, not just the page's, for the BCC line of the go/no-go email. */
function CopyEmails({ emails }: { emails: string[] }) {
    const [copied, setCopied] = useState(false);

    useEffect(() => setCopied(false), [emails]);

    const copy = async () => {
        await navigator.clipboard.writeText(emails.join(', '));
        setCopied(true);
    };

    return (
        <Button color="gray" onClick={copy} disabled={emails.length === 0}>
            <ClipboardDocumentIcon className="size-4 text-zinc-400" />
            {copied ? 'Copied' : `Copy ${emails.length} ${emails.length === 1 ? 'email' : 'emails'}`}
        </Button>
    );
}

function Lines({ main, details }: { main?: string; details: (string | number | null)[] }) {
    return (
        <div className="grid">
            {main && <span className="font-medium">{main}</span>}
            {details.filter(Boolean).map((detail) => (
                <span key={detail} className="text-xs text-zinc-500">
                    {detail}
                </span>
            ))}
        </div>
    );
}
