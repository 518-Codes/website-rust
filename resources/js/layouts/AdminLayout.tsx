// Filament's panel layout: the top bar with the brand and the account menu, the sidebar (a drawer on
// mobile), breadcrumbs, the page heading with its header actions, and toast notifications.
import { Head, Link, router, usePage } from '@inertiajs/react';
import {
    ArrowLeftStartOnRectangleIcon,
    Bars3Icon,
    CalendarDaysIcon as CalendarDaysOutline,
    ChatBubbleLeftRightIcon as ChatBubbleLeftRightOutline,
    CheckCircleIcon,
    DocumentTextIcon as DocumentTextOutline,
    FlagIcon as FlagOutline,
    HomeIcon as HomeOutline,
    PhotoIcon as PhotoOutline,
    RectangleGroupIcon as RectangleGroupOutline,
    RectangleStackIcon as RectangleStackOutline,
    TagIcon as TagOutline,
    TicketIcon as TicketOutline,
    UserGroupIcon as UserGroupOutline,
    UsersIcon as UsersOutline,
    XMarkIcon,
} from '@heroicons/react/24/outline';
import {
    CalendarDaysIcon,
    ChatBubbleLeftRightIcon,
    DocumentTextIcon,
    FlagIcon,
    HomeIcon,
    PhotoIcon,
    RectangleGroupIcon,
    RectangleStackIcon,
    TagIcon,
    TicketIcon,
    UserGroupIcon,
    UsersIcon,
} from '@heroicons/react/24/solid';
import { Fragment, type ComponentType, type ReactNode, useEffect, useRef, useState } from 'react';
import { cx } from '../components/admin/ui';

type Icon = ComponentType<{ className?: string }>;

const navigation: { label: string; href: string; icon: Icon; activeIcon: Icon }[] = [
    { label: 'Dashboard', href: '/admin', icon: HomeOutline, activeIcon: HomeIcon },
    { label: 'Meetups', href: '/admin/meetups', icon: CalendarDaysOutline, activeIcon: CalendarDaysIcon },
    { label: 'RSVPs', href: '/admin/rsvps', icon: UserGroupOutline, activeIcon: UserGroupIcon },
    { label: 'Ski trip', href: '/admin/ski-trip', icon: TicketOutline, activeIcon: TicketIcon },
    { label: 'Skills', href: '/admin/skills', icon: TagOutline, activeIcon: TagIcon },
    { label: 'Tags', href: '/admin/tags', icon: RectangleStackOutline, activeIcon: RectangleStackIcon },
    { label: 'Users', href: '/admin/users', icon: UsersOutline, activeIcon: UsersIcon },
    { label: 'Reports', href: '/admin/reports', icon: FlagOutline, activeIcon: FlagIcon },
    { label: 'Posts', href: '/admin/posts', icon: DocumentTextOutline, activeIcon: DocumentTextIcon },
    { label: 'Photos', href: '/admin/photos', icon: PhotoOutline, activeIcon: PhotoIcon },
    { label: 'Albums', href: '/admin/albums', icon: RectangleGroupOutline, activeIcon: RectangleGroupIcon },
    {
        label: 'Comments',
        href: '/admin/comments',
        icon: ChatBubbleLeftRightOutline,
        activeIcon: ChatBubbleLeftRightIcon,
    },
];

/** Filament's avatar: the initials of the first two words of the name. */
export function initials(name: string): string {
    return name
        .split(/\s+/)
        .filter(Boolean)
        .slice(0, 2)
        .map((word) => word[0]?.toUpperCase())
        .join('');
}

export function Avatar({ name, className }: { name: string; className?: string }) {
    return (
        <span
            className={cx(
                'inline-flex size-8 shrink-0 items-center justify-center rounded-full bg-zinc-950 text-sm text-white',
                className,
            )}
        >
            {initials(name)}
        </span>
    );
}

function isActive(href: string, url: string): boolean {
    const path = url.split('?')[0];
    return href === '/admin' ? path === '/admin' || path === '/admin/' : path.startsWith(href);
}

function Sidebar({ url, onNavigate }: { url: string; onNavigate?: () => void }) {
    return (
        <nav className="flex flex-col gap-y-1 px-4 py-6">
            {navigation.map((item) => {
                const active = isActive(item.href, url);
                const ItemIcon = active ? item.activeIcon : item.icon;
                return (
                    <Link
                        key={item.href}
                        href={item.href}
                        onClick={onNavigate}
                        className={cx(
                            'flex items-center gap-x-3 rounded-lg px-2 py-2 text-sm font-medium outline-none transition hover:bg-zinc-100 focus-visible:bg-zinc-100',
                            active ? 'bg-zinc-100 text-amber-600' : 'text-zinc-700',
                        )}
                    >
                        <ItemIcon className={cx('size-6', active ? 'text-amber-600' : 'text-zinc-400')} />
                        {item.label}
                    </Link>
                );
            })}
        </nav>
    );
}

