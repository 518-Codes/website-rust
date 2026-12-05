import { Link, router } from '@inertiajs/react';
import { ArrowDownIcon, ArrowUpIcon, PencilSquareIcon, StarIcon, TrashIcon } from '@heroicons/react/20/solid';
import { useState } from 'react';
import AlbumForm, { type AlbumFields } from '../../../components/admin/AlbumForm';
import PhotoUpload from '../../../components/admin/PhotoUpload';
import { Button, ConfirmModal, cx, Section } from '../../../components/admin/ui';
import AdminLayout from '../../../layouts/AdminLayout';
import type { MeetupOption } from '../../../types/admin';

type PhotoCard = { id: number; thumbnail_url: string | null; alt: string; published: boolean; is_cover: boolean };

const move = (photo: PhotoCard, direction: 'up' | 'down') =>
    router.post(`/admin/photos/${photo.id}/moves`, { direction }, { preserveScroll: true });

export default function Edit({
    album,
    photos,
    meetups,
}: {
    album: AlbumFields;
    photos: PhotoCard[];
    meetups: MeetupOption[];
}) {
    const [deleting, setDeleting] = useState(false);
    const [deletingPhoto, setDeletingPhoto] = useState<PhotoCard | null>(null);
    const iconButton =
        'flex size-8 items-center justify-center rounded-md text-zinc-500 transition hover:bg-zinc-100 disabled:opacity-30';

    const setCover = (photo: PhotoCard) =>
        router.put(
            `/admin/albums/${album.id}/cover`,
            { photo_id: photo.is_cover ? null : photo.id },
            { preserveScroll: true },
        );

    return (
        <AdminLayout
            title="Edit Album"
            breadcrumbs={[{ label: 'Albums', href: '/admin/albums' }, { label: 'Edit' }]}
            actions={
                <Button color="danger" onClick={() => setDeleting(true)}>
                    Delete
                </Button>
            }
        >
            <AlbumForm key={album.id} album={album} meetups={meetups} />

            <Section heading={`Photos (${photos.length})`}>
                {photos.length === 0 ? (
                    <p className="text-sm text-zinc-500">No photos in this album yet. Upload some below.</p>
                ) : (
                    <>
                        <p className="mb-4 text-sm text-zinc-500">
                            The cover shows on the album's card. Without a chosen cover, the first published photo does.
                        </p>
                        <ul className="grid gap-4 sm:grid-cols-2 lg:grid-cols-3 xl:grid-cols-4">
                            {photos.map((photo, index) => (
                                <li
                                    key={photo.id}
                                    className={cx(
                                        'overflow-hidden rounded-xl bg-white shadow-sm ring-1',
                                        photo.is_cover ? 'ring-2 ring-amber-500' : 'ring-zinc-950/10',
                                    )}
                                >
                                    <div className="relative aspect-4/3 bg-zinc-100">
                                        {photo.thumbnail_url && (
                                            <img
                                                src={photo.thumbnail_url}
                                                alt={photo.alt}
                                                className="size-full object-cover"
                                            />
                                        )}
                                        <div className="absolute start-2 top-2 flex gap-1">
                                            {photo.is_cover && (
                                                <span className="rounded-md bg-amber-400 px-1.5 py-0.5 text-xs font-semibold text-amber-950">
                                                    Cover
                                                </span>
                                            )}
                                            {!photo.published && (
                                                <span className="rounded-md bg-zinc-900/80 px-1.5 py-0.5 text-xs font-semibold text-white">
                                                    Draft
                                                </span>
                                            )}
                                        </div>
                                    </div>
                                    <p className="truncate px-3 pt-2 text-sm text-zinc-700" title={photo.alt}>
                                        {photo.alt}
                                    </p>
                                    <div className="flex items-center gap-0.5 px-2 py-2">
                                        <button
                                            type="button"
                                            aria-label="Move up"
                                            disabled={index === 0}
                                            onClick={() => move(photo, 'up')}
                                            className={iconButton}
                                        >
                                            <ArrowUpIcon className="size-4" />
                                        </button>
                                        <button
                                            type="button"
                                            aria-label="Move down"
                                            disabled={index === photos.length - 1}
                                            onClick={() => move(photo, 'down')}
                                            className={iconButton}
                                        >
                                            <ArrowDownIcon className="size-4" />
                                        </button>
                                        <button
                                            type="button"
                                            aria-label={photo.is_cover ? 'Remove as cover' : 'Use as cover'}
                                            title={photo.is_cover ? 'Remove as cover' : 'Use as cover'}
                                            onClick={() => setCover(photo)}
                                            className={cx(iconButton, photo.is_cover && 'text-amber-500')}
                                        >
                                            <StarIcon className="size-4" />
                                        </button>
                                        <Link
                                            href={`/admin/photos/${photo.id}/edit`}
                                            aria-label="Edit photo"
                                            className={iconButton}
                                        >
                                            <PencilSquareIcon className="size-4" />
                                        </Link>
                                        <button
                                            type="button"
                                            aria-label="Delete photo"
                                            onClick={() => setDeletingPhoto(photo)}
                                            className={cx(iconButton, 'ms-auto text-red-600')}
                                        >
                                            <TrashIcon className="size-4" />
                                        </button>
                                    </div>
                                </li>
                            ))}
                        </ul>
                    </>
                )}
            </Section>

            <Section heading="Upload photos to this album">
                <PhotoUpload albums={[]} meetups={meetups} albumId={album.id} fixedAlbum />
            </Section>

            <ConfirmModal
                open={deleting}
                onClose={() => setDeleting(false)}
                heading="Delete album"
                description="The album is deleted. Its photos stay, with no album."
                onConfirm={() => router.delete(`/admin/albums/${album.id}`)}
            />
            <ConfirmModal
                open={deletingPhoto !== null}
                onClose={() => setDeletingPhoto(null)}
                heading="Delete photo"
                description="The photo and its files are deleted for good."
                onConfirm={() =>
                    router.delete(`/admin/photos/${deletingPhoto!.id}`, {
                        preserveScroll: true,
                        onFinish: () => setDeletingPhoto(null),
                    })
                }
            />
        </AdminLayout>
    );
}
