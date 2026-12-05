import PhotoUpload from '../../../components/admin/PhotoUpload';
import AdminLayout from '../../../layouts/AdminLayout';
import type { AlbumOption, MeetupOption } from '../../../types/admin';

export default function Create({
    albums,
    meetups,
    album_id,
}: {
    albums: AlbumOption[];
    meetups: MeetupOption[];
    album_id: number | null;
}) {
    return (
        <AdminLayout
            title="Upload Photos"
            breadcrumbs={[{ label: 'Photos', href: '/admin/photos' }, { label: 'Upload' }]}
        >
            <PhotoUpload albums={albums} meetups={meetups} albumId={album_id} />
        </AdminLayout>
    );
}
