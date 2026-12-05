// Uploads several photos at once. The browser shrinks each photo and strips its metadata (see
// ../uploads.ts), sends it and its thumbnail straight to the bucket with a progress bar, and then
// saves the photos with the keys it was given. The form also takes the album, meetup, date, and
// visibility the photos share, and each photo's alt text and caption.
import { useForm } from '@inertiajs/react';
import { TrashIcon } from '@heroicons/react/20/solid';
import { type DragEvent, useEffect, useId, useRef, useState } from 'react';
import type { AlbumOption, MeetupOption } from '../../types/admin';
import {
    prepareImage,
    postJson,
    putFile,
    SUPPORTED_FORMATS,
    type PreparedImage,
    type UploadTarget,
    unreadableMessage,
} from '../uploads';
import { Button, cx, SelectField, TextField, Toggle } from './ui';

const MAX_PHOTOS = 20;
const CONCURRENT_UPLOADS = 3;

type Uploaded = { path: string; thumbnail_path: string };

type Row = {
    key: string;
    file: File;
    alt: string;
    caption: string;
    status: 'preparing' | 'ready' | 'error';
    error: string | null;
    prepared: PreparedImage | null;
    previewUrl: string | null;
    /** Where the files went, once they're in the bucket. */
    uploaded: Uploaded | null;
    /** How much of the files is in the bucket, from 0 to 1. */
    progress: number;
};

type Targets = { photo: UploadTarget; thumbnail: UploadTarget };

