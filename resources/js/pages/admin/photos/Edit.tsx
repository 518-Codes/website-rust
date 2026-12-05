import { Link, router, useForm } from '@inertiajs/react';
import { useId, useState } from 'react';
import {
    Button,
    buttonClass,
    ConfirmModal,
    Field,
    inputClass,
    SelectField,
    Section,
    TextField,
    Toggle,
} from '../../../components/admin/ui';
import AdminLayout from '../../../layouts/AdminLayout';
import type { AlbumOption, MeetupOption } from '../../../types/admin';

type Photo = {
    id: number;
    url: string | null;
    alt: string;
    caption: string | null;
    album_id: number | null;
    meetup_id: number | null;
    taken_on: string | null;
    sort_order: number;
    published: boolean;
};

export default function Edit({
    photo,
    albums,
    meetups,
}: {
    photo: Photo;
    albums: AlbumOption[];
    meetups: MeetupOption[];
}) {
    const form = useForm({
        alt: photo.alt,
        caption: photo.caption ?? '',
        album_id: photo.album_id === null ? '' : String(photo.album_id),
        meetup_id: photo.meetup_id === null ? '' : String(photo.meetup_id),
        taken_on: photo.taken_on ?? '',
        sort_order: photo.sort_order,
        published: photo.published,
    });
    const errors = form.errors as Record<string, string | undefined>;
    const [deleting, setDeleting] = useState(false);
    const captionId = useId();

    return (
        <AdminLayout
            title="Edit Photo"
            breadcrumbs={[{ label: 'Photos', href: '/admin/photos' }, { label: 'Edit' }]}
            actions={
                <Button color="danger" onClick={() => setDeleting(true)}>
                    Delete
                </Button>
            }
        >
            <form
                className="grid gap-y-6"
                onSubmit={(event) => {
                    event.preventDefault();
                    form.put(`/admin/photos/${photo.id}`, { preserveScroll: true });
                }}
            >
                <div className="grid items-start gap-6 lg:grid-cols-[minmax(0,1fr)_minmax(0,2fr)]">
                    <Section heading="Photo">
                        {photo.url ? (
                            <img src={photo.url} alt={photo.alt} className="w-full rounded-lg object-cover" />
                        ) : (
                            <div className="h-40 rounded-lg bg-zinc-100" />
                        )}
                    </Section>
                    <Section heading="Details">
                        <div className="grid gap-6 md:grid-cols-2">
                            <TextField
                                label="Alt text"
                                required
                                maxLength={255}
                                fieldClassName="md:col-span-2"
                                helper="Describe the photo for people who can't see it."
                                value={form.data.alt}
                                error={errors.alt}
                                onChange={(value) => form.setData('alt', value)}
                            />
                            <Field
                                label="Caption (optional)"
                                error={errors.caption}
                                htmlFor={captionId}
                                className="md:col-span-2"
                            >
                                <textarea
                                    id={captionId}
                                    rows={2}
                                    maxLength={500}
                                    value={form.data.caption}
                                    onChange={(event) => form.setData('caption', event.target.value)}
                                    className={inputClass(errors.caption)}
                                />
                            </Field>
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
                            <TextField
                                label="Sort order"
                                type="number"
                                required
                                helper="Lower numbers come first."
                                value={form.data.sort_order}
                                error={errors.sort_order}
                                onChange={(value) => form.setData('sort_order', Number(value))}
                            />
                            <Toggle
                                label="Published"
                                checked={form.data.published}
                                onChange={(published) => form.setData('published', published)}
                            />
                        </div>
                    </Section>
                </div>
                <div className="flex flex-wrap gap-3">
                    <Button type="submit" disabled={form.processing}>
                        Save changes
                    </Button>
                    <Link href="/admin/photos" className={buttonClass('gray')}>
                        Cancel
                    </Link>
                </div>
            </form>
            <ConfirmModal
                open={deleting}
                onClose={() => setDeleting(false)}
                heading="Delete photo"
                description="The photo and its files are deleted for good."
                onConfirm={() => router.delete(`/admin/photos/${photo.id}?then=list`)}
            />
        </AdminLayout>
    );
}
