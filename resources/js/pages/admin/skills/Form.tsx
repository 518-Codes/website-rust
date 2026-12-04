import { NameSlugForm, type NameSlug } from '../../../components/admin/NameSlugResource';

/** Filament's skill edit page has no Delete header action; the table's row action deletes. */
export default function Form({ skill }: { skill: NameSlug | null }) {
    return (
        <NameSlugForm
            resource={{ singular: 'Skill', plural: 'Skills', url: '/admin/skills' }}
            record={skill}
            deletable={false}
        />
    );
}