function AccountMenu({ name }: { name: string }) {
    const [open, setOpen] = useState(false);
    const menu = useRef<HTMLDivElement>(null);

    useEffect(() => {
        if (!open) return;
        const close = (event: MouseEvent) => {
            if (!menu.current?.contains(event.target as Node)) setOpen(false);
        };
        document.addEventListener('mousedown', close);
        return () => document.removeEventListener('mousedown', close);
    }, [open]);

    return (
        <div ref={menu} className="relative">
            <button type="button" aria-label="User menu" aria-expanded={open} onClick={() => setOpen(!open)}>
                <Avatar name={name} />
            </button>
            {open && (
                <div className="absolute right-0 z-30 mt-2 w-56 rounded-lg bg-white p-1 shadow-lg ring-1 ring-zinc-950/5">
                    <div className="flex items-center gap-2 border-b border-zinc-100 px-2 py-2 text-sm font-medium text-zinc-700">
                        {name}
                    </div>
                    <button
                        type="button"
                        onClick={() => router.post('/admin/logout')}
                        className="mt-1 flex w-full items-center gap-2 rounded-md px-2 py-2 text-sm text-zinc-700 hover:bg-zinc-50"
                    >
                        <ArrowLeftStartOnRectangleIcon className="size-5 text-zinc-400" />
                        Sign out
                    </button>
                </div>
            )}
        </div>
    );
}

/** The toast a redirect flashed, such as "Saved", shown for a few seconds in the top right. */
function Toast() {
    const { flash } = usePage();
    const [toast, setToast] = useState<{ message: string; key: number } | null>(null);

    useEffect(() => {
        if (typeof flash.toast === 'string') setToast({ message: flash.toast, key: Date.now() });
    }, [flash]);

    useEffect(() => {
        if (!toast) return;
        const timer = window.setTimeout(() => setToast(null), 6000);
        return () => window.clearTimeout(timer);
    }, [toast]);

    if (!toast) return null;

    return (
        <div className="pointer-events-none fixed inset-x-4 top-4 z-50 flex justify-end sm:inset-x-auto sm:right-4">
            <div
                key={toast.key}
                role="status"
                className="pointer-events-auto flex w-full max-w-sm items-start gap-3 rounded-xl bg-white p-4 shadow-lg ring-1 ring-zinc-950/5"
            >
                <CheckCircleIcon className="size-6 shrink-0 text-green-500" />
                <p className="flex-1 pt-0.5 text-sm font-medium text-zinc-950">{toast.message}</p>
                <button type="button" aria-label="Close" onClick={() => setToast(null)} className="text-zinc-400">
                    <XMarkIcon className="size-5" />
                </button>
            </div>
        </div>
    );
}

export default function AdminLayout({
    title,
    breadcrumbs,
    actions,
    children,
}: {
    title: string;
    breadcrumbs?: { label: string; href?: string }[];
    actions?: ReactNode;
    children: ReactNode;
}) {
    const page = usePage();
    const { name, auth } = page.props;
    const [drawer, setDrawer] = useState(false);
    const userName = auth.user?.name ?? '';

    return (
        <div className="min-h-screen bg-zinc-50 font-admin text-zinc-950 antialiased">
            <Head title={`${title} - ${name}`} />
            <header className="sticky top-0 z-20 flex h-16 items-center gap-x-4 bg-white px-4 shadow-sm ring-1 ring-zinc-950/5 md:px-6 lg:px-8">
                <button
                    type="button"
                    aria-label="Expand sidebar"
                    className="-m-1.5 p-1.5 text-zinc-500 lg:hidden"
                    onClick={() => setDrawer(true)}
                >
                    <Bars3Icon className="size-6" />
                </button>
                <Link href="/admin" className="hidden text-xl font-bold tracking-tight lg:block">
                    {name}
                </Link>
                <div className="ms-auto">
                    <AccountMenu name={userName} />
                </div>
            </header>

            {drawer && (
                <div className="fixed inset-0 z-30 lg:hidden">
                    <div className="fixed inset-0 bg-zinc-950/50" onClick={() => setDrawer(false)} />
                    <aside className="fixed inset-y-0 start-0 w-80 max-w-[85vw] overflow-y-auto bg-white shadow-xl">
                        <div className="flex h-16 items-center justify-between px-6 shadow-sm ring-1 ring-zinc-950/5">
                            <span className="text-xl font-bold tracking-tight">{name}</span>
                            <button
                                type="button"
                                aria-label="Close sidebar"
                                className="text-zinc-500"
                                onClick={() => setDrawer(false)}
                            >
                                <XMarkIcon className="size-6" />
                            </button>
                        </div>
                        <Sidebar url={page.url} onNavigate={() => setDrawer(false)} />
                    </aside>
                </div>
            )}

            <div className="flex">
                <aside className="sticky top-16 hidden h-[calc(100vh-4rem)] w-80 shrink-0 overflow-y-auto lg:block">
                    <Sidebar url={page.url} />
                </aside>
                <main className="mx-auto w-full min-w-0 max-w-7xl px-4 py-8 md:px-6 lg:px-8">
                    <div className="flex flex-col gap-y-8">
                        <header className="flex flex-col gap-4 sm:flex-row sm:items-end sm:justify-between">
                            <div>
                                {breadcrumbs && (
                                    <nav className="mb-2 hidden items-center gap-x-4 text-sm font-medium text-zinc-500 sm:flex">
                                        {breadcrumbs.map((crumb, index) => (
                                            <Fragment key={crumb.label}>
                                                {index > 0 && <span className="text-zinc-400">›</span>}
                                                {crumb.href ? (
                                                    <Link href={crumb.href} className="hover:text-zinc-700">
                                                        {crumb.label}
                                                    </Link>
                                                ) : (
                                                    <span>{crumb.label}</span>
                                                )}
                                            </Fragment>
                                        ))}
                                    </nav>
                                )}
                                <h1 className="text-2xl font-bold tracking-tight sm:text-3xl">{title}</h1>
                            </div>
                            {actions && <div className="flex flex-wrap items-center gap-3">{actions}</div>}
                        </header>
                        {children}
                    </div>
                </main>
            </div>
            <Toast />
        </div>
    );
}
