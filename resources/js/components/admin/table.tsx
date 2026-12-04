// Filament's table: a search box, sortable column headers, row checkboxes with the "Delete selected"
// bulk action, row actions, and the footer with the result count, page size, and pagination. The
// search, sort, page size, and page live in the query string, so the server does the work.
import { Link, router } from '@inertiajs/react';
import {
    ChevronDownIcon,
    ChevronLeftIcon,
    ChevronRightIcon,
    ChevronUpIcon,
    MagnifyingGlassIcon,
} from '@heroicons/react/20/solid';
import { type ReactNode, useEffect, useRef, useState } from 'react';
import type { Paginator, TableState } from '../../types/admin';
import { Button, ConfirmModal, cx } from './ui';

export type Column<T> = {
    key: string;
    label: string;
    sortable?: boolean;
    render: (row: T) => ReactNode;
    className?: string;
};

type Props<T extends { id: number }> = {
    rows: Paginator<T>;
    columns: Column<T>[];
    state: TableState;
    /** Query-string names, for a second table on the same page (the RSVPs relation manager). */
    params?: { search: string; sort: string; perPage: string; page: string };
    /** Where "Delete selected" sends a `DELETE` with the ticked `ids`. */
    bulkDeleteUrl?: string;
    rowUrl?: (row: T) => string;
    actions?: (row: T) => ReactNode;
    heading?: ReactNode;
    emptyHeading?: string;
    emptyDescription?: string;
    emptyIcon?: ReactNode;
    searchable?: boolean;
    // A widget's table: Filament's simple pagination, with no result count or page numbers.
    simple?: boolean;
};

const defaultParams = { search: 'search', sort: 'sort', perPage: 'per_page', page: 'page' };

