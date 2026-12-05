import { ModerationActions, Badge, ViewLink } from '../../../components/admin/moderation';
import DataTable from '../../../components/admin/table';
import AdminLayout from '../../../layouts/AdminLayout';
import type { Paginator, TableState } from '../../../types/admin';

type Comment = {
    id: number;
    body: string;
    post: string;
    url: string;
    author: string;
    is_reply: boolean;
    hidden: boolean;
    deleted: boolean;
    open_reports: number;
    created_at: string;
};

/** Every comment on the forum, to hide or delete. */
export default function Index({ comments, table }: { comments: Paginator<Comment>; table: TableState }) {
    return (
        <AdminLayout title="Comments" breadcrumbs={[{ label: 'Comments', href: '/admin/comments' }, { label: 'List' }]}>
            <DataTable
                rows={comments}
                state={table}
                emptyHeading="No comments yet"
                columns={[
                    {
                        key: 'body',
                        label: 'Comment',
                        className: 'max-w-md whitespace-normal',
                        render: (comment) => (
                            <span className={comment.deleted ? 'text-zinc-400 italic' : 'line-clamp-2'}>
                                {comment.body}
                            </span>
                        ),
                    },
                    { key: 'author', label: 'Author', render: (comment) => comment.author },
                    {
                        key: 'post',
                        label: 'On',
                        className: 'max-w-48 truncate',
                        render: (comment) => (
                            <span title={comment.post}>
                                {comment.is_reply && <span className="text-zinc-500">Reply · </span>}
                                {comment.post}
                            </span>
                        ),
                    },
                    {
                        key: 'open_reports',
                        label: 'Status',
                        render: (comment) => (
                            <span className="inline-flex gap-1">
                                {comment.hidden && <Badge color="amber">hidden</Badge>}
                                {comment.open_reports > 0 && <Badge color="red">{comment.open_reports} open</Badge>}
                                {!comment.hidden && comment.open_reports === 0 && '—'}
                            </span>
                        ),
                    },
                    { key: 'created_at', label: 'Posted', sortable: true, render: (comment) => comment.created_at },
                ]}
                actions={(comment) => (
                    <>
                        <ViewLink href={comment.url} />
                        {!comment.deleted && (
                            <ModerationActions
                                url={`/admin/comments/${comment.id}`}
                                hidden={comment.hidden}
                                noun="comment"
                            />
                        )}
                    </>
                )}
            />
        </AdminLayout>
    );
}
