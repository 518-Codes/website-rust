import { router, useForm } from '@inertiajs/react';
import { TrashIcon } from '@heroicons/react/20/solid';
import { useState } from 'react';
import DataTable from '../../../components/admin/table';
import { Button, ConfirmModal, Field, inputClass, Modal, TextField } from '../../../components/admin/ui';
import AdminLayout from '../../../layouts/AdminLayout';
import type { Paginator, TableState } from '../../../types/admin';

type Rsvp = { id: number; meetup: string; name: string; email: string; created_at: string };

type Props = { rsvps: Paginator<Rsvp>; meetups: { id: number; title: string }[]; table: TableState };

/** Filament's `RsvpResource`: one list page, with the create form in a modal. */
export default function Index({ rsvps, meetups, table }: Props) {
    const [creating, setCreating] = useState(false);
    const [deleting, setDeleting] = useState<Rsvp | null>(null);
    const form = useForm({ meetup_id: '', name: '', email: '' });

    const close = () => {
        setCreating(false);
        form.reset();
        form.clearErrors();
    };

    return (
        <AdminLayout
            title="RSVPs"
            breadcrumbs={[{ label: 'RSVPs', href: '/admin/rsvps' }, { label: 'List' }]}
            actions={<Button onClick={() => setCreating(true)}>New RSVP</Button>}
        >
            <DataTable
                rows={rsvps}
                state={table}
                bulkDeleteUrl="/admin/rsvps"
                columns={[
                    { key: 'meetup', label: 'Meetup', sortable: true, render: (rsvp) => rsvp.meetup },
                    { key: 'name', label: 'Name', sortable: true, render: (rsvp) => rsvp.name },
                    { key: 'email', label: 'Email', render: (rsvp) => rsvp.email },
                    { key: 'created_at', label: 'Created at', sortable: true, render: (rsvp) => rsvp.created_at },
                ]}
                actions={(rsvp) => (
                    <button
                        type="button"
                        onClick={() => setDeleting(rsvp)}
                        className="inline-flex items-center gap-1 text-sm font-semibold text-red-600 hover:underline"
                    >
                        <TrashIcon className="size-4" />
                        Delete
                    </button>
                )}
            />

            <Modal open={creating} onClose={close}>
                <form
                    onSubmit={(event) => {
                        event.preventDefault();
                        form.post('/admin/rsvps', { preserveScroll: true, onSuccess: close });
                    }}
                >
                    <div className="flex items-center justify-between px-6 pt-6">
                        <h2 className="text-base font-semibold">Create RSVP</h2>
                    </div>
                    <div className="grid gap-6 p-6">
                        <Field label="Meetup" required error={form.errors.meetup_id} htmlFor="meetup_id">
                            <select
                                id="meetup_id"
                                value={form.data.meetup_id}
                                onChange={(event) => form.setData('meetup_id', event.target.value)}
                                className={inputClass(form.errors.meetup_id, 'admin-select')}
                            >
                                <option value="">Select an option</option>
                                {meetups.map((meetup) => (
                                    <option key={meetup.id} value={meetup.id}>
                                        {meetup.title}
                                    </option>
                                ))}
                            </select>
                        </Field>
                        <TextField
                            label="Name"
                            required
                            value={form.data.name}
                            error={form.errors.name}
                            onChange={(value) => form.setData('name', value)}
                        />
                        <TextField
                            label="Email address"
                            type="email"
                            required
                            value={form.data.email}
                            error={form.errors.email}
                            onChange={(value) => form.setData('email', value)}
                        />
                    </div>
                    <div className="flex gap-3 px-6 pb-6">
                        <Button type="submit" disabled={form.processing}>
                            Create
                        </Button>
                        <Button color="gray" onClick={close}>
                            Cancel
                        </Button>
                    </div>
                </form>
            </Modal>

            <ConfirmModal
                open={deleting !== null}
                onClose={() => setDeleting(null)}
                heading="Delete rsvp"
                onConfirm={() =>
                    router.delete(`/admin/rsvps/${deleting!.id}`, {
                        preserveScroll: true,
                        onFinish: () => setDeleting(null),
                    })
                }
            />
        </AdminLayout>
    );
}
