// The Medium-style mode: TipTap on the post's Markdown, with a bubble menu on a selection, a `+` menu
// on an empty line, and pasted or dropped images uploaded to the bucket. It reports Markdown back.
import { EditorContent, useEditor, useEditorState, type Editor } from '@tiptap/react';
import { BubbleMenu, FloatingMenu } from '@tiptap/react/menus';
import { useRef } from 'react';
import { uploadImage } from './api';
import { codeLanguages, postExtensions } from './extensions';

type Props = {
    markdown: string;
    onChange: (markdown: string) => void;
    onUploading: (uploading: boolean, error?: string) => void;
};

function imageFiles(list: FileList | null | undefined): File[] {
    return Array.from(list ?? []).filter((file) => file.type.startsWith('image/'));
}

async function insertImages(editor: Editor, files: File[], onUploading: Props['onUploading'], position?: number) {
    onUploading(true);
    try {
        for (const file of files) {
            const { url } = await uploadImage(file);
            const content = { type: 'image', attrs: { src: url, alt: file.name.replace(/\.[^.]+$/, '') } };
            const chain = editor.chain().focus();
            (position === undefined ? chain.insertContent(content) : chain.insertContentAt(position, content)).run();
        }
        onUploading(false);
    } catch (error) {
        onUploading(false, error instanceof Error ? error.message : 'The image could not be uploaded.');
    }
}

