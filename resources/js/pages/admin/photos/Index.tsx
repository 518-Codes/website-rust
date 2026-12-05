import { Link, router } from '@inertiajs/react';
import { ArrowDownIcon, ArrowUpIcon, PencilSquareIcon, TrashIcon } from '@heroicons/react/20/solid';
import { PhotoIcon } from '@heroicons/react/24/outline';
import { useState } from 'react';
import DataTable from '../../../components/admin/table';
import { buttonClass, ConfirmModal, StatusBadge } from '../../../components/admin/ui';
import AdminLayout from '../../../layouts/AdminLayout';
import type { Paginator, TableState } from '../../../types/admin';

type Photo = {
    id: number;
    thumbnail_url: string | null;
    alt: string;
    album: string | null;
    meetup: string | null;
    taken_on: string | null;
    sort_order: number;
    published: boolean;
};

const move = (photo: Photo, direction: 'up' | 'down') =>
    router.post(`/admin/photos/${photo.id}/moves`, { direction }, { preserveScroll: true });

export default function Index({
    photos,
    table,
    reorderable,
}: {
    photos: Paginator<Photo>;
    table: TableState;
    reorderable: boolean;
}) {
    const [deleting, setDeleting] = useState<Photo | null>(null);
    const iconButton = 'flex size-7 items-center justify-center rounded-md text-zinc-400 transition hover:bg-zinc-100';

    return (
        <AdminLayout
            title="Photos"
            breadcrumbs={[{ label: 'Photos', href: '/admin/photos' }, { label: 'List' }]}
            actions={
                <Link href="/admin/photos/create" className={buttonClass()}>
                    Upload photos
                </Link>
            }
        >
            <DataTable
                rows={photos}
                state={table}
                bulkDeleteUrl="/admin/photos"
                emptyHeading="No photos yet"
                emptyDescription="Upload some to show on the gallery page."
                emptyIcon={<PhotoIcon className="size-6" />}
                columns={[
                    {
                        key: 'thumbnail',
                        label: 'Photo',
                        render: (photo) =>
                            photo.thumbnail_url ? (
                                <img src={photo.thumbnail_url} alt="" className="h-12 w-16 rounded-md object-cover" />
                            ) : (
                                <div className="h-12 w-16 rounded-md bg-zinc-100" />
                            ),
                    },
                    {
                        key: 'alt',
                        label: 'Alt text',
                        sortable: true,
                        className: 'max-w-xs truncate',
                        render: (photo) => photo.alt,
                    },
                    { key: 'album', label: 'Album', render: (photo) => photo.album ?? '—' },
                    { key: 'meetup', label: 'Meetup', render: (photo) => photo.meetup ?? '—' },
                    { key: 'taken_on', label: 'Taken', sortable: true, render: (photo) => photo.taken_on ?? '—' },
                    {
                        key: 'published',
                        label: 'Status',
                        render: (photo) => <StatusBadge status={photo.published ? 'published' : 'draft'} />,
                    },
                    {
                        key: 'sort_order',
                        label: 'Order',
                        sortable: true,
                        render: (photo) => (
                            <span className="flex items-center gap-1">
                                <span className="w-6 tabular-nums">{photo.sort_order}</span>
                                {reorderable && (
                                    <>
                                        <button
                                            type="button"
                                            aria-label="Move up"
                                            onClick={() => move(photo, 'up')}
                                            className={iconButton}
                                        >
                                            <ArrowUpIcon className="size-4" />
                                        </button>
                                        <button
                                            type="button"
                                            aria-label="Move down"
                                            onClick={() => move(photo, 'down')}
                                            className={iconButton}
                                        >
                                            <ArrowDownIcon className="size-4" />
                                        </button>
                                    </>
                                )}
                            </span>
                        ),
                    },
                ]}
                actions={(photo) => (
                    <>
                        <Link
                            href={`/admin/photos/${photo.id}/edit`}
                            className="inline-flex items-center gap-1 text-sm font-semibold text-amber-600 hover:underline"
                        >
                            <PencilSquareIcon className="size-4" />
                            Edit
                        </Link>
                        <button
                            type="button"
                            onClick={() =>
                                photo.published
                                    ? router.delete(`/admin/photos/${photo.id}/publication`, { preserveScroll: true })
                                    : router.post(`/admin/photos/${photo.id}/publication`, {}, { preserveScroll: true })
                            }
                            className="inline-flex items-center gap-1 text-sm font-semibold text-zinc-600 hover:underline"
                        >
                            {photo.published ? 'Unpublish' : 'Publish'}
                        </button>
                        <button
                            type="button"
                            onClick={() => setDeleting(photo)}
                            className="inline-flex items-center gap-1 text-sm font-semibold text-red-600 hover:underline"
                        >
                            <TrashIcon className="size-4" />
                            Delete
                        </button>
                    </>
                )}
            />
            <ConfirmModal
                open={deleting !== null}
                onClose={() => setDeleting(null)}
                heading="Delete photo"
                description="The photo and its files are deleted for good."
                onConfirm={() =>
                    router.delete(`/admin/photos/${deleting!.id}`, {
                        preserveScroll: true,
                        onFinish: () => setDeleting(null),
                    })
                }
            />
        </AdminLayout>
    );
}
