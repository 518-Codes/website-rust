import { ModerationActions, Badge, ViewLink } from '../../../components/admin/moderation';
import DataTable from '../../../components/admin/table';
import AdminLayout from '../../../layouts/AdminLayout';
import type { Paginator, TableState } from '../../../types/admin';

type Post = {
    id: number;
    title: string;
    url: string;
    author: string;
    status: 'draft' | 'published';
    hidden: boolean;
    comments: number;
    open_reports: number;
    published_at: string | null;
    updated_at: string;
};

/** Every member's posts, to hide or delete. */
export default function Index({ posts, table }: { posts: Paginator<Post>; table: TableState }) {
    return (
        <AdminLayout title="Posts" breadcrumbs={[{ label: 'Posts', href: '/admin/posts' }, { label: 'List' }]}>
            <DataTable
                rows={posts}
                state={table}
                emptyHeading="No posts yet"
                columns={[
                    {
                        key: 'title',
                        label: 'Title',
                        sortable: true,
                        className: 'min-w-48 whitespace-normal',
                        render: (post) => post.title,
                    },
                    { key: 'author', label: 'Author', render: (post) => post.author },
                    {
                        key: 'status',
                        label: 'Status',
                        render: (post) => (
                            <span className="inline-flex gap-1">
                                <Badge color={post.status === 'published' ? 'green' : 'gray'}>{post.status}</Badge>
                                {post.hidden && <Badge color="amber">hidden</Badge>}
                            </span>
                        ),
                    },
                    { key: 'comments', label: 'Comments', render: (post) => post.comments },
                    {
                        key: 'open_reports',
                        label: 'Reports',
                        render: (post) =>
                            post.open_reports > 0 ? <Badge color="red">{post.open_reports} open</Badge> : '—',
                    },
                    {
                        key: 'published_at',
                        label: 'Published',
                        sortable: true,
                        render: (post) => post.published_at ?? '—',
                    },
                ]}
                actions={(post) => (
                    <>
                        {post.status === 'published' && <ViewLink href={post.url} />}
                        <ModerationActions url={`/admin/posts/${post.id}`} hidden={post.hidden} noun="post" />
                    </>
                )}
            />
        </AdminLayout>
    );
}
