// Uploads several photos at once: a drop zone, then a row for each file to give it alt text and an
// optional caption, and the album, meetup, date, and visibility the photos share.
import { useForm } from '@inertiajs/react';
import { TrashIcon } from '@heroicons/react/20/solid';
import { type DragEvent, useEffect, useId, useState } from 'react';
import type { AlbumOption, MeetupOption } from '../../types/admin';
import { Button, cx, SelectField, TextField, Toggle } from './ui';

type Row = { key: string; file: File; alt: string; caption: string };

let nextKey = 0;

function Preview({ file }: { file: File }) {
    const [url, setUrl] = useState<string | null>(null);

    useEffect(() => {
        const objectUrl = URL.createObjectURL(file);
        setUrl(objectUrl);
        return () => URL.revokeObjectURL(objectUrl);
    }, [file]);

    return url ? (
        <img src={url} alt="" className="aspect-4/3 w-full rounded-lg object-cover" />
    ) : (
        <div className="aspect-4/3 w-full rounded-lg bg-zinc-100" />
    );
}

export default function PhotoUpload({
    albums,
    meetups,
    albumId,
    fixedAlbum,
}: {
    albums: AlbumOption[];
    meetups: MeetupOption[];
    albumId: number | null;
    /** The album is the page's own, so the form doesn't ask for one. */
    fixedAlbum?: boolean;
}) {
    const form = useForm({
        photos: [] as Row[],
        album_id: albumId === null ? '' : String(albumId),
        meetup_id: '',
        taken_on: '',
        published: true,
    });
    const errors = form.errors as Record<string, string | undefined>;
    const inputId = useId();
    const [dragging, setDragging] = useState(false);

    const add = (files: FileList | File[]) => {
        const images = Array.from(files).filter((file) => file.type.startsWith('image/'));
        form.setData('photos', [
            ...form.data.photos,
            ...images.map((file) => ({ key: `photo-${++nextKey}`, file, alt: '', caption: '' })),
        ]);
    };
    const update = (index: number, changes: Partial<Row>) =>
        form.setData(
            'photos',
            form.data.photos.map((row, other) => (other === index ? { ...row, ...changes } : row)),
        );

    const drop = (event: DragEvent) => {
        event.preventDefault();
        setDragging(false);
        add(event.dataTransfer.files);
    };

    const submit = () => {
        form.transform((data) => ({
            ...data,
            photos: data.photos.map(({ file, alt, caption }) => ({ file, alt, caption })),
        }));
        form.post('/admin/photos', { forceFormData: true, preserveScroll: true, onSuccess: () => form.reset() });
    };

    const count = form.data.photos.length;

    return (
        <form
            className="grid gap-y-6"
            onSubmit={(event) => {
                event.preventDefault();
                submit();
            }}
        >
            <div className="grid gap-y-2">
                <label
                    htmlFor={inputId}
                    onDragOver={(event) => {
                        event.preventDefault();
                        setDragging(true);
                    }}
                    onDragLeave={() => setDragging(false)}
                    onDrop={drop}
                    className={cx(
                        'flex min-h-28 cursor-pointer flex-col items-center justify-center rounded-lg bg-zinc-50 px-4 text-center text-sm text-zinc-500 ring-1 transition',
                        errors.photos ? 'ring-red-600' : dragging ? 'ring-2 ring-amber-500' : 'ring-zinc-950/10',
                    )}
                >
                    <span>
                        Drag &amp; Drop your photos or <span className="font-semibold text-amber-600">Browse</span>
                    </span>
                    <span className="mt-1 text-xs text-zinc-400">
                        JPEG, PNG, GIF, or WebP, up to 12 MB each, 20 at a time
                    </span>
                    <input
                        id={inputId}
                        type="file"
                        accept="image/*"
                        multiple
                        className="sr-only"
                        onChange={(event) => {
                            if (event.target.files) add(event.target.files);
                            event.target.value = '';
                        }}
                    />
                </label>
                {errors.photos && <p className="text-sm text-red-600">{errors.photos}</p>}
            </div>

            {count > 0 && (
                <ul className="grid gap-4">
                    {form.data.photos.map((row, index) => (
                        <li
                            key={row.key}
                            className="grid gap-4 rounded-xl bg-white p-4 shadow-sm ring-1 ring-zinc-950/5 sm:grid-cols-[10rem_1fr_auto]"
                        >
                            <Preview file={row.file} />
                            <div className="grid content-start gap-4">
                                <p className="truncate text-xs text-zinc-500">{row.file.name}</p>
                                {errors[`photos.${index}.file`] && (
                                    <p className="text-sm text-red-600">{errors[`photos.${index}.file`]}</p>
                                )}
                                <TextField
                                    label="Alt text"
                                    required
                                    maxLength={255}
                                    helper="Describe the photo for people who can't see it."
                                    value={row.alt}
                                    error={errors[`photos.${index}.alt`]}
                                    onChange={(alt) => update(index, { alt })}
                                />
                                <TextField
                                    label="Caption (optional)"
                                    maxLength={500}
                                    value={row.caption}
                                    error={errors[`photos.${index}.caption`]}
                                    onChange={(caption) => update(index, { caption })}
                                />
                            </div>
                            <button
                                type="button"
                                aria-label={`Remove ${row.file.name}`}
                                onClick={() =>
                                    form.setData(
                                        'photos',
                                        form.data.photos.filter((_, other) => other !== index),
                                    )
                                }
                                className="flex size-8 items-center justify-center rounded-md text-red-600 transition hover:bg-zinc-50"
                            >
                                <TrashIcon className="size-5" />
                            </button>
                        </li>
                    ))}
                </ul>
            )}

            <div className="grid gap-6 rounded-xl bg-white p-6 shadow-sm ring-1 ring-zinc-950/5 md:grid-cols-2">
                {!fixedAlbum && (
                    <SelectField
                        label="Album"
                        value={form.data.album_id}
                        error={errors.album_id}
                        onChange={(value) => form.setData('album_id', value)}
                    >
                        <option value="">No album</option>
                        {albums.map((album) => (
                            <option key={album.id} value={album.id}>
                                {album.title}
                            </option>
                        ))}
                    </SelectField>
                )}
                <SelectField
                    label="Meetup"
                    value={form.data.meetup_id}
                    error={errors.meetup_id}
                    onChange={(value) => form.setData('meetup_id', value)}
                >
                    <option value="">No meetup</option>
                    {meetups.map((meetup) => (
                        <option key={meetup.id} value={meetup.id}>
                            {meetup.title} ({meetup.date})
                        </option>
                    ))}
                </SelectField>
                <TextField
                    label="Date taken"
                    type="date"
                    value={form.data.taken_on}
                    error={errors.taken_on}
                    onChange={(value) => form.setData('taken_on', value)}
                />
                <div className="flex items-end pb-1.5">
                    <Toggle
                        label="Published"
                        checked={form.data.published}
                        onChange={(published) => form.setData('published', published)}
                    />
                </div>
            </div>

            <div className="flex flex-wrap items-center gap-3">
                <Button type="submit" disabled={form.processing || count === 0}>
                    {count > 1 ? `Upload ${count} photos` : 'Upload photo'}
                </Button>
                {form.progress && (
                    <div
                        role="progressbar"
                        aria-valuenow={form.progress.percentage ?? 0}
                        className="h-2 w-48 overflow-hidden rounded-full bg-zinc-200"
                    >
                        <div className="h-full bg-amber-500" style={{ width: `${form.progress.percentage ?? 0}%` }} />
                    </div>
                )}
            </div>
        </form>
    );
}
