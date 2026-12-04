import { router, usePage } from '@inertiajs/react';
import { ArrowLeftStartOnRectangleIcon, CalendarDaysIcon } from '@heroicons/react/24/outline';
import DataTable from '../../components/admin/table';
import { Button, cx } from '../../components/admin/ui';
import AdminLayout, { Avatar } from '../../layouts/AdminLayout';
import type { Paginator, TableState } from '../../types/admin';

type Draft = {
    id: number;
    title: string;
    contact_email: string | null;
    location: string;
    starts_at: string;
    submitted: string;
};

type Props = {
    stats: { published: number; upcoming: number; rsvps: number; drafts: number };
    drafts: Paginator<Draft>;
    table: TableState;
};

function Stat({
    label,
    value,
    description,
    color,
}: {
    label: string;
    value: number;
    description: string;
    color: string;
}) {
    return (
        <div className="rounded-xl bg-white p-6 shadow-sm ring-1 ring-zinc-950/5">
            <p className="text-sm font-medium text-zinc-500">{label}</p>
            <p className="mt-2 text-3xl font-semibold tracking-tight">{value}</p>
            <p className={cx('mt-2 text-sm', color)}>{description}</p>
        </div>
    );
}

/** Filament's dashboard: the account widget, `StatsOverview`, and `DraftMeetupsWidget`. */
export default function Dashboard({ stats, drafts, table }: Props) {
    const { auth } = usePage().props;
    const name = auth.user?.name ?? '';

    return (
        <AdminLayout title="Dashboard">
            <div className="grid gap-6 md:grid-cols-2">
                <div className="flex items-center gap-x-3 rounded-xl bg-white p-6 shadow-sm ring-1 ring-zinc-950/5">
                    <Avatar name={name} className="size-10 text-base" />
                    <div className="flex-1">
                        <h2 className="text-base font-semibold">Welcome</h2>
                        <p className="text-sm text-zinc-500">{name}</p>
                    </div>
                    <Button color="gray" onClick={() => router.post('/admin/logout')}>
                        <ArrowLeftStartOnRectangleIcon className="size-5 text-zinc-400" />
                        Sign out
                    </Button>
                </div>
            </div>
            <div className="grid gap-6 md:grid-cols-3">
                <Stat
                    label="Published events"
                    value={stats.published}
                    description={`${stats.upcoming} upcoming`}
                    color="text-green-600"
                />
                <Stat label="Total RSVPs" value={stats.rsvps} description="across all events" color="text-amber-600" />
                <Stat
                    label="Pending drafts"
                    value={stats.drafts}
                    description="awaiting review"
                    color={stats.drafts > 0 ? 'text-red-600' : 'text-zinc-500'}
                />
            </div>
            <DataTable
                heading="Draft events awaiting review"
                rows={drafts}
                state={table}
                simple
                rowUrl={(draft) => `/admin/meetups/${draft.id}/edit`}
                emptyHeading="No drafts"
                emptyDescription="Host submissions and new draft events will appear here."
                emptyIcon={<CalendarDaysIcon className="size-6" />}
                columns={[
                    { key: 'title', label: 'Title', sortable: true, render: (draft) => draft.title },
                    {
                        key: 'contact_email',
                        label: 'Organiser',
                        render: (draft) => draft.contact_email ?? <span className="text-zinc-400">—</span>,
                    },
                    { key: 'location', label: 'Location', render: (draft) => draft.location },
                    { key: 'starts_at', label: 'Proposed date', sortable: true, render: (draft) => draft.starts_at },
                    { key: 'created_at', label: 'Submitted', sortable: true, render: (draft) => draft.submitted },
                ]}
            />
        </AdminLayout>
    );
}
