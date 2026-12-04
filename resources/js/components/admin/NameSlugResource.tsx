// The Tags and Skills resources, which Filament built the same way: a name that fills the slug when
// it loses focus, a unique slug, and a table of name, slug, and how many records use it.
import { Link, router, useForm } from '@inertiajs/react';
import { PencilSquareIcon, TrashIcon } from '@heroicons/react/20/solid';
import { useState } from 'react';
import AdminLayout from '../../layouts/AdminLayout';
import type { Paginator, TableState } from '../../types/admin';
import { slug } from './slug';
import DataTable from './table';
import { Button, buttonClass, ConfirmModal, TextField } from './ui';

export type NameSlug = { id: number; name: string; slug: string };

type Resource = { singular: string; plural: string; url: string };

export function NameSlugIndex<T extends NameSlug>({
    resource,
    rows,
    state,
    count,
}: {
    resource: Resource;
    rows: Paginator<T>;
    state: TableState;
    count: { key: string; label: string; sortable: boolean; value: (row: T) => number };
}) {
    const [deleting, setDeleting] = useState<T | null>(null);

    return (
        <AdminLayout
            title={resource.plural}
            breadcrumbs={[{ label: resource.plural, href: resource.url }, { label: 'List' }]}
            actions={
                <Link href={`${resource.url}/create`} className={buttonClass()}>
                    New {resource.singular.toLowerCase()}
                </Link>
            }
        >
            <DataTable
                rows={rows}
                state={state}
                bulkDeleteUrl={resource.url}
                columns={[
                    { key: 'name', label: 'Name', sortable: true, render: (row) => row.name },
                    { key: 'slug', label: 'Slug', render: (row) => row.slug },
                    { key: count.key, label: count.label, sortable: count.sortable, render: count.value },
                ]}
                actions={(row) => (
                    <>
                        <Link
                            href={`${resource.url}/${row.id}/edit`}
                            className="inline-flex items-center gap-1 text-sm font-semibold text-amber-600 hover:underline"
                        >
                            <PencilSquareIcon className="size-4" />
                            Edit
                        </Link>
                        <button
                            type="button"
                            onClick={() => setDeleting(row)}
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
                heading={`Delete ${resource.singular.toLowerCase()}`}
                onConfirm={() =>
                    router.delete(`${resource.url}/${deleting!.id}`, {
                        preserveScroll: true,
                        onFinish: () => setDeleting(null),
                    })
                }
            />
        </AdminLayout>
    );
}

export function NameSlugForm({
    resource,
    record,
    deletable,
}: {
    resource: Resource;
    record: NameSlug | null;
    deletable: boolean;
}) {
    const form = useForm({ name: record?.name ?? '', slug: record?.slug ?? '', another: false });
    const [deleting, setDeleting] = useState(false);
    const title = record ? `Edit ${resource.singular}` : `Create ${resource.singular}`;

    const submit = (another: boolean) => {
        form.transform((data) => ({ ...data, another }));
        if (record) form.put(`${resource.url}/${record.id}`, { preserveScroll: true });
        else form.post(resource.url, { onSuccess: () => another && form.reset() });
    };

    return (
        <AdminLayout
            title={title}
            breadcrumbs={[{ label: resource.plural, href: resource.url }, { label: record ? 'Edit' : 'Create' }]}
            actions={
                record &&
                deletable && (
                    <Button color="danger" onClick={() => setDeleting(true)}>
                        Delete
                    </Button>
                )
            }
        >
            <form
                className="grid gap-y-6"
                onSubmit={(event) => {
                    event.preventDefault();
                    submit(false);
                }}
            >
                <div className="grid gap-6 md:grid-cols-2">
                    <TextField
                        label="Name"
                        required
                        value={form.data.name}
                        error={form.errors.name}
                        onChange={(value) => form.setData('name', value)}
                        onBlur={() => form.setData('slug', slug(form.data.name))}
                    />
                    <TextField
                        label="Slug"
                        required
                        value={form.data.slug}
                        error={form.errors.slug}
                        onChange={(value) => form.setData('slug', value)}
                    />
                </div>
                <div className="flex flex-wrap gap-3">
                    <Button type="submit" disabled={form.processing}>
                        {record ? 'Save changes' : 'Create'}
                    </Button>
                    {!record && (
                        <Button color="gray" disabled={form.processing} onClick={() => submit(true)}>
                            Create &amp; create another
                        </Button>
                    )}
                    <Link href={resource.url} className={buttonClass('gray')}>
                        Cancel
                    </Link>
                </div>
            </form>
            {record && (
                <ConfirmModal
                    open={deleting}
                    onClose={() => setDeleting(false)}
                    heading={`Delete ${resource.singular.toLowerCase()}`}
                    onConfirm={() => router.delete(`${resource.url}/${record.id}`)}
                />
            )}
        </AdminLayout>
    );
}
