// The post editor: one Markdown string, written in either the rich (TipTap) mode or the Markdown mode
// with a live preview. Drafts autosave a few seconds after the last change; a published post saves on
// "Update", and its unsaved edits wait in the browser's local storage.
import { Head } from '@inertiajs/react';
import { useCallback, useEffect, useRef, useState } from 'react';
import { ApiError, api, uploadImage } from '../../components/posts/api';
import MarkdownEditor from '../../components/posts/MarkdownEditor';
import RichEditor from '../../components/posts/RichEditor';

type EditorPost = {
    id: number;
    title: string;
    subtitle: string | null;
    slug: string;
    body: string;
    cover_image_path: string | null;
    cover_url: string | null;
    tags: string[];
    status: 'draft' | 'published';
    is_hidden: boolean;
    reading_minutes: number;
    url: string;
    saved_at: string;
};

type Props = { post: EditorPost | null; tag_suggestions: string[] };

type Mode = 'rich' | 'markdown';

const MODE_KEY = 'posts.editor.mode';
const primaryButton =
    'border-2 border-[#5efc8d] bg-[#5efc8d] px-4 py-1.5 font-mono text-xs font-bold tracking-[0.12em] text-[#0b0f0b] shadow-[4px_4px_0_0_#e6ffe6] transition hover:translate-x-1 hover:translate-y-1 hover:shadow-none disabled:opacity-50';
const AUTOSAVE_MS = 3000;
const WORDS_PER_MINUTE = 230;

/** Markdown the rich mode can't hold, such as a raw HTML line, which it would drop. */
function hasRawHtml(markdown: string): boolean {
    return /^\s{0,3}<[a-z!/]/im.test(markdown.replace(/```[\s\S]*?```/g, ''));
}

function draftKey(id: number | null) {
    return `posts.editor.unsaved.${id ?? 'new'}`;
}

type Fields = { title: string; subtitle: string; body: string; tags: string[]; cover_image_path: string | null };

