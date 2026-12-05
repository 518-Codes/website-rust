import { Link, router } from '@inertiajs/react';
import { CheckIcon, EyeSlashIcon, FlagIcon, TrashIcon } from '@heroicons/react/20/solid';
import { useState } from 'react';
import { Badge } from '../../../components/admin/moderation';
import DataTable from '../../../components/admin/table';
import { ConfirmModal, cx } from '../../../components/admin/ui';
import AdminLayout from '../../../layouts/AdminLayout';
import type { Paginator, TableState } from '../../../types/admin';

type Report = {
    id: number;
    kind: 'post' | 'comment';
    reason: string;
    details: string | null;
    reporter: string;
    target: string | null;
    target_url: string | null;
    target_author: string | null;
    target_hidden: boolean;
    created_at: string;
    resolution: 'dismissed' | 'hidden' | 'deleted' | null;
    resolved_at: string | null;
};

type Props = { reports: Paginator<Report>; filter: { status: string }; table: TableState };

type Action = 'dismiss' | 'hide' | 'delete';

const resolutionColors = { dismissed: 'gray', hidden: 'amber', deleted: 'red' } as const;

/** The moderators' queue of reported posts and comments. */
export default function Index({ reports, filter, table }: Props) {
    const resolved = filter.status === 'resolved';
    const [deleting, setDeleting] = useState<Report | null>(null);

    const act = (report: Report, action: Action, onFinish?: () => void) =>
        router.put(`/admin/reports/${report.id}`, { action }, { preserveScroll: true, onFinish });

    const tab = (label: string, status: string | null, active: boolean) => (
        <Link
            href="/admin/reports"
            data={status ? { status } : {}}
            className={cx(
                'rounded-lg px-3 py-2 text-sm font-medium transition',
                active
                    ? 'bg-white text-amber-600 shadow-sm ring-1 ring-zinc-950/5'
                    : 'text-zinc-600 hover:text-zinc-950',
            )}
        >
            {label}
        </Link>
    );

    return (
        <AdminLayout title="Reports" breadcrumbs={[{ label: 'Reports', href: '/admin/reports' }, { label: 'List' }]}>
            <div className="flex gap-1 self-start rounded-xl bg-zinc-100 p-1">
                {tab('Open', null, !resolved)}
                {tab('Resolved', 'resolved', resolved)}
            </div>
            <DataTable
                rows={reports}
                state={table}
                searchable={false}
                emptyHeading={resolved ? 'No resolved reports' : 'Nothing to review'}
                emptyDescription={resolved ? undefined : 'Reports from readers will appear here.'}
                emptyIcon={<FlagIcon className="size-6" />}
                columns={[
                    {
                        key: 'target',
                        label: 'Reported',
                        className: 'max-w-sm whitespace-normal',
                        render: (report) => (
                            <div className="grid gap-1">
                                <span className="inline-flex flex-wrap items-center gap-1">
                                    <Badge>{report.kind}</Badge>
                                    {report.target_hidden && <Badge color="amber">hidden</Badge>}
                                    {report.target_author && (
                                        <span className="text-xs text-zinc-500">by {report.target_author}</span>
                                    )}
                                </span>
                                {report.target && report.target_url ? (
                                    <a
                                        href={report.target_url}
                                        target="_blank"
                                        rel="noreferrer"
                                        className="line-clamp-2 font-medium hover:underline"
                                    >
                                        {report.target}
                                    </a>
                                ) : (
                                    <span className="text-zinc-400 italic">deleted</span>
                                )}
                            </div>
                        ),
                    },
                    {
                        key: 'reason',
                        label: 'Reason',
                        className: 'max-w-xs whitespace-normal',
                        render: (report) => (
                            <div className="grid gap-1">
                                <span className="font-medium">{report.reason}</span>
                                {report.details && <span className="line-clamp-3 text-zinc-500">{report.details}</span>}
                            </div>
                        ),
                    },
                    {
                        key: 'reporter',
                        label: 'Reported by',
                        render: (report) => (
                            <div className="grid">
                                <span>{report.reporter}</span>
                                <span className="text-xs text-zinc-500">{report.created_at}</span>
                            </div>
                        ),
                    },
                    ...(resolved
                        ? [
                              {
                                  key: 'resolution',
                                  label: 'Outcome',
                                  render: (report: Report) =>
                                      report.resolution && (
                                          <div className="grid gap-1">
                                              <Badge color={resolutionColors[report.resolution]}>
                                                  {report.resolution}
                                              </Badge>
                                              <span className="text-xs text-zinc-500">{report.resolved_at}</span>
                                          </div>
                                      ),
                              },
                          ]
                        : []),
                ]}
                actions={
                    resolved
                        ? undefined
                        : (report) =>
                              report.target !== null && (
                                  <>
                                      <button
                                          type="button"
                                          onClick={() => act(report, 'dismiss')}
                                          className="inline-flex items-center gap-1 text-sm font-semibold text-zinc-600 hover:underline"
                                      >
                                          <CheckIcon className="size-4" />
                                          Dismiss
                                      </button>
                                      {!report.target_hidden && (
                                          <button
                                              type="button"
                                              onClick={() => act(report, 'hide')}
                                              className="inline-flex items-center gap-1 text-sm font-semibold text-amber-600 hover:underline"
                                          >
                                              <EyeSlashIcon className="size-4" />
                                              Hide
                                          </button>
                                      )}
                                      <button
                                          type="button"
                                          onClick={() => setDeleting(report)}
                                          className="inline-flex items-center gap-1 text-sm font-semibold text-red-600 hover:underline"
                                      >
                                          <TrashIcon className="size-4" />
                                          Delete
                                      </button>
                                  </>
                              )
                }
            />

            <ConfirmModal
                open={deleting !== null}
                onClose={() => setDeleting(null)}
                heading={`Delete ${deleting?.kind ?? 'post'}`}
                description={`This permanently deletes the ${deleting?.kind ?? 'post'} and closes every report on it.`}
                onConfirm={() => act(deleting!, 'delete', () => setDeleting(null))}
            />
        </AdminLayout>
    );
}
