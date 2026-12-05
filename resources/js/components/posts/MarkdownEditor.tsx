// The plain Markdown mode: a textarea beside a live preview of exactly the HTML readers get, from
// the server's renderer. On narrow screens the preview is a tab.
import { useEffect, useRef, useState } from 'react';
import { api, uploadImage } from './api';

type Props = {
    markdown: string;
    onChange: (markdown: string) => void;
    onUploading: (uploading: boolean, error?: string) => void;
};

export default function MarkdownEditor({ markdown, onChange, onUploading }: Props) {
    const textarea = useRef<HTMLTextAreaElement>(null);
    const [html, setHtml] = useState('');
    const [tab, setTab] = useState<'write' | 'preview'>('write');

    useEffect(() => {
        const timer = window.setTimeout(() => {
            api<{ html: string }>('POST', '/posts/previews', { body: markdown })
                .then((preview) => setHtml(preview.html))
                .catch(() => {});
        }, 300);
        return () => window.clearTimeout(timer);
    }, [markdown]);

    function insertAtCursor(text: string): string {
        const element = textarea.current;
        const start = element?.selectionStart ?? markdown.length;
        const end = element?.selectionEnd ?? markdown.length;
        const next = markdown.slice(0, start) + text + markdown.slice(end);
        onChange(next);
        return next;
    }

    async function upload(files: File[]) {
        let current = markdown;
        for (const file of files) {
            const placeholder = `![Uploading ${file.name}…]()`;
            current = insertAtCursor(`\n${placeholder}\n`);
            onUploading(true);
            try {
                const { url } = await uploadImage(file);
                current = current.replace(placeholder, `![${file.name.replace(/\.[^.]+$/, '')}](${url})`);
                onChange(current);
                onUploading(false);
            } catch (error) {
                current = current.replace(`\n${placeholder}\n`, '');
                onChange(current);
                onUploading(false, error instanceof Error ? error.message : 'The image could not be uploaded.');
            }
        }
    }

    function images(list: FileList | null | undefined): File[] {
        return Array.from(list ?? []).filter((file) => file.type.startsWith('image/'));
    }

    const tabButton = (name: 'write' | 'preview') =>
        `px-3 py-1.5 font-mono text-xs uppercase tracking-widest ${tab === name ? 'bg-[#e6ffe6] text-[#0b0f0b]' : 'text-[#9ab89c]'}`;

    return (
        <div>
            <div className="mb-3 flex border-2 border-[#2a3a2a] lg:hidden" role="tablist">
                <button
                    type="button"
                    role="tab"
                    aria-selected={tab === 'write'}
                    className={tabButton('write')}
                    onClick={() => setTab('write')}
                >
                    markdown
                </button>
                <button
                    type="button"
                    role="tab"
                    aria-selected={tab === 'preview'}
                    className={tabButton('preview')}
                    onClick={() => setTab('preview')}
                >
                    preview
                </button>
            </div>
            <div className="grid gap-6 lg:grid-cols-2">
                <textarea
                    ref={textarea}
                    value={markdown}
                    onChange={(event) => onChange(event.target.value)}
                    onPaste={(event) => {
                        const files = images(event.clipboardData.files);
                        if (!files.length) return;
                        event.preventDefault();
                        void upload(files);
                    }}
                    onDrop={(event) => {
                        const files = images(event.dataTransfer.files);
                        if (!files.length) return;
                        event.preventDefault();
                        void upload(files);
                    }}
                    spellCheck
                    aria-label="Post body in Markdown"
                    placeholder={
                        '## A heading\n\nSome **bold** text, a [link](https://518.codes), and code:\n\n```rust\nfn main() {}\n```'
                    }
                    className={`min-h-[60vh] w-full resize-y border-2 border-[#2a3a2a] bg-[#070a07] p-4 font-mono text-[14px] leading-relaxed text-[#e6ffe6] outline-none placeholder:text-[#5a6e5c] focus:border-[#5efc8d] ${tab === 'preview' ? 'max-lg:hidden' : ''}`}
                />
                <div
                    className={`min-h-[60vh] border-2 border-dashed border-[#2a3a2a] p-5 ${tab === 'write' ? 'max-lg:hidden' : ''}`}
                >
                    <div className="mb-3 font-mono text-[10px] uppercase tracking-[0.12em] text-[#5a6e5c]">
                        // preview
                    </div>
                    {html ? (
                        <div className="post-body" dangerouslySetInnerHTML={{ __html: html }} />
                    ) : (
                        <p className="font-mono text-sm text-[#5a6e5c]">The preview shows up here as you type.</p>
                    )}
                </div>
            </div>
        </div>
    );
}
