import { Link, router } from '@inertiajs/react';
import { PencilSquareIcon, TrashIcon } from '@heroicons/react/20/solid';
import { RectangleGroupIcon } from '@heroicons/react/24/outline';
import { useState } from 'react';
import DataTable from '../../../components/admin/table';
import { buttonClass, ConfirmModal, StatusBadge } from '../../../components/admin/ui';
import AdminLayout from '../../../layouts/AdminLayout';
import type { Paginator, TableState } from '../../../types/admin';

type Album = {
    id: number;
    title: string;
    slug: string;
    meetup: string | null;
    photos_count: number;
    sort_order: number;
    published: boolean;
};

export default function Index({ albums, table }: { albums: Paginator<Album>; table: TableState }) {
    const [deleting, setDeleting] = useState<Album | null>(null);

    return (
        <AdminLayout
            title="Albums"
            breadcrumbs={[{ label: 'Albums', href: '/admin/albums' }, { label: 'List' }]}
            actions={
                <Link href="/admin/albums/create" className={buttonClass()}>
                    New album
                </Link>
            }
        >
            <DataTable
                rows={albums}
                state={table}
                emptyHeading="No albums yet"
                emptyDescription="Create one to group photos from a meetup."
                emptyIcon={<RectangleGroupIcon className="size-6" />}
                columns={[
                    { key: 'title', label: 'Title', sortable: true, render: (album) => album.title },
                    { key: 'slug', label: 'Slug', render: (album) => album.slug },
                    { key: 'meetup', label: 'Meetup', render: (album) => album.meetup ?? '—' },
                    { key: 'photos_count', label: 'Photos', render: (album) => album.photos_count },
                    {
                        key: 'published',
                        label: 'Status',
                        render: (album) => <StatusBadge status={album.published ? 'published' : 'draft'} />,
                    },
                    { key: 'sort_order', label: 'Order', sortable: true, render: (album) => album.sort_order },
                ]}
                actions={(album) => (
                    <>
                        <Link
                            href={`/admin/albums/${album.id}/edit`}
                            className="inline-flex items-center gap-1 text-sm font-semibold text-amber-600 hover:underline"
                        >
                            <PencilSquareIcon className="size-4" />
                            Edit
                        </Link>
                        <button
                            type="button"
                            onClick={() => setDeleting(album)}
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
                heading="Delete album"
                description="The album is deleted. Its photos stay, with no album."
                onConfirm={() =>
                    router.delete(`/admin/albums/${deleting!.id}`, {
                        preserveScroll: true,
                        onFinish: () => setDeleting(null),
                    })
                }
            />
        </AdminLayout>
    );
}
