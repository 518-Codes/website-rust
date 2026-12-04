// Filament's `MeetupForm` schema: the Details section, the Schedule repeater, and the Images
// repeater, laid out in Filament's two columns. Create and Edit share it.
import { Link, useForm, useHttp } from '@inertiajs/react';
import { ArrowDownIcon, ArrowUpIcon, ChevronDownIcon, TrashIcon, XMarkIcon } from '@heroicons/react/20/solid';
import { MapPinIcon } from '@heroicons/react/24/outline';
import { type ReactNode, useEffect, useId, useRef, useState } from 'react';
import type { MeetupStatus, TagOption } from '../../types/admin';
import RichEditor from './RichEditor';
import { slug } from './slug';
import { Button, buttonClass, cx, Field, inputClass, Section, TextField } from './ui';

export type ScheduleItemFields = { id: number; time: string; title: string; note: string | null };
export type ImageFields = { id: number; path: string; url: string | null; alt: string | null };

export type MeetupFields = {
    id: number;
    title: string;
    slug: string;
    description: string;
    what_to_expect: string | null;
    location: string;
    latitude: string | null;
    longitude: string | null;
    starts_at: string;
    ends_at: string | null;
    status: MeetupStatus;
    contact_email: string | null;
    tags: number[];
    schedule_items: ScheduleItemFields[];
    images: ImageFields[];
};

type ScheduleRow = { key: string; id: number | null; time: string; title: string; note: string };
type ImageRow = { key: string; id: number | null; url: string | null; file: File | null; alt: string };

let nextKey = 0;
const key = () => `row-${++nextKey}`;

function move<T>(list: T[], from: number, to: number): T[] {
    if (to < 0 || to >= list.length) return list;
    const copy = [...list];
    const [item] = copy.splice(from, 1);
    copy.splice(to, 0, item);
    return copy;
}

const statuses: { value: MeetupStatus; label: string }[] = [
    { value: 'draft', label: 'Draft' },
    { value: 'published', label: 'Published' },
    { value: 'cancelled', label: 'Cancelled' },
];