export default function Editor({ post: initial, tag_suggestions }: Props) {
    const [post, setPost] = useState<EditorPost | null>(initial);
    const [fields, setFields] = useState<Fields>(() => {
        const stored =
            typeof window !== 'undefined' ? window.localStorage.getItem(draftKey(initial?.id ?? null)) : null;
        if (stored && initial?.status === 'published') {
            try {
                return JSON.parse(stored) as Fields;
            } catch {
                /* fall through to the saved post */
            }
        }
        return {
            title: initial?.title ?? '',
            subtitle: initial?.subtitle ?? '',
            body: initial?.body ?? '',
            tags: initial?.tags ?? [],
            cover_image_path: initial?.cover_image_path ?? null,
        };
    });
    const [coverUrl, setCoverUrl] = useState<string | null>(initial?.cover_url ?? null);
    const [mode, setMode] = useState<Mode>(() =>
        typeof window !== 'undefined' && window.localStorage.getItem(MODE_KEY) === 'markdown' ? 'markdown' : 'rich',
    );
    const [dirty, setDirty] = useState(false);
    const [saving, setSaving] = useState(false);
    const [savedAt, setSavedAt] = useState<Date | null>(initial ? new Date(initial.saved_at) : null);
    const [error, setError] = useState<string | null>(null);
    const [uploading, setUploading] = useState(false);
    const [tagInput, setTagInput] = useState('');
    const [, tick] = useState(0);
    const coverInput = useRef<HTMLInputElement>(null);
    const saving$ = useRef<Promise<EditorPost | null> | null>(null);

    const isPublished = post?.status === 'published';
    const words = fields.body.split(/\s+/).filter(Boolean).length;
    const minutes = Math.max(1, Math.ceil(words / WORDS_PER_MINUTE));

    function change(patch: Partial<Fields>) {
        setFields((current) => ({ ...current, ...patch }));
        setDirty(true);
    }

    const save = useCallback(async (): Promise<EditorPost | null> => {
        if (saving$.current) await saving$.current;
        const run = (async () => {
            setSaving(true);
            setError(null);
            try {
                const payload = { ...fields, subtitle: fields.subtitle || null };
                const saved = post
                    ? await api<EditorPost>('PUT', `/posts/${post.id}`, payload)
                    : await api<EditorPost>('POST', '/posts', payload);
                if (!post) window.history.replaceState(window.history.state, '', `/posts/${saved.id}/edit`);
                setPost(saved);
                setSavedAt(new Date());
                setDirty(false);
                window.localStorage.removeItem(draftKey(saved.id));
                window.localStorage.removeItem(draftKey(null));
                return saved;
            } catch (caught) {
                setError(caught instanceof Error ? caught.message : 'Saving failed.');
                return null;
            } finally {
                setSaving(false);
            }
        })();
        saving$.current = run;
        const result = await run;
        saving$.current = null;
        return result;
    }, [fields, post]);

    // Drafts autosave; a published post keeps unsaved edits in local storage until "Update".
    useEffect(() => {
        if (!dirty) return;
        if (isPublished) {
            window.localStorage.setItem(draftKey(post?.id ?? null), JSON.stringify(fields));
            return;
        }
        if (!fields.title.trim() && !fields.body.trim()) return;
        const timer = window.setTimeout(() => void save(), AUTOSAVE_MS);
        return () => window.clearTimeout(timer);
    }, [dirty, fields, isPublished, post?.id, save]);

    useEffect(() => {
        const timer = window.setInterval(() => tick((n) => n + 1), 10_000);
        const warn = (event: BeforeUnloadEvent) => {
            if (dirty) event.preventDefault();
        };
        window.addEventListener('beforeunload', warn);
        return () => {
            window.clearInterval(timer);
            window.removeEventListener('beforeunload', warn);
        };
    }, [dirty]);

    function switchMode(next: Mode) {
        if (next === mode) return;
        if (
            next === 'rich' &&
            hasRawHtml(fields.body) &&
            !window.confirm(
                'Your Markdown has raw HTML, which readers never see and the rich editor drops. Switch anyway?',
            )
        ) {
            return;
        }
        setMode(next);
        window.localStorage.setItem(MODE_KEY, next);
    }

    async function publish() {
        const saved = dirty || !post ? await save() : post;
        if (!saved) return;
        try {
            const { url } = await api<{ url: string }>('POST', `/posts/${saved.id}/publication`);
            window.location.href = url;
        } catch (caught) {
            setError(caught instanceof ApiError ? caught.message : 'Publishing failed.');
        }
    }

    async function update() {
        const saved = await save();
        if (saved) window.location.href = saved.url;
    }

    async function unpublish() {
        if (!post || !window.confirm('Take this post back to a draft? Readers will stop seeing it.')) return;
        try {
            await api('DELETE', `/posts/${post.id}/publication`);
            setPost({ ...post, status: 'draft' });
        } catch (caught) {
            setError(caught instanceof Error ? caught.message : 'Unpublishing failed.');
        }
    }

    async function destroy() {
        if (!post || !window.confirm('Delete this post and its comments for good?')) return;
        try {
            const { redirect } = await api<{ redirect: string }>('DELETE', `/posts/${post.id}`);
            window.localStorage.removeItem(draftKey(post.id));
            setDirty(false);
            window.location.href = redirect;
        } catch (caught) {
            setError(caught instanceof Error ? caught.message : 'Deleting failed.');
        }
    }

    async function pickCover(file: File) {
        setUploading(true);
        try {
            const { path, url } = await uploadImage(file);
            setCoverUrl(url);
            change({ cover_image_path: path });
        } catch (caught) {
            setError(caught instanceof Error ? caught.message : 'The image could not be uploaded.');
        } finally {
            setUploading(false);
        }
    }

    function addTag(raw: string) {
        const name = raw.trim().replace(/^#/, '').toLowerCase();
        setTagInput('');
        if (!name || fields.tags.includes(name) || fields.tags.length >= 5) return;
        change({ tags: [...fields.tags, name.slice(0, 30)] });
    }

    const onUploading = (busy: boolean, message?: string) => {
        setUploading(busy);
        if (message) setError(message);
    };

    const status = error
        ? error
        : uploading
          ? 'Uploading image…'
          : saving
            ? 'Saving…'
            : dirty
              ? isPublished
                  ? 'Unsaved changes'
                  : 'Editing…'
              : savedAt
                ? `Saved ${relative(savedAt)}`
                : 'Not saved yet';

    const modeButton = (name: Mode) =>
        `px-3 py-1.5 font-mono text-[11px] uppercase tracking-[0.12em] ${mode === name ? 'bg-[#5efc8d] text-[#0b0f0b]' : 'text-[#9ab89c] hover:text-[#e6ffe6]'}`;

    return (
        <div className="min-h-screen bg-[#0b0f0b] font-mono text-[#e6ffe6] antialiased">
            <Head title={post?.title ? `Editing ${post.title}` : 'New post'} />

            <header className="sticky top-0 z-20 border-b-2 border-[#1f2a1f] bg-[#0b0f0b]/95 backdrop-blur">
                <div className="mx-auto flex max-w-[1200px] flex-wrap items-center gap-x-4 gap-y-2 px-5 py-3 sm:px-8">
                    <a href="/posts" className="text-lg font-extrabold text-[#e6ffe6] no-underline">
                        <span className="text-[#5efc8d]">$</span>518<span className="text-[#5efc8d]">.</span>codes
                    </a>
                    <span className="text-xs text-[#5a6e5c]">
                        / {post ? (isPublished ? 'editing' : 'draft') : 'new post'}
                    </span>
                    <span role="status" className={`text-xs ${error ? 'text-[#ff3daa]' : 'text-[#5a6e5c]'}`}>
                        {status}
                    </span>
                    <div className="ml-auto flex items-center gap-2">
                        <div className="flex border-2 border-[#2a3a2a]" role="group" aria-label="Editor mode">
                            <button
                                type="button"
                                className={modeButton('rich')}
                                aria-pressed={mode === 'rich'}
                                onClick={() => switchMode('rich')}
                            >
                                write
                            </button>
                            <button
                                type="button"
                                className={modeButton('markdown')}
                                aria-pressed={mode === 'markdown'}
                                onClick={() => switchMode('markdown')}
                            >
                                markdown
                            </button>
                        </div>
                        {isPublished ? (
                            <button
                                type="button"
                                onClick={() => void update()}
                                disabled={saving}
                                className={primaryButton}
                            >
                                UPDATE
                            </button>
                        ) : (
                            <button
                                type="button"
                                onClick={() => void publish()}
                                disabled={saving || uploading}
                                className={primaryButton}
                            >
                                PUBLISH →
                            </button>
                        )}
                    </div>
                </div>
            </header>

            <main
                className="mx-auto max-w-[760px] px-5 pb-24 pt-10 sm:px-8"
                style={mode === 'markdown' ? { maxWidth: 1200 } : undefined}
            >
                {post?.is_hidden && (
                    <div className="mb-6 border-2 border-[#ffb627] px-4 py-3 text-sm text-[#ffb627]">
                        A moderator hid this post. You can still edit it, but readers can't see it.
                    </div>
                )}

                <div className="mx-auto max-w-[720px]">
                    {coverUrl ? (
                        <figure className="group relative mb-8 border-2 border-[#e6ffe6]">
                            <img src={coverUrl} alt="" className="block h-auto w-full" />
                            <button
                                type="button"
                                onClick={() => {
                                    setCoverUrl(null);
                                    change({ cover_image_path: null });
                                }}
                                className="absolute right-2 top-2 border border-[#2a3a2a] bg-[#0b0f0b] px-2 py-1 text-[11px] uppercase tracking-widest text-[#9ab89c] hover:text-[#ff3daa]"
                            >
                                remove cover
                            </button>
                        </figure>
                    ) : (
                        <button
                            type="button"
                            onClick={() => coverInput.current?.click()}
                            className="mb-6 text-xs uppercase tracking-[0.12em] text-[#5a6e5c] hover:text-[#5efc8d]"
                        >
                            + add a cover image
                        </button>
                    )}
                    <input
                        ref={coverInput}
                        type="file"
                        accept="image/png,image/jpeg,image/gif,image/webp"
                        hidden
                        onChange={(event) => {
                            const file = event.target.files?.[0];
                            event.target.value = '';
                            if (file) void pickCover(file);
                        }}
                    />

                    <textarea
                        value={fields.title}
                        onChange={(event) => change({ title: event.target.value.replace(/\n/g, ' ') })}
                        maxLength={150}
                        rows={1}
                        placeholder="Title"
                        aria-label="Title"
                        className="field-sizing-content w-full resize-none bg-transparent text-[34px] font-extrabold leading-tight tracking-tight text-[#e6ffe6] outline-none placeholder:text-[#2a3a2a] sm:text-[44px]"
                    />
                    <textarea
                        value={fields.subtitle}
                        onChange={(event) => change({ subtitle: event.target.value.replace(/\n/g, ' ') })}
                        maxLength={200}
                        rows={1}
                        placeholder="A subtitle (optional)"
                        aria-label="Subtitle"
                        className="field-sizing-content mt-2 w-full resize-none bg-transparent font-sans text-[20px] leading-snug text-[#9ab89c] outline-none placeholder:text-[#2a3a2a]"
                    />

                    <div className="mb-8 mt-5 flex flex-wrap items-center gap-2 border-y border-[#1f2a1f] py-3 text-xs">
                        {fields.tags.map((tag) => (
                            <button
                                key={tag}
                                type="button"
                                onClick={() => change({ tags: fields.tags.filter((other) => other !== tag) })}
                                className="border-[1.5px] border-[#5efc8d] px-2 py-0.5 text-[#5efc8d] hover:border-[#ff3daa] hover:text-[#ff3daa]"
                                title="Remove tag"
                            >
                                #{tag} ×
                            </button>
                        ))}
                        {fields.tags.length < 5 && (
                            <input
                                value={tagInput}
                                list="tag-suggestions"
                                onChange={(event) => {
                                    const value = event.target.value;
                                    if (/[,\s]$/.test(value)) addTag(value.slice(0, -1));
                                    else setTagInput(value);
                                }}
                                onKeyDown={(event) => {
                                    if (event.key === 'Enter') {
                                        event.preventDefault();
                                        addTag(tagInput);
                                    }
                                    if (event.key === 'Backspace' && !tagInput && fields.tags.length) {
                                        change({ tags: fields.tags.slice(0, -1) });
                                    }
                                }}
                                onBlur={() => addTag(tagInput)}
                                placeholder={fields.tags.length ? 'another tag' : 'add up to 5 tags'}
                                aria-label="Tags"
                                className="min-w-[140px] flex-1 bg-transparent text-[#e6ffe6] outline-none placeholder:text-[#5a6e5c]"
                            />
                        )}
                        <datalist id="tag-suggestions">
                            {tag_suggestions.map((tag) => (
                                <option key={tag} value={tag} />
                            ))}
                        </datalist>
                        <span className="ml-auto text-[#5a6e5c]">
                            {words} words · {minutes} min read
                        </span>
                    </div>
                </div>

                {mode === 'rich' ? (
                    <div className="mx-auto max-w-[720px] pl-0 sm:pl-0">
                        <RichEditor
                            key="rich"
                            markdown={fields.body}
                            onChange={(body) => change({ body })}
                            onUploading={onUploading}
                        />
                    </div>
                ) : (
                    <MarkdownEditor
                        markdown={fields.body}
                        onChange={(body) => change({ body })}
                        onUploading={onUploading}
                    />
                )}

                {post && (
                    <div className="mx-auto mt-16 flex max-w-[720px] flex-wrap items-center gap-4 border-t border-[#1f2a1f] pt-6 text-xs">
                        {isPublished && (
                            <>
                                <a href={post.url} className="text-[#9ab89c] underline hover:text-[#5efc8d]">
                                    view post
                                </a>
                                <button
                                    type="button"
                                    onClick={() => void unpublish()}
                                    className="text-[#9ab89c] hover:text-[#ffb627]"
                                >
                                    unpublish
                                </button>
                            </>
                        )}
                        <button
                            type="button"
                            onClick={() => void destroy()}
                            className="ml-auto text-[#5a6e5c] hover:text-[#ff3daa]"
                        >
                            delete post
                        </button>
                    </div>
                )}
            </main>
        </div>
    );
}

function relative(date: Date): string {
    const seconds = Math.round((Date.now() - date.getTime()) / 1000);
    if (seconds < 10) return 'just now';
    if (seconds < 60) return `${seconds}s ago`;
    const minutes = Math.round(seconds / 60);
    if (minutes < 60) return `${minutes}m ago`;
    return date.toLocaleString();
}
