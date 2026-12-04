import { router } from '@inertiajs/react';
import { TrashIcon } from '@heroicons/react/20/solid';
import { useState } from 'react';
import MeetupForm, { type MeetupFields } from '../../../components/admin/MeetupForm';
import DataTable from '../../../components/admin/table';
import { Button, ConfirmModal } from '../../../components/admin/ui';
import AdminLayout from '../../../layouts/AdminLayout';
import type { Paginator, TableState, TagOption } from '../../../types/admin';

type Rsvp = { id: number; name: string; email: string; created_at: string };

type Props = { meetup: MeetupFields; tags: TagOption[]; rsvps: Paginator<Rsvp>; rsvps_table: TableState };

/** Filament's `EditMeetup`: the form, a Delete header action, and the RSVPs relation manager. */
export default function Edit({ meetup, tags, rsvps, rsvps_table }: Props) {
    const [deleting, setDeleting] = useState(false);
    const [deletingRsvp, setDeletingRsvp] = useState<Rsvp | null>(null);

    return (
        <AdminLayout
            title="Edit Meetup"
            breadcrumbs={[{ label: 'Meetups', href: '/admin/meetups' }, { label: 'Edit' }]}
            actions={
                <Button color="danger" onClick={() => setDeleting(true)}>
                    Delete
                </Button>
            }
        >
            <MeetupForm key={meetup.id} meetup={meetup} tags={tags} />

            <DataTable
                heading="RSVPs"
                rows={rsvps}
                state={rsvps_table}
                params={{ search: 'rsvps_search', sort: 'rsvps_sort', perPage: 'rsvps_per_page', page: 'rsvps_page' }}
                bulkDeleteUrl="/admin/rsvps"
                columns={[
                    { key: 'name', label: 'Name', sortable: true, render: (rsvp) => rsvp.name },
                    { key: 'email', label: 'Email', render: (rsvp) => rsvp.email },
                    { key: 'created_at', label: 'Created at', sortable: true, render: (rsvp) => rsvp.created_at },
                ]}
                actions={(rsvp) => (
                    <button
                        type="button"
                        onClick={() => setDeletingRsvp(rsvp)}
                        className="inline-flex items-center gap-1 text-sm font-semibold text-red-600 hover:underline"
                    >
                        <TrashIcon className="size-4" />
                        Delete
                    </button>
                )}
            />

            <ConfirmModal
                open={deleting}
                onClose={() => setDeleting(false)}
                heading="Delete meetup"
                onConfirm={() => router.delete(`/admin/meetups/${meetup.id}`)}
            />
            <ConfirmModal
                open={deletingRsvp !== null}
                onClose={() => setDeletingRsvp(null)}
                heading="Delete rsvp"
                onConfirm={() =>
                    router.delete(`/admin/rsvps/${deletingRsvp!.id}`, {
                        preserveScroll: true,
                        onFinish: () => setDeletingRsvp(null),
                    })
                }
            />
        </AdminLayout>
    );
}