export default function MeetupForm({ meetup, tags }: { meetup: MeetupFields | null; tags: TagOption[] }) {
    const form = useForm({
        title: meetup?.title ?? '',
        slug: meetup?.slug ?? '',
        description: meetup?.description ?? '',
        what_to_expect: meetup?.what_to_expect ?? '',
        location: meetup?.location ?? '',
        latitude: meetup?.latitude ?? '',
        longitude: meetup?.longitude ?? '',
        starts_at: meetup?.starts_at ?? '',
        ends_at: meetup?.ends_at ?? '',
        status: meetup?.status ?? ('draft' as MeetupStatus),
        contact_email: meetup?.contact_email ?? '',
        tags: meetup?.tags ?? [],
        schedule_items: (meetup?.schedule_items ?? []).map((item): ScheduleRow => ({
            key: key(),
            id: item.id,
            time: item.time,
            title: item.title,
            note: item.note ?? '',
        })),
        images: (meetup?.images ?? []).map((image): ImageRow => ({
            key: key(),
            id: image.id,
            url: image.url,
            file: null,
            alt: image.alt ?? '',
        })),
    });
    const errors = form.errors as Record<string, string | undefined>;
    const geocoder = useHttp<{ location: string }, { lat: string; lng: string } | null>({ location: '' });

    const submit = (another: boolean) => {
        form.transform((data) => ({
            ...data,
            schedule_items: data.schedule_items.map(({ id, time, title, note }) => ({ id, time, title, note })),
            images: data.images.map(({ id, file, alt }) => ({ id, file, alt })),
            another,
        }));
        const options = { forceFormData: true, preserveScroll: true };
        if (meetup) form.put(`/admin/meetups/${meetup.id}`, options);
        else form.post('/admin/meetups', { ...options, onSuccess: () => another && form.reset() });
    };

    const geocode = () => {
        geocoder.transform(() => ({ location: form.data.location }));
        void geocoder.post('/admin/geocode').then((coordinates) => {
            if (coordinates) {
                form.setData((data) => ({ ...data, latitude: coordinates.lat, longitude: coordinates.lng }));
            }
        });
    };

    const setSchedule = (rows: ScheduleRow[]) => form.setData('schedule_items', rows);
    const setImages = (rows: ImageRow[]) => form.setData('images', rows);

    return (
        <form
            className="grid gap-y-6"
            onSubmit={(event) => {
                event.preventDefault();
                submit(false);
            }}
        >
            <div className="grid items-start gap-6 lg:grid-cols-2">
                <div className="grid gap-6">
                    <Section heading="Details">
                        <div className="grid gap-6">
                            <TextField
                                label="Title"
                                required
                                value={form.data.title}
                                error={errors.title}
                                onChange={(value) => form.setData('title', value)}
                                onBlur={() => form.setData('slug', slug(form.data.title))}
                            />
                            <TextField
                                label="Slug"
                                required
                                value={form.data.slug}
                                error={errors.slug}
                                onChange={(value) => form.setData('slug', value)}
                            />
                            <RichEditor
                                label="Description"
                                required
                                value={form.data.description}
                                error={errors.description}
                                helper="Short blurb shown on cards and the event header."
                                onChange={(html) => form.setData('description', html ?? '')}
                            />
                            <RichEditor
                                label="What to expect"
                                value={form.data.what_to_expect}
                                error={errors.what_to_expect}
                                helper='Optional longer body text shown in the "What to expect" section on the detail page.'
                                onChange={(html) => form.setData('what_to_expect', html ?? '')}
                            />
                            <TextField
                                label="Location"
                                required
                                value={form.data.location}
                                error={errors.location}
                                onChange={(value) => form.setData('location', value)}
                            />
                            <div className="grid gap-6 sm:grid-cols-3">
                                <TextField
                                    label="Latitude"
                                    type="number"
                                    step="any"
                                    value={form.data.latitude}
                                    error={errors.latitude}
                                    helper="Blank → auto-geocoded from location on save."
                                    onChange={(value) => form.setData('latitude', value)}
                                />
                                <TextField
                                    label="Longitude"
                                    type="number"
                                    step="any"
                                    value={form.data.longitude}
                                    error={errors.longitude}
                                    onChange={(value) => form.setData('longitude', value)}
                                />
                                <div className="flex items-start pt-0 sm:pt-7">
                                    <Button onClick={geocode} disabled={geocoder.processing} className="w-full">
                                        <MapPinIcon className="size-5" />
                                        Geocode from location
                                    </Button>
                                </div>
                            </div>
                            <div className="grid gap-6 sm:grid-cols-2">
                                <TextField
                                    label="Starts at"
                                    type="datetime-local"
                                    step="1"
                                    required
                                    value={form.data.starts_at}
                                    error={errors.starts_at}
                                    onChange={(value) => form.setData('starts_at', value)}
                                />
                                <TextField
                                    label="Ends at"
                                    type="datetime-local"
                                    step="1"
                                    value={form.data.ends_at}
                                    error={errors.ends_at}
                                    onChange={(value) => form.setData('ends_at', value)}
                                />
                            </div>
                            <Field label="Status" required error={errors.status} htmlFor="status">
                                <select
                                    id="status"
                                    value={form.data.status}
                                    onChange={(event) => form.setData('status', event.target.value as MeetupStatus)}
                                    className={inputClass(errors.status, 'admin-select')}
                                >
                                    {statuses.map((status) => (
                                        <option key={status.value} value={status.value}>
                                            {status.label}
                                        </option>
                                    ))}
                                </select>
                            </Field>
                            <TextField
                                label="Organiser email"
                                type="email"
                                value={form.data.contact_email}
                                error={errors.contact_email}
                                helper="Populated automatically from host submissions."
                                onChange={(value) => form.setData('contact_email', value)}
                            />
                            <TagSelect
                                options={tags}
                                value={form.data.tags}
                                error={errors.tags}
                                onChange={(value) => form.setData('tags', value)}
                            />
                        </div>
                    </Section>

                    <Section heading="Images">
                        <Repeater
                            label="Images"
                            addLabel="Add to images"
                            onAdd={() =>
                                setImages([
                                    ...form.data.images,
                                    { key: key(), id: null, url: null, file: null, alt: '' },
                                ])
                            }
                        >
                            {form.data.images.map((image, index) => (
                                <RepeaterItem
                                    key={image.key}
                                    onUp={
                                        index > 0
                                            ? () => setImages(move(form.data.images, index, index - 1))
                                            : undefined
                                    }
                                    onDown={
                                        index < form.data.images.length - 1
                                            ? () => setImages(move(form.data.images, index, index + 1))
                                            : undefined
                                    }
                                    onDelete={() => setImages(form.data.images.filter((_, other) => other !== index))}
                                >
                                    <div className="grid gap-6 sm:grid-cols-2">
                                        <ImageUpload
                                            image={image}
                                            error={errors[`images.${index}.file`]}
                                            onChange={(file) =>
                                                setImages(
                                                    form.data.images.map((row, other) =>
                                                        other === index ? { ...row, file } : row,
                                                    ),
                                                )
                                            }
                                        />
                                        <TextField
                                            label="Alt text"
                                            value={image.alt}
                                            error={errors[`images.${index}.alt`]}
                                            onChange={(alt) =>
                                                setImages(
                                                    form.data.images.map((row, other) =>
                                                        other === index ? { ...row, alt } : row,
                                                    ),
                                                )
                                            }
                                        />
                                    </div>
                                </RepeaterItem>
                            ))}
                        </Repeater>
                    </Section>
                </div>

                <Section heading="Schedule">
                    <Repeater
                        label="Schedule items"
                        addLabel="Add to schedule items"
                        onAdd={() =>
                            setSchedule([
                                ...form.data.schedule_items,
                                { key: key(), id: null, time: '', title: '', note: '' },
                            ])
                        }
                    >
                        {form.data.schedule_items.map((item, index) => {
                            const update = (changes: Partial<ScheduleRow>) =>
                                setSchedule(
                                    form.data.schedule_items.map((row, other) =>
                                        other === index ? { ...row, ...changes } : row,
                                    ),
                                );
                            return (
                                <RepeaterItem
                                    key={item.key}
                                    onUp={
                                        index > 0
                                            ? () => setSchedule(move(form.data.schedule_items, index, index - 1))
                                            : undefined
                                    }
                                    onDown={
                                        index < form.data.schedule_items.length - 1
                                            ? () => setSchedule(move(form.data.schedule_items, index, index + 1))
                                            : undefined
                                    }
                                    onDelete={() =>
                                        setSchedule(form.data.schedule_items.filter((_, other) => other !== index))
                                    }
                                >
                                    <div className="grid gap-4 sm:grid-cols-6">
                                        <TextField
                                            label="Time"
                                            required
                                            placeholder="7:00 PM"
                                            maxLength={10}
                                            value={item.time}
                                            error={errors[`schedule_items.${index}.time`]}
                                            onChange={(time) => update({ time })}
                                        />
                                        <TextField
                                            label="Title"
                                            required
                                            fieldClassName="sm:col-span-2"
                                            value={item.title}
                                            error={errors[`schedule_items.${index}.title`]}
                                            onChange={(title) => update({ title })}
                                        />
                                        <TextField
                                            label="Note (optional)"
                                            fieldClassName="sm:col-span-3"
                                            value={item.note}
                                            error={errors[`schedule_items.${index}.note`]}
                                            onChange={(note) => update({ note })}
                                        />
                                    </div>
                                </RepeaterItem>
                            );
                        })}
                    </Repeater>
                </Section>
            </div>

            <div className="flex flex-wrap gap-3">
                <Button type="submit" disabled={form.processing}>
                    {meetup ? 'Save changes' : 'Create'}
                </Button>
                {!meetup && (
                    <Button color="gray" disabled={form.processing} onClick={() => submit(true)}>
                        Create &amp; create another
                    </Button>
                )}
                <Link href="/admin/meetups" className={buttonClass('gray')}>
                    Cancel
                </Link>
            </div>
        </form>
    );
}

