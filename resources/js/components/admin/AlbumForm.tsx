// The album's details: its title and slug (which follows the title), description, meetup, order,
// and whether it's on the site. Create and Edit share it.
import { Link, useForm } from '@inertiajs/react';
import { Field, Button, buttonClass, inputClass, SelectField, Section, TextField, Toggle } from './ui';
import { useId } from 'react';
import type { MeetupOption } from '../../types/admin';
import { slug } from './slug';

export type AlbumFields = {
    id: number;
    title: string;
    slug: string;
    description: string | null;
    meetup_id: number | null;
    sort_order: number;
    published: boolean;
};

export default function AlbumForm({ album, meetups }: { album: AlbumFields | null; meetups: MeetupOption[] }) {
    const form = useForm({
        title: album?.title ?? '',
        slug: album?.slug ?? '',
        description: album?.description ?? '',
        meetup_id: album?.meetup_id === null || album === null ? '' : String(album.meetup_id),
        sort_order: album?.sort_order ?? 0,
        published: album?.published ?? false,
    });
    const errors = form.errors as Record<string, string | undefined>;
    const descriptionId = useId();

    const submit = () => {
        if (album) form.put(`/admin/albums/${album.id}`, { preserveScroll: true });
        else form.post('/admin/albums');
    };

    return (
        <form
            className="grid gap-y-6"
            onSubmit={(event) => {
                event.preventDefault();
                submit();
            }}
        >
            <Section heading="Details">
                <div className="grid gap-6 md:grid-cols-2">
                    <TextField
                        label="Title"
                        required
                        maxLength={150}
                        value={form.data.title}
                        error={errors.title}
                        onChange={(value) => form.setData('title', value)}
                        onBlur={() => !album && form.setData('slug', slug(form.data.title))}
                    />
                    <TextField
                        label="Slug"
                        required
                        helper="The album's address: /gallery/slug"
                        value={form.data.slug}
                        error={errors.slug}
                        onChange={(value) => form.setData('slug', value)}
                    />
                    <Field
                        label="Description (optional)"
                        error={errors.description}
                        htmlFor={descriptionId}
                        className="md:col-span-2"
                    >
                        <textarea
                            id={descriptionId}
                            rows={3}
                            value={form.data.description}
                            onChange={(event) => form.setData('description', event.target.value)}
                            className={inputClass(errors.description)}
                        />
                    </Field>
                    <SelectField
                        label="Meetup"
                        value={form.data.meetup_id}
                        error={errors.meetup_id}
                        helper="Shown on the album's card and page, with a link to the event."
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
                        label="Sort order"
                        type="number"
                        required
                        helper="Lower numbers come first; albums with the same number are newest first."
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

            <div className="flex flex-wrap gap-3">
                <Button type="submit" disabled={form.processing}>
                    {album ? 'Save changes' : 'Create'}
                </Button>
                <Link href="/admin/albums" className={buttonClass('gray')}>
                    Cancel
                </Link>
            </div>
        </form>
    );
}
