import { Link, router } from '@inertiajs/react';
import { DocumentDuplicateIcon, EllipsisVerticalIcon, PencilSquareIcon, TrashIcon } from '@heroicons/react/20/solid';
import { useEffect, useRef, useState } from 'react';
import DataTable from '../../../components/admin/table';
import { buttonClass, ConfirmModal, StatusBadge } from '../../../components/admin/ui';
import AdminLayout from '../../../layouts/AdminLayout';
import type { MeetupStatus, Paginator, TableState } from '../../../types/admin';

type Meetup = {
    id: number;
    title: string;
    location: string;
    starts_at: string;
    status: MeetupStatus;
    rsvps_count: number;
};

/** The row's action group (Filament's ⋮ menu): "Duplicate to next week" and Delete. */
function ActionGroup({ onDuplicate, onDelete }: { onDuplicate: () => void; onDelete: () => void }) {
    const [open, setOpen] = useState(false);
    const menu = useRef<HTMLDivElement>(null);

    useEffect(() => {
        if (!open) return;
        const close = (event: MouseEvent) => {
            if (!menu.current?.contains(event.target as Node)) setOpen(false);
        };
        document.addEventListener('mousedown', close);
        return () => document.removeEventListener('mousedown', close);
    }, [open]);

    const item = 'flex w-full items-center gap-2 rounded-md px-2 py-2 text-sm whitespace-nowrap hover:bg-zinc-50';

    return (
        <div ref={menu} className="relative">
            <button
                type="button"
                aria-label="Actions"
                aria-expanded={open}
                onClick={() => setOpen(!open)}
                className="flex size-8 items-center justify-center rounded-lg text-zinc-400 hover:bg-zinc-50 hover:text-zinc-500"
            >
                <EllipsisVerticalIcon className="size-5" />
            </button>
            {open && (
                <div className="absolute end-0 z-10 mt-1 w-56 rounded-lg bg-white p-1 shadow-lg ring-1 ring-zinc-950/5">
                    <button
                        type="button"
                        className={`${item} text-zinc-700`}
                        onClick={() => {
                            setOpen(false);
                            onDuplicate();
                        }}
                    >
                        <DocumentDuplicateIcon className="size-5 text-zinc-400" />
                        Duplicate to next week
                    </button>
                    <button
                        type="button"
                        className={`${item} text-red-600`}
                        onClick={() => {
                            setOpen(false);
                            onDelete();
                        }}
                    >
                        <TrashIcon className="size-5" />
                        Delete
                    </button>
                </div>
            )}
        </div>
    );
}

export default function Index({ meetups, table }: { meetups: Paginator<Meetup>; table: TableState }) {
    const [duplicating, setDuplicating] = useState<Meetup | null>(null);
    const [deleting, setDeleting] = useState<Meetup | null>(null);
    const [processing, setProcessing] = useState(false);

    return (
        <AdminLayout
            title="Meetups"
            breadcrumbs={[{ label: 'Meetups', href: '/admin/meetups' }, { label: 'List' }]}
            actions={
                <Link href="/admin/meetups/create" className={buttonClass()}>
                    New meetup
                </Link>
            }
        >
            <DataTable
                rows={meetups}
                state={table}
                bulkDeleteUrl="/admin/meetups"
                columns={[
                    { key: 'title', label: 'Title', sortable: true, render: (meetup) => meetup.title },
                    { key: 'location', label: 'Location', render: (meetup) => meetup.location },
                    { key: 'starts_at', label: 'Starts at', sortable: true, render: (meetup) => meetup.starts_at },
                    { key: 'status', label: 'Status', render: (meetup) => <StatusBadge status={meetup.status} /> },
                    { key: 'rsvps_count', label: 'RSVPs', sortable: true, render: (meetup) => meetup.rsvps_count },
                ]}
                actions={(meetup) => (
                    <>
                        <Link
                            href={`/admin/meetups/${meetup.id}/edit`}
                            className="inline-flex items-center gap-1 text-sm font-semibold text-amber-600 hover:underline"
                        >
                            <PencilSquareIcon className="size-4" />
                            Edit
                        </Link>
                        <ActionGroup onDuplicate={() => setDuplicating(meetup)} onDelete={() => setDeleting(meetup)} />
                    </>
                )}
            />
            <ConfirmModal
                open={duplicating !== null}
                onClose={() => setDuplicating(null)}
                color="primary"
                heading={`Duplicate "${duplicating?.title ?? ''}" to next week`}
                description="Creates a draft copy one week later with the same details, schedule, images, and tags. Review it, then publish."
                confirmLabel="Create draft"
                processing={processing}
                onConfirm={() =>
                    router.post(
                        `/admin/meetups/${duplicating!.id}/duplicates`,
                        {},
                        {
                            onStart: () => setProcessing(true),
                            onFinish: () => {
                                setProcessing(false);
                                setDuplicating(null);
                            },
                        },
                    )
                }
            />
            <ConfirmModal
                open={deleting !== null}
                onClose={() => setDeleting(null)}
                heading="Delete meetup"
                onConfirm={() =>
                    router.delete(`/admin/meetups/${deleting!.id}`, {
                        preserveScroll: true,
                        onFinish: () => setDeleting(null),
                    })
                }
            />
        </AdminLayout>
    );
}