function Repeater({
    label,
    addLabel,
    onAdd,
    children,
}: {
    label: string;
    addLabel: string;
    onAdd: () => void;
    children: ReactNode[];
}) {
    return (
        <div className="grid gap-y-2">
            <p className="text-sm font-medium text-zinc-950">{label}</p>
            {children.length > 0 && <ul className="grid gap-4">{children}</ul>}
            <div className="flex justify-center">
                <Button color="gray" onClick={onAdd}>
                    {addLabel}
                </Button>
            </div>
        </div>
    );
}

function RepeaterItem({
    onUp,
    onDown,
    onDelete,
    children,
}: {
    onUp?: () => void;
    onDown?: () => void;
    onDelete: () => void;
    children: ReactNode;
}) {
    const iconButton =
        'flex size-7 items-center justify-center rounded-md transition hover:bg-zinc-50 disabled:opacity-30';

    return (
        <li className="rounded-xl bg-white shadow-sm ring-1 ring-zinc-950/5">
            <div className="flex items-center gap-1 border-b border-zinc-100 px-3 py-2">
                <button
                    type="button"
                    aria-label="Move up"
                    disabled={!onUp}
                    onClick={onUp}
                    className={cx(iconButton, 'text-zinc-400')}
                >
                    <ArrowUpIcon className="size-4" />
                </button>
                <button
                    type="button"
                    aria-label="Move down"
                    disabled={!onDown}
                    onClick={onDown}
                    className={cx(iconButton, 'text-zinc-400')}
                >
                    <ArrowDownIcon className="size-4" />
                </button>
                <button
                    type="button"
                    aria-label="Delete"
                    onClick={onDelete}
                    className={cx(iconButton, 'ms-auto text-red-600')}
                >
                    <TrashIcon className="size-4" />
                </button>
            </div>
            <div className="p-4">{children}</div>
        </li>
    );
}

