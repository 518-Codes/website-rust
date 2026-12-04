import MeetupForm from '../../../components/admin/MeetupForm';
import AdminLayout from '../../../layouts/AdminLayout';
import type { TagOption } from '../../../types/admin';

export default function Create({ tags }: { tags: TagOption[] }) {
    return (
        <AdminLayout
            title="Create Meetup"
            breadcrumbs={[{ label: 'Meetups', href: '/admin/meetups' }, { label: 'Create' }]}
        >
            <MeetupForm meetup={null} tags={tags} />
        </AdminLayout>
    );
}