export default function RichEditor({ markdown, onChange, onUploading }: Props) {
    const fileInput = useRef<HTMLInputElement>(null);
    const editorRef = useRef<Editor | null>(null);
    const editor = useEditor({
        extensions: postExtensions('Tell your story… Type ## for a heading, ``` for code, or paste an image.'),
        content: markdown,
        contentType: 'markdown',
        immediatelyRender: true,
        editorProps: {
            attributes: { class: 'post-body post-editor-surface', 'aria-label': 'Post body' },
            handlePaste: (view, event) => {
                const files = imageFiles(event.clipboardData?.files);
                if (!files.length || !editorRef.current) return false;
                void insertImages(editorRef.current, files, onUploading);
                return true;
            },
            handleDrop: (view, event) => {
                const files = imageFiles(event.dataTransfer?.files);
                if (!files.length || !editorRef.current) return false;
                const position = view.posAtCoords({ left: event.clientX, top: event.clientY })?.pos;
                void insertImages(editorRef.current, files, onUploading, position);
                return true;
            },
        },
        onUpdate: ({ editor }) => onChange(editor.getMarkdown()),
    });
    editorRef.current = editor;

    const state = useEditorState({
        editor,
        selector: ({ editor }) => ({
            bold: editor.isActive('bold'),
            italic: editor.isActive('italic'),
            strike: editor.isActive('strike'),
            code: editor.isActive('code'),
            link: editor.isActive('link'),
            h2: editor.isActive('heading', { level: 2 }),
            h3: editor.isActive('heading', { level: 3 }),
            quote: editor.isActive('blockquote'),
            inCodeBlock: editor.isActive('codeBlock'),
            language: (editor.getAttributes('codeBlock').language as string | null) ?? '',
        }),
    });

    function setLink() {
        const previous = editor.getAttributes('link').href as string | undefined;
        const url = window.prompt('Link to', previous ?? 'https://');
        if (url === null) return;
        if (url === '') {
            editor.chain().focus().extendMarkRange('link').unsetLink().run();
            return;
        }
        editor.chain().focus().extendMarkRange('link').setLink({ href: url }).run();
    }

    const bubble: { label: string; active: boolean; run: () => void; className?: string }[] = [
        {
            label: 'B',
            active: state.bold,
            run: () => editor.chain().focus().toggleBold().run(),
            className: 'font-bold',
        },
        {
            label: 'i',
            active: state.italic,
            run: () => editor.chain().focus().toggleItalic().run(),
            className: 'italic',
        },
        {
            label: 'S',
            active: state.strike,
            run: () => editor.chain().focus().toggleStrike().run(),
            className: 'line-through',
        },
        { label: '</>', active: state.code, run: () => editor.chain().focus().toggleCode().run() },
        { label: 'link', active: state.link, run: setLink },
        { label: 'H2', active: state.h2, run: () => editor.chain().focus().toggleHeading({ level: 2 }).run() },
        { label: 'H3', active: state.h3, run: () => editor.chain().focus().toggleHeading({ level: 3 }).run() },
        { label: '“”', active: state.quote, run: () => editor.chain().focus().toggleBlockquote().run() },
    ];

    const blocks: { label: string; run: () => void }[] = [
        { label: 'heading', run: () => editor.chain().focus().toggleHeading({ level: 2 }).run() },
        { label: 'list', run: () => editor.chain().focus().toggleBulletList().run() },
        { label: 'tasks', run: () => editor.chain().focus().toggleTaskList().run() },
        { label: 'code', run: () => editor.chain().focus().toggleCodeBlock().run() },
        { label: 'quote', run: () => editor.chain().focus().toggleBlockquote().run() },
        { label: 'image', run: () => fileInput.current?.click() },
        { label: 'divider', run: () => editor.chain().focus().setHorizontalRule().run() },
    ];

    return (
        <div className="relative">
            {state.inCodeBlock && (
                <div className="sticky top-16 z-10 mb-2 flex justify-end">
                    <label className="flex items-center gap-2 border border-[#2a3a2a] bg-[#121812] px-2 py-1 font-mono text-xs text-[#9ab89c]">
                        language
                        <select
                            value={state.language}
                            onChange={(event) =>
                                editor
                                    .chain()
                                    .focus()
                                    .updateAttributes('codeBlock', { language: event.target.value || null })
                                    .run()
                            }
                            className="bg-transparent text-[#5efc8d] outline-none"
                        >
                            <option value="">auto</option>
                            {codeLanguages.map((language) => (
                                <option key={language} value={language}>
                                    {language}
                                </option>
                            ))}
                        </select>
                    </label>
                </div>
            )}

            <BubbleMenu
                editor={editor}
                options={{ placement: 'top' }}
                shouldShow={({ editor, from, to }) =>
                    from !== to && !editor.isActive('codeBlock') && !editor.isActive('image')
                }
            >
                <div className="flex border-2 border-[#e6ffe6] bg-[#0b0f0b] font-mono text-sm shadow-[4px_4px_0_0_#5efc8d]">
                    {bubble.map((tool) => (
                        <button
                            key={tool.label}
                            type="button"
                            onMouseDown={(event) => event.preventDefault()}
                            onClick={tool.run}
                            className={`px-2.5 py-1.5 ${tool.className ?? ''} ${tool.active ? 'bg-[#5efc8d] text-[#0b0f0b]' : 'text-[#e6ffe6] hover:bg-[#1a211a]'}`}
                        >
                            {tool.label}
                        </button>
                    ))}
                </div>
            </BubbleMenu>

            <FloatingMenu editor={editor} options={{ placement: 'left-start', offset: 12 }}>
                <details className="group font-mono text-xs">
                    <summary
                        aria-label="Insert a block"
                        className="flex size-7 cursor-pointer list-none items-center justify-center rounded-full border-2 border-[#5a6e5c] text-base text-[#9ab89c] hover:border-[#5efc8d] hover:text-[#5efc8d] group-open:rotate-45"
                    >
                        +
                    </summary>
                    <div className="absolute left-9 top-0 flex border-2 border-[#e6ffe6] bg-[#0b0f0b] shadow-[4px_4px_0_0_#5efc8d]">
                        {blocks.map((block) => (
                            <button
                                key={block.label}
                                type="button"
                                onMouseDown={(event) => event.preventDefault()}
                                onClick={(event) => {
                                    block.run();
                                    (event.currentTarget.closest('details') as HTMLDetailsElement).open = false;
                                }}
                                className="whitespace-nowrap px-2.5 py-1.5 text-[#e6ffe6] hover:bg-[#5efc8d] hover:text-[#0b0f0b]"
                            >
                                {block.label}
                            </button>
                        ))}
                    </div>
                </details>
            </FloatingMenu>

            <EditorContent editor={editor} />

            <input
                ref={fileInput}
                type="file"
                accept="image/png,image/jpeg,image/gif,image/webp"
                hidden
                onChange={(event) => {
                    const files = imageFiles(event.target.files);
                    event.target.value = '';
                    if (files.length) void insertImages(editor, files, onUploading);
                }}
            />
        </div>
    );
}
