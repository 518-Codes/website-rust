import { NameSlugIndex, type NameSlug } from '../../../components/admin/NameSlugResource';
import type { Paginator, TableState } from '../../../types/admin';

type Tag = NameSlug & { meetups_count: number };

export default function Index({ tags, table }: { tags: Paginator<Tag>; table: TableState }) {
    return (
        <NameSlugIndex
            resource={{ singular: 'Tag', plural: 'Tags', url: '/admin/tags' }}
            rows={tags}
            state={table}
            count={{ key: 'meetups_count', label: 'Meetups', sortable: true, value: (tag) => tag.meetups_count }}
        />
    );
}