export default function DataTable<T extends { id: number }>({
    rows,
    columns,
    state,
    params = defaultParams,
    bulkDeleteUrl,
    rowUrl,
    actions,
    heading,
    emptyHeading = 'No records found',
    emptyDescription,
    emptyIcon,
    searchable = true,
    simple,
}: Props<T>) {
    const [search, setSearch] = useState(state.search);
    const [selected, setSelected] = useState<number[]>([]);
    const [confirming, setConfirming] = useState(false);
    const firstRender = useRef(true);

    const visit = (changes: Record<string, string | number | null>) => {
        const query = Object.fromEntries(new URLSearchParams(window.location.search));
        for (const [key, value] of Object.entries({ ...changes, [params.page]: null })) {
            if (value === null || value === '') delete query[key];
            else query[key] = String(value);
        }
        router.get(window.location.pathname, query, { preserveState: true, preserveScroll: true, replace: true });
    };

    useEffect(() => {
        if (firstRender.current) {
            firstRender.current = false;
            return;
        }
        const timer = window.setTimeout(() => visit({ [params.search]: search }), 500);
        return () => window.clearTimeout(timer);
        // eslint-disable-next-line react-hooks/exhaustive-deps
    }, [search]);

    useEffect(() => setSelected([]), [rows]);

    const [sortColumn, sortDirection] = (state.sort ?? '').split(':');
    const sortBy = (column: string) => {
        if (sortColumn !== column) return visit({ [params.sort]: `${column}:asc` });
        if (sortDirection === 'asc') return visit({ [params.sort]: `${column}:desc` });
        visit({ [params.sort]: null });
    };

    const ids = rows.data.map((row) => row.id);
    const allSelected = ids.length > 0 && ids.every((id) => selected.includes(id));
    const toggle = (id: number) =>
        setSelected(selected.includes(id) ? selected.filter((other) => other !== id) : [...selected, id]);

    const deleteSelected = () =>
        router.delete(bulkDeleteUrl!, {
            data: { ids: selected },
            preserveScroll: true,
            onFinish: () => setConfirming(false),
        });

    return (
        <div className="relative overflow-hidden rounded-xl bg-white shadow-sm ring-1 ring-zinc-950/5">
            {heading && (
                <div className="border-b border-zinc-200 px-6 py-4">
                    <h2 className="text-base font-semibold">{heading}</h2>
                </div>
            )}
            {(searchable || (bulkDeleteUrl && selected.length > 0)) && (
                <div className="flex flex-wrap items-center justify-between gap-3 border-b border-zinc-200 px-4 py-3 sm:px-6">
                    <div>
                        {bulkDeleteUrl && selected.length > 0 && (
                            <Button color="gray" className="text-red-600" onClick={() => setConfirming(true)}>
                                Delete selected
                            </Button>
                        )}
                    </div>
                    {searchable && (
                        <label className="relative block w-full sm:max-w-xs">
                            <span className="sr-only">Search</span>
                            <MagnifyingGlassIcon className="pointer-events-none absolute start-3 top-1/2 size-5 -translate-y-1/2 text-zinc-400" />
                            <input
                                type="search"
                                placeholder="Search"
                                value={search}
                                onChange={(event) => setSearch(event.target.value)}
                                className="block w-full rounded-lg border-none py-1.5 ps-10 pe-3 text-sm shadow-sm ring-1 ring-zinc-950/10 outline-none placeholder:text-zinc-400 focus:ring-2 focus:ring-amber-500"
                            />
                        </label>
                    )}
                </div>
            )}

            {bulkDeleteUrl && selected.length > 0 && (
                <div className="flex items-center gap-3 bg-zinc-50 px-4 py-2 text-sm text-zinc-700 sm:px-6">
                    {selected.length} {selected.length === 1 ? 'record' : 'records'} selected
                    <button type="button" className="font-medium text-amber-600" onClick={() => setSelected(ids)}>
                        Select all {ids.length}
                    </button>
                    <button type="button" className="font-medium text-red-600" onClick={() => setSelected([])}>
                        Deselect all
                    </button>
                </div>
            )}

            {rows.data.length === 0 ? (
                <div className="flex flex-col items-center px-6 py-12 text-center">
                    <div className="mb-4 rounded-full bg-zinc-100 p-3 text-zinc-500">
                        {emptyIcon ?? <span className="block size-6 text-xl leading-6">×</span>}
                    </div>
                    <h3 className="text-base font-semibold">{emptyHeading}</h3>
                    {emptyDescription && <p className="mt-1 text-sm text-zinc-500">{emptyDescription}</p>}
                </div>
            ) : (
                <div className="relative overflow-x-auto">
                    <table className="w-full table-auto divide-y divide-zinc-200 text-start">
                        <thead className="bg-zinc-50">
                            <tr>
                                {bulkDeleteUrl && (
                                    <th className="w-1 px-3 py-3.5 ps-4 sm:ps-6">
                                        <input
                                            type="checkbox"
                                            aria-label="Select all"
                                            checked={allSelected}
                                            onChange={() => setSelected(allSelected ? [] : ids)}
                                            className="size-4 rounded border-zinc-300 accent-amber-500"
                                        />
                                    </th>
                                )}
                                {columns.map((column) => (
                                    <th
                                        key={column.key}
                                        className="px-3 py-3.5 text-start text-sm font-semibold whitespace-nowrap text-zinc-950 first:ps-4 sm:first:ps-6"
                                    >
                                        {column.sortable ? (
                                            <button
                                                type="button"
                                                onClick={() => sortBy(column.key)}
                                                className="group inline-flex items-center gap-x-1"
                                            >
                                                {column.label}
                                                {sortColumn === column.key && sortDirection === 'desc' ? (
                                                    <ChevronUpIcon className="size-5 text-zinc-950" />
                                                ) : (
                                                    <ChevronDownIcon
                                                        className={cx(
                                                            'size-5',
                                                            sortColumn === column.key
                                                                ? 'text-zinc-950'
                                                                : 'text-zinc-400 group-hover:text-zinc-500',
                                                        )}
                                                    />
                                                )}
                                            </button>
                                        ) : (
                                            column.label
                                        )}
                                    </th>
                                ))}
                                {actions && (
                                    <th className="w-1 px-3 py-3.5 pe-4 sm:pe-6">
                                        <span className="sr-only">Actions</span>
                                    </th>
                                )}
                            </tr>
                        </thead>
                        <tbody className="divide-y divide-zinc-200 whitespace-nowrap">
                            {rows.data.map((row) => (
                                <tr
                                    key={row.id}
                                    className={cx(
                                        'transition',
                                        selected.includes(row.id) && 'bg-zinc-50',
                                        rowUrl && 'hover:bg-zinc-50',
                                    )}
                                >
                                    {bulkDeleteUrl && (
                                        <td className="w-1 px-3 py-4 ps-4 sm:ps-6">
                                            <input
                                                type="checkbox"
                                                aria-label={`Select row ${row.id}`}
                                                checked={selected.includes(row.id)}
                                                onChange={() => toggle(row.id)}
                                                className="size-4 rounded border-zinc-300 accent-amber-500"
                                            />
                                        </td>
                                    )}
                                    {columns.map((column) => (
                                        <td
                                            key={column.key}
                                            className={cx(
                                                'px-3 py-4 text-sm text-zinc-950 first:ps-4 sm:first:ps-6',
                                                column.className,
                                            )}
                                        >
                                            {rowUrl ? (
                                                <Link href={rowUrl(row)} className="block">
                                                    {column.render(row)}
                                                </Link>
                                            ) : (
                                                column.render(row)
                                            )}
                                        </td>
                                    ))}
                                    {actions && (
                                        <td className="w-1 px-3 py-4 pe-4 sm:pe-6">
                                            <div className="flex items-center justify-end gap-3">{actions(row)}</div>
                                        </td>
                                    )}
                                </tr>
                            ))}
                        </tbody>
                    </table>
                </div>
            )}

            <Pagination
                rows={rows}
                state={state}
                params={params}
                simple={simple}
                onPerPage={(size) => visit({ [params.perPage]: size })}
            />

            {bulkDeleteUrl && (
                <ConfirmModal
                    open={confirming}
                    onClose={() => setConfirming(false)}
                    onConfirm={deleteSelected}
                    heading="Delete selected"
                />
            )}
        </div>
    );
}