/** Filament's `FileUpload`: a drop zone that previews the stored image or the file picked. */
function ImageUpload({
    image,
    error,
    onChange,
}: {
    image: ImageRow;
    error?: string;
    onChange: (file: File | null) => void;
}) {
    const id = useId();
    const [preview, setPreview] = useState<string | null>(null);
    const [dragging, setDragging] = useState(false);
    const [broken, setBroken] = useState(false);

    useEffect(() => {
        if (!image.file) return setPreview(null);
        const url = URL.createObjectURL(image.file);
        setPreview(url);
        return () => URL.revokeObjectURL(url);
    }, [image.file]);

    const src = preview ?? (broken ? null : image.url);

    return (
        <Field label="Path" required error={error} htmlFor={id}>
            <label
                htmlFor={id}
                onDragOver={(event) => {
                    event.preventDefault();
                    setDragging(true);
                }}
                onDragLeave={() => setDragging(false)}
                onDrop={(event) => {
                    event.preventDefault();
                    setDragging(false);
                    const file = event.dataTransfer.files[0];
                    if (file) onChange(file);
                }}
                className={cx(
                    'relative flex min-h-16 cursor-pointer flex-col items-center justify-center overflow-hidden rounded-lg bg-zinc-50 text-center text-sm text-zinc-500 ring-1 transition',
                    error ? 'ring-red-600' : dragging ? 'ring-2 ring-amber-500' : 'ring-zinc-950/10',
                )}
            >
                {src ? (
                    <img
                        src={src}
                        alt={image.alt}
                        onError={() => setBroken(true)}
                        className="max-h-40 w-full object-cover"
                    />
                ) : (
                    <span className="px-4 py-3">
                        Drag &amp; Drop your files or <span className="font-semibold text-amber-600">Browse</span>
                    </span>
                )}
                <input
                    id={id}
                    type="file"
                    accept="image/*"
                    className="sr-only"
                    onChange={(event) => onChange(event.target.files?.[0] ?? null)}
                />
            </label>
        </Field>
    );
}

