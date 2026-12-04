import { NameSlugIndex, type NameSlug } from '../../../components/admin/NameSlugResource';
import type { Paginator, TableState } from '../../../types/admin';

type Skill = NameSlug & { users_count: number };

export default function Index({ skills, table }: { skills: Paginator<Skill>; table: TableState }) {
    return (
        <NameSlugIndex
            resource={{ singular: 'Skill', plural: 'Skills', url: '/admin/skills' }}
            rows={skills}
            state={table}
            count={{ key: 'users_count', label: 'Users', sortable: false, value: (skill) => skill.users_count }}
        />
    );
}
