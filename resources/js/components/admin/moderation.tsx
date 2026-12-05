// What the forum moderation pages share: small status badges and the Hide / Delete row actions.
import { router } from '@inertiajs/react';
import { ArrowTopRightOnSquareIcon, EyeIcon, EyeSlashIcon, TrashIcon } from '@heroicons/react/20/solid';
import { type ReactNode, useState } from 'react';
import { ConfirmModal, cx } from './ui';

const badgeColors = {
    gray: 'bg-zinc-50 text-zinc-600 ring-zinc-600/10',
    green: 'bg-green-50 text-green-600 ring-green-600/10',
    amber: 'bg-amber-50 text-amber-700 ring-amber-600/20',
    red: 'bg-red-50 text-red-600 ring-red-600/10',
};

export function Badge({ color = 'gray', children }: { color?: keyof typeof badgeColors; children: ReactNode }) {
    return (
        <span
            className={cx(
                'inline-flex items-center rounded-md px-1.5 py-0.5 text-xs font-medium ring-1 ring-inset',
                badgeColors[color],
            )}
        >
            {children}
        </span>
    );
}

export function ViewLink({ href }: { href: string }) {
    return (
        <a
            href={href}
            target="_blank"
            rel="noreferrer"
            className="inline-flex items-center gap-1 text-sm font-semibold text-zinc-600 hover:underline"
        >
            <ArrowTopRightOnSquareIcon className="size-4" />
            View
        </a>
    );
}

const linkClass = 'inline-flex items-center gap-1 text-sm font-semibold hover:underline';

/** Hide or unhide, and delete with a confirmation, for a post or comment at `url`. */
export function ModerationActions({ url, hidden, noun }: { url: string; hidden: boolean; noun: string }) {
    const [deleting, setDeleting] = useState(false);

    return (
        <>
            <button
                type="button"
                className={cx(linkClass, 'text-amber-600')}
                onClick={() => router.put(url, { hidden: !hidden }, { preserveScroll: true })}
            >
                {hidden ? <EyeIcon className="size-4" /> : <EyeSlashIcon className="size-4" />}
                {hidden ? 'Unhide' : 'Hide'}
            </button>
            <button type="button" className={cx(linkClass, 'text-red-600')} onClick={() => setDeleting(true)}>
                <TrashIcon className="size-4" />
                Delete
            </button>
            <ConfirmModal
                open={deleting}
                onClose={() => setDeleting(false)}
                heading={`Delete ${noun}`}
                description={`This permanently deletes the ${noun} and closes its reports.`}
                onConfirm={() => router.delete(url, { preserveScroll: true, onFinish: () => setDeleting(false) })}
            />
        </>
    );
}