/** Filament's preloaded multiple `Select`: the chosen tags as chips and a searchable list. */
function TagSelect({
    options,
    value,
    error,
    onChange,
}: {
    options: TagOption[];
    value: number[];
    error?: string;
    onChange: (value: number[]) => void;
}) {
    const id = useId();
    const [open, setOpen] = useState(false);
    const [search, setSearch] = useState('');
    const container = useRef<HTMLDivElement>(null);

    useEffect(() => {
        if (!open) return;
        const close = (event: MouseEvent) => {
            if (!container.current?.contains(event.target as Node)) setOpen(false);
        };
        document.addEventListener('mousedown', close);
        return () => document.removeEventListener('mousedown', close);
    }, [open]);

    const chosen = options.filter((option) => value.includes(option.id));
    const available = options.filter(
        (option) => !value.includes(option.id) && option.name.toLowerCase().includes(search.toLowerCase()),
    );

    return (
        <Field label="Tags" error={error} htmlFor={id}>
            <div ref={container} className="relative">
                <div
                    className={cx(inputClass(error), 'flex min-h-9 flex-wrap items-center gap-1.5 pe-9')}
                    onClick={() => setOpen(true)}
                >
                    {chosen.map((tag) => (
                        <span
                            key={tag.id}
                            className="inline-flex items-center gap-1 rounded-md bg-amber-50 px-1.5 py-0.5 text-xs font-medium text-amber-600 ring-1 ring-amber-600/10 ring-inset"
                        >
                            {tag.name}
                            <button
                                type="button"
                                aria-label={`Remove ${tag.name}`}
                                onClick={(event) => {
                                    event.stopPropagation();
                                    onChange(value.filter((other) => other !== tag.id));
                                }}
                            >
                                <XMarkIcon className="size-3" />
                            </button>
                        </span>
                    ))}
                    <input
                        id={id}
                        value={search}
                        onChange={(event) => setSearch(event.target.value)}
                        onFocus={() => setOpen(true)}
                        placeholder={chosen.length ? '' : 'Select options'}
                        className="min-w-16 flex-1 border-none bg-transparent p-0 text-sm outline-none placeholder:text-zinc-400"
                    />
                    <ChevronDownIcon className="pointer-events-none absolute end-2.5 top-1/2 size-5 -translate-y-1/2 text-zinc-400" />
                </div>
                {open && (
                    <ul
                        role="listbox"
                        className="absolute z-10 mt-1 max-h-60 w-full overflow-auto rounded-lg bg-white p-1 text-sm shadow-lg ring-1 ring-zinc-950/5"
                    >
                        {available.length === 0 ? (
                            <li className="px-2 py-2 text-zinc-500">No options match your search.</li>
                        ) : (
                            available.map((option) => (
                                <li key={option.id} role="none">
                                    <button
                                        type="button"
                                        role="option"
                                        aria-selected={false}
                                        onClick={() => {
                                            onChange([...value, option.id]);
                                            setSearch('');
                                        }}
                                        className="w-full rounded-md px-2 py-2 text-start hover:bg-zinc-50"
                                    >
                                        {option.name}
                                    </button>
                                </li>
                            ))
                        )}
                    </ul>
                )}
            </div>
        </Field>
    );
}
