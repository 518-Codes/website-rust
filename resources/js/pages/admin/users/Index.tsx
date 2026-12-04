import { Link } from '@inertiajs/react';
import { CheckCircleIcon, PencilSquareIcon, XCircleIcon } from '@heroicons/react/20/solid';
import DataTable from '../../../components/admin/table';
import AdminLayout from '../../../layouts/AdminLayout';
import type { Paginator, TableState } from '../../../types/admin';

type User = { id: number; name: string; email: string; username: string | null; is_admin: boolean };

export default function Index({ users, table }: { users: Paginator<User>; table: TableState }) {
    return (
        <AdminLayout title="Users" breadcrumbs={[{ label: 'Users', href: '/admin/users' }, { label: 'List' }]}>
            <DataTable
                rows={users}
                state={table}
                columns={[
                    { key: 'name', label: 'Name', sortable: true, render: (user) => user.name },
                    { key: 'email', label: 'Email', render: (user) => user.email },
                    { key: 'username', label: 'Username', render: (user) => user.username },
                    {
                        key: 'is_admin',
                        label: 'Admin',
                        render: (user) =>
                            user.is_admin ? (
                                <CheckCircleIcon aria-label="Yes" className="size-6 text-green-500" />
                            ) : (
                                <XCircleIcon aria-label="No" className="size-6 text-red-500" />
                            ),
                    },
                ]}
                actions={(user) => (
                    <Link
                        href={`/admin/users/${user.id}/edit`}
                        className="inline-flex items-center gap-1 text-sm font-semibold text-amber-600 hover:underline"
                    >
                        <PencilSquareIcon className="size-4" />
                        Edit
                    </Link>
                )}
            />
        </AdminLayout>
    );
}
