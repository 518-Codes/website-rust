import { NameSlugForm, type NameSlug } from '../../../components/admin/NameSlugResource';

export default function Form({ tag }: { tag: NameSlug | null }) {
    return <NameSlugForm resource={{ singular: 'Tag', plural: 'Tags', url: '/admin/tags' }} record={tag} deletable />;
}
