import { Link, useForm } from '@inertiajs/react';
import { Button, buttonClass, TextField, Toggle } from '../../../components/admin/ui';
import AdminLayout from '../../../layouts/AdminLayout';

type User = {
    id: number;
    name: string;
    email: string;
    username: string | null;
    is_admin: boolean;
    email_verified: boolean;
};

/** Filament's user edit page: name, email, username, and the "Admin access" toggle, plus "Email verified". */
export default function Edit({ user }: { user: User }) {
    const form = useForm({
        name: user.name,
        email: user.email,
        username: user.username ?? '',
        is_admin: user.is_admin,
        email_verified: user.email_verified,
    });

    return (
        <AdminLayout title="Edit User" breadcrumbs={[{ label: 'Users', href: '/admin/users' }, { label: 'Edit' }]}>
            <form
                className="grid gap-y-6"
                onSubmit={(event) => {
                    event.preventDefault();
                    form.transform((data) => ({ ...data, username: data.username || null }));
                    form.put(`/admin/users/${user.id}`, { preserveScroll: true });
                }}
            >
                <div className="grid gap-6 md:grid-cols-2">
                    <TextField
                        label="Name"
                        required
                        value={form.data.name}
                        error={form.errors.name}
                        onChange={(value) => form.setData('name', value)}
                    />
                    <TextField
                        label="Email"
                        type="email"
                        required
                        value={form.data.email}
                        error={form.errors.email}
                        onChange={(value) => form.setData('email', value)}
                    />
                    <TextField
                        label="Username"
                        value={form.data.username}
                        error={form.errors.username}
                        onChange={(value) => form.setData('username', value)}
                    />
                    <div className="flex items-end pb-1.5">
                        <Toggle
                            label="Admin access"
                            checked={form.data.is_admin}
                            onChange={(checked) => form.setData('is_admin', checked)}
                        />
                    </div>
                    <div className="flex items-end pb-1.5">
                        <Toggle
                            label="Email verified"
                            checked={form.data.email_verified}
                            onChange={(checked) => form.setData('email_verified', checked)}
                        />
                    </div>
                </div>
                <div className="flex gap-3">
                    <Button type="submit" disabled={form.processing}>
                        Save changes
                    </Button>
                    <Link href="/admin/users" className={buttonClass('gray')}>
                        Cancel
                    </Link>
                </div>
            </form>
        </AdminLayout>
    );
}