function Pagination<T>({
    rows,
    state,
    params,
    simple,
    onPerPage,
}: {
    rows: Paginator<T>;
    state: TableState;
    params: { page: string };
    simple?: boolean;
    onPerPage: (size: number) => void;
}) {
    const pages = simple ? [] : rows.links.slice(1, -1);

    return (
        <nav className="grid grid-cols-[1fr_auto_1fr] items-center gap-x-3 border-t border-zinc-200 px-4 py-3 sm:px-6">
            <p className="hidden text-sm text-zinc-700 sm:block">
                {!simple && rows.total > 0 && `Showing ${rows.from} to ${rows.to} of ${rows.total} results`}
            </p>
            <div className="col-start-2 flex rounded-lg text-sm shadow-sm ring-1 ring-zinc-950/10">
                <label
                    htmlFor={`per-page-${params.page}`}
                    className="hidden border-e border-zinc-200 px-3 py-1.5 text-zinc-500 sm:block"
                >
                    Per page
                </label>
                <select
                    id={`per-page-${params.page}`}
                    value={rows.per_page || state.per_page}
                    onChange={(event) => onPerPage(Number(event.target.value))}
                    className="admin-select rounded-lg border-none bg-transparent py-1.5 ps-3 text-sm outline-none"
                >
                    {[5, 10, 25, 50].map((size) => (
                        <option key={size} value={size}>
                            {size}
                        </option>
                    ))}
                </select>
            </div>
            {rows.last_page > 1 && (
                <div className="col-start-3 justify-self-end">
                    <div className="hidden rounded-lg shadow-sm ring-1 ring-zinc-950/10 sm:flex">
                        {rows.prev_page_url && (
                            <PageLink href={rows.prev_page_url} label="Previous">
                                <ChevronLeftIcon className="size-5" />
                            </PageLink>
                        )}
                        {pages.map((link, index) => (
                            <PageLink
                                key={index}
                                href={link.url}
                                active={link.active}
                                label={`Go to page ${link.label}`}
                            >
                                {link.label}
                            </PageLink>
                        ))}
                        {rows.next_page_url && (
                            <PageLink href={rows.next_page_url} label="Next">
                                <ChevronRightIcon className="size-5" />
                            </PageLink>
                        )}
                    </div>
                    <div className="sm:hidden">
                        {rows.next_page_url ? (
                            <Link
                                href={rows.next_page_url}
                                preserveScroll
                                className="rounded-lg px-3 py-2 text-sm font-semibold shadow-sm ring-1 ring-zinc-950/10"
                            >
                                Next
                            </Link>
                        ) : (
                            rows.prev_page_url && (
                                <Link
                                    href={rows.prev_page_url}
                                    preserveScroll
                                    className="rounded-lg px-3 py-2 text-sm font-semibold shadow-sm ring-1 ring-zinc-950/10"
                                >
                                    Previous
                                </Link>
                            )
                        )}
                    </div>
                </div>
            )}
        </nav>
    );
}

function PageLink({
    href,
    active,
    label,
    children,
}: {
    href: string | null;
    active?: boolean;
    label: string;
    children: ReactNode;
}) {
    const className = cx(
        'flex min-w-9 items-center justify-center border-e border-zinc-200 px-3 py-2 text-sm font-semibold last:border-e-0',
        active ? 'text-amber-600' : 'text-zinc-700 hover:bg-zinc-50',
    );
    if (!href) return <span className={className}>{children}</span>;

    return (
        <Link
            href={href}
            preserveScroll
            aria-label={label}
            aria-current={active ? 'page' : undefined}
            className={className}
        >
            {children}
        </Link>
    );
}