let nextKey = 0;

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
        album_id: albumId === null ? '' : String(albumId),
        meetup_id: '',
        taken_on: '',
        published: true,
    });
    const errors = form.errors as Record<string, string | undefined>;
    const inputId = useId();
    const [rows, setRows] = useState<Row[]>([]);
    const [dragging, setDragging] = useState(false);
    const [uploading, setUploading] = useState(false);
    const [notice, setNotice] = useState<string | null>(null);
    const queue = useRef<Promise<void>>(Promise.resolve());
    const previews = useRef(new Set<string>());

    useEffect(() => {
        const urls = previews.current;
        return () => urls.forEach((url) => URL.revokeObjectURL(url));
    }, []);

    const change = (key: string, changes: Partial<Row>) =>
        setRows((current) => current.map((row) => (row.key === key ? { ...row, ...changes } : row)));

    /** Shrinks one file, one at a time, since each is decoded whole in memory. */
    const prepare = (key: string, file: File) => {
        queue.current = queue.current.then(async () => {
            try {
                const prepared = await prepareImage(file, { maxWidth: 2400, thumbnailWidth: 640 });
                const previewUrl = URL.createObjectURL(prepared.thumbnail ?? prepared.blob);
                previews.current.add(previewUrl);
                change(key, { status: 'ready', prepared, previewUrl });
            } catch (error) {
                change(key, {
                    status: 'error',
                    error: error instanceof Error ? error.message : unreadableMessage(file),
                });
            }
        });
    };

    const add = (files: FileList | File[]) => {
        const room = MAX_PHOTOS - rows.length;
        const chosen = Array.from(files);
        setNotice(
            chosen.length > room ? `You can upload ${MAX_PHOTOS} photos at a time, so the rest were left out.` : null,
        );

        const added = chosen.slice(0, Math.max(0, room)).map((file): Row => ({
            key: `photo-${++nextKey}`,
            file,
            alt: '',
            caption: '',
            status: 'preparing',
            error: null,
            prepared: null,
            previewUrl: null,
            uploaded: null,
            progress: 0,
        }));
        setRows((current) => [...current, ...added]);
        added.forEach((row) => prepare(row.key, row.file));
    };

    const drop = (event: DragEvent) => {
        event.preventDefault();
        setDragging(false);
        add(event.dataTransfer.files);
    };

    const remove = (key: string) => setRows((current) => current.filter((row) => row.key !== key));

    const uploadRow = async (row: Row, targets: Targets): Promise<Uploaded | null> => {
        const prepared = row.prepared!;
        const total = prepared.blob.size + prepared.thumbnail!.size;
        const sent = [0, 0];
        const report = () => change(row.key, { progress: Math.min(1, (sent[0] + sent[1]) / total) });
        try {
            await Promise.all([
                putFile(targets.photo, prepared.blob, (loaded) => {
                    sent[0] = loaded;
                    report();
                }),
                putFile(targets.thumbnail, prepared.thumbnail!, (loaded) => {
                    sent[1] = loaded;
                    report();
                }),
            ]);
        } catch (error) {
            change(row.key, { error: error instanceof Error ? error.message : 'The upload failed.', progress: 0 });
            return null;
        }
        const uploaded = { path: targets.photo.path, thumbnail_path: targets.thumbnail.path };
        change(row.key, { uploaded, progress: 1, error: null });

        return uploaded;
    };

    /** Runs the uploads a few at a time. */
    const uploadAll = async (pending: Row[], targets: Targets[]) => {
        const results = new Map<string, Uploaded | null>();
        let next = 0;
        const worker = async () => {
            while (next < pending.length) {
                const index = next++;
                results.set(pending[index].key, await uploadRow(pending[index], targets[index]));
            }
        };
        await Promise.all(Array.from({ length: Math.min(CONCURRENT_UPLOADS, pending.length) }, worker));

        return results;
    };

    const submit = async () => {
        setUploading(true);
        setNotice(null);

        const pending = rows.filter((row) => row.uploaded === null);
        const results = new Map<string, Uploaded | null>();
        if (pending.length > 0) {
            try {
                const { uploads } = await postJson<{ uploads: Targets[] }>('/admin/photos/uploads', {
                    count: pending.length,
                });
                setRows((current) =>
                    current.map((row) => (pending.some((p) => p.key === row.key) ? { ...row, progress: 0 } : row)),
                );
                for (const [key, uploaded] of await uploadAll(pending, uploads)) results.set(key, uploaded);
            } catch (error) {
                setNotice(error instanceof Error ? error.message : 'The upload failed.');
                setUploading(false);
                return;
            }
        }

        const photos = rows.map((row) => ({ row, uploaded: row.uploaded ?? results.get(row.key) ?? null }));
        if (photos.some((photo) => photo.uploaded === null)) {
            setNotice("Some photos didn't upload. Check them below and try again.");
            setUploading(false);
            return;
        }

        form.transform((data) => ({
            ...data,
            photos: photos.map(({ row, uploaded }) => ({
                ...uploaded,
                width: row.prepared!.width,
                height: row.prepared!.height,
                alt: row.alt,
                caption: row.caption,
            })),
        }));
        form.post('/admin/photos', {
            preserveScroll: true,
            onSuccess: () => setRows([]),
            onError: (problems) => {
                // A photo the app turned down needs to be sent again; the others are already there.
                const rejected = Object.keys(problems)
                    .map((field) => /^photos\.(\d+)\.path$/.exec(field)?.[1])
                    .filter((index): index is string => index !== undefined)
                    .map(Number);
                setRows((current) =>
                    current.map((row, index) =>
                        rejected.includes(index)
                            ? { ...row, uploaded: null, progress: 0, error: problems[`photos.${index}.path`] }
                            : row,
                    ),
                );
            },
            onFinish: () => setUploading(false),
        });
    };

    const count = rows.length;
    const usable = rows.filter((row) => row.status !== 'error').length;
    const ready = count > 0 && rows.every((row) => row.status === 'ready');
    const average = count === 0 ? 0 : rows.reduce((total, row) => total + row.progress, 0) / count;

    return (
        <form
            className="grid gap-y-6"
            onSubmit={(event) => {
                event.preventDefault();
                void submit();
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
                        {SUPPORTED_FORMATS}, {MAX_PHOTOS} at a time. Photos are shrunk and stripped of location data in
                        your browser before they upload.
                    </span>
                    <input
                        id={inputId}
                        type="file"
                        accept="image/*,.heic,.heif"
                        multiple
                        disabled={uploading}
                        className="sr-only"
                        onChange={(event) => {
                            if (event.target.files) add(event.target.files);
                            event.target.value = '';
                        }}
                    />
                </label>
                {errors.photos && <p className="text-sm text-red-600">{errors.photos}</p>}
                {notice && (
                    <p role="alert" className="text-sm text-red-600">
                        {notice}
                    </p>
                )}
            </div>

            {count > 0 && (
                <ul className="grid gap-4">
                    {rows.map((row, index) => {
                        const problem = row.error ?? errors[`photos.${index}.path`];
                        return (
                            <li
                                key={row.key}
                                className="grid gap-4 rounded-xl bg-white p-4 shadow-sm ring-1 ring-zinc-950/5 sm:grid-cols-[10rem_1fr_auto]"
                            >
                                {row.previewUrl ? (
                                    <img
                                        src={row.previewUrl}
                                        alt=""
                                        className="aspect-4/3 w-full rounded-lg object-cover"
                                    />
                                ) : (
                                    <div className="flex aspect-4/3 w-full items-center justify-center rounded-lg bg-zinc-100 text-xs text-zinc-400">
                                        {row.status === 'preparing' ? 'Preparing…' : 'No preview'}
                                    </div>
                                )}
                                <div className="grid content-start gap-4">
                                    <p className="truncate text-xs text-zinc-500">{row.file.name}</p>
                                    {problem && (
                                        <p role="alert" className="text-sm text-red-600">
                                            {problem}
                                        </p>
                                    )}
                                    {row.status !== 'error' && (
                                        <>
                                            <TextField
                                                label="Alt text"
                                                required
                                                maxLength={255}
                                                helper="Describe the photo for people who can't see it."
                                                value={row.alt}
                                                error={errors[`photos.${index}.alt`]}
                                                onChange={(alt) => change(row.key, { alt })}
                                            />
                                            <TextField
                                                label="Caption (optional)"
                                                maxLength={500}
                                                value={row.caption}
                                                error={errors[`photos.${index}.caption`]}
                                                onChange={(caption) => change(row.key, { caption })}
                                            />
                                        </>
                                    )}
                                    {(uploading || row.uploaded !== null) && row.status === 'ready' && (
                                        <div className="grid gap-1">
                                            <div
                                                role="progressbar"
                                                aria-label={`Uploading ${row.file.name}`}
                                                aria-valuemin={0}
                                                aria-valuemax={100}
                                                aria-valuenow={Math.round(row.progress * 100)}
                                                className="h-2 overflow-hidden rounded-full bg-zinc-200"
                                            >
                                                <div
                                                    className={cx(
                                                        'h-full transition-[width]',
                                                        row.progress >= 1 ? 'bg-green-500' : 'bg-amber-500',
                                                    )}
                                                    style={{ width: `${Math.round(row.progress * 100)}%` }}
                                                />
                                            </div>
                                            <p className="text-xs text-zinc-500">
                                                {row.progress >= 1 ? 'Uploaded' : `${Math.round(row.progress * 100)}%`}
                                            </p>
                                        </div>
                                    )}
                                </div>
                                <button
                                    type="button"
                                    aria-label={`Remove ${row.file.name}`}
                                    disabled={uploading}
                                    onClick={() => remove(row.key)}
                                    className="flex size-8 items-center justify-center rounded-md text-red-600 transition hover:bg-zinc-50 disabled:opacity-40"
                                >
                                    <TrashIcon className="size-5" />
                                </button>
                            </li>
                        );
                    })}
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
                <Button type="submit" disabled={uploading || form.processing || !ready}>
                    {uploading ? 'Uploading…' : usable > 1 ? `Upload ${usable} photos` : 'Upload photo'}
                </Button>
                {uploading && (
                    <p className="text-sm text-zinc-500" aria-live="polite">
                        {Math.round(average * 100)}% of {count} {count === 1 ? 'photo' : 'photos'}
                    </p>
                )}
                {!uploading && rows.some((row) => row.status === 'error') && (
                    <p className="text-sm text-zinc-500">Remove the photos that can't be opened to continue.</p>
                )}
            </div>
        </form>
    );
}
