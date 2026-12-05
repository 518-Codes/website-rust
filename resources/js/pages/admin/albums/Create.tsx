import AlbumForm from '../../../components/admin/AlbumForm';
import AdminLayout from '../../../layouts/AdminLayout';
import type { MeetupOption } from '../../../types/admin';

export default function Create({ meetups }: { meetups: MeetupOption[] }) {
    return (
        <AdminLayout
            title="Create Album"
            breadcrumbs={[{ label: 'Albums', href: '/admin/albums' }, { label: 'Create' }]}
        >
            <AlbumForm album={null} meetups={meetups} />
        </AdminLayout>
    );
}
