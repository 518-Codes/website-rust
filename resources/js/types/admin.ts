export type PaginatorLink = { url: string | null; label: string; page?: number; active: boolean };

/** A Laravel for Rust paginator, as it serializes. */
export type Paginator<T> = {
    data: T[];
    current_page: number;
    last_page: number;
    from: number | null;
    to: number | null;
    total: number;
    per_page: number;
    links: PaginatorLink[];
    prev_page_url: string | null;
    next_page_url: string | null;
};

/** A table's search, sort (`column:asc|desc`), and page size, from the query string. */
export type TableState = { search: string; sort: string | null; per_page: number };

export type MeetupStatus = 'draft' | 'published' | 'cancelled';

export type TagOption = { id: number; name: string };

export type AlbumOption = { id: number; title: string };

export type MeetupOption = { id: number; title: string; date: string };

declare module '@inertiajs/core' {
    export interface InertiaConfig {
        sharedPageProps: {
            name: string;
            status: string | null;
            auth: { user: { name: string; email: string } | null };
        };
        flashDataType: { toast?: string };
    }
}
