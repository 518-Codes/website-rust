// Filament's RichEditor: TipTap with Filament's default toolbar, saving the HTML tiptap-php renders.
import {
    ArrowUturnLeftIcon,
    ArrowUturnRightIcon,
    Bars3BottomLeftIcon,
    Bars3BottomRightIcon,
    Bars3CenterLeftIcon,
    BoldIcon,
    ChatBubbleBottomCenterTextIcon,
    CodeBracketIcon,
    H2Icon,
    H3Icon,
    ItalicIcon,
    LinkIcon,
    ListBulletIcon,
    NumberedListIcon,
    StrikethroughIcon,
    TableCellsIcon,
    UnderlineIcon,
} from '@heroicons/react/20/solid';
import { EditorContent, useEditor, useEditorState, type Editor } from '@tiptap/react';
import { type ComponentType, type ReactNode, useId } from 'react';
import { phpHtml, richContentExtensions } from './rich-content';
import { cx } from './ui';

type Tool = {
    label: string;
    icon: ComponentType<{ className?: string }> | string;
    run: (editor: Editor) => void;
    active?: (editor: Editor) => boolean;
};

function chain(editor: Editor) {
    return editor.chain().focus();
}

const tools: Tool[][] = [
    [
        { label: 'Bold', icon: BoldIcon, run: (e) => chain(e).toggleBold().run(), active: (e) => e.isActive('bold') },
        {
            label: 'Italic',
            icon: ItalicIcon,
            run: (e) => chain(e).toggleItalic().run(),
            active: (e) => e.isActive('italic'),
        },
        {
            label: 'Underline',
            icon: UnderlineIcon,
            run: (e) => chain(e).toggleUnderline().run(),
            active: (e) => e.isActive('underline'),
        },
        {
            label: 'Strikethrough',
            icon: StrikethroughIcon,
            run: (e) => chain(e).toggleStrike().run(),
            active: (e) => e.isActive('strike'),
        },
        {
            label: 'Subscript',
            icon: 'X₂',
            run: (e) => chain(e).toggleSubscript().run(),
            active: (e) => e.isActive('subscript'),
        },
        {
            label: 'Superscript',
            icon: 'X²',
            run: (e) => chain(e).toggleSuperscript().run(),
            active: (e) => e.isActive('superscript'),
        },
        {
            label: 'Link',
            icon: LinkIcon,
            run: (e) => {
                const url = window.prompt('URL', e.getAttributes('link').href ?? '');
                if (url === null) return;
                if (url === '') chain(e).extendMarkRange('link').unsetLink().run();
                else chain(e).extendMarkRange('link').setLink({ href: url }).run();
            },
            active: (e) => e.isActive('link'),
        },
    ],
    [
        {
            label: 'Heading 2',
            icon: H2Icon,
            run: (e) => chain(e).toggleHeading({ level: 2 }).run(),
            active: (e) => e.isActive('heading', { level: 2 }),
        },
        {
            label: 'Heading 3',
            icon: H3Icon,
            run: (e) => chain(e).toggleHeading({ level: 3 }).run(),
            active: (e) => e.isActive('heading', { level: 3 }),
        },
    ],
    [
        {
            label: 'Align start',
            icon: Bars3BottomLeftIcon,
            run: (e) => chain(e).unsetTextAlign().run(),
        },
        {
            label: 'Align center',
            icon: Bars3CenterLeftIcon,
            run: (e) => chain(e).setTextAlign('center').run(),
            active: (e) => e.isActive({ textAlign: 'center' }),
        },
        {
            label: 'Align end',
            icon: Bars3BottomRightIcon,
            run: (e) => chain(e).setTextAlign('end').run(),
            active: (e) => e.isActive({ textAlign: 'end' }),
        },
    ],
    [
        {
            label: 'Blockquote',
            icon: ChatBubbleBottomCenterTextIcon,
            run: (e) => chain(e).toggleBlockquote().run(),
            active: (e) => e.isActive('blockquote'),
        },
        {
            label: 'Code block',
            icon: CodeBracketIcon,
            run: (e) => chain(e).toggleCodeBlock().run(),
            active: (e) => e.isActive('codeBlock'),
        },
        {
            label: 'Bullet list',
            icon: ListBulletIcon,
            run: (e) => chain(e).toggleBulletList().run(),
            active: (e) => e.isActive('bulletList'),
        },
        {
            label: 'Numbered list',
            icon: NumberedListIcon,
            run: (e) => chain(e).toggleOrderedList().run(),
            active: (e) => e.isActive('orderedList'),
        },
    ],
    [
        {
            label: 'Table',
            icon: TableCellsIcon,
            run: (e) => chain(e).insertTable({ rows: 3, cols: 3, withHeaderRow: true }).run(),
        },
    ],
    [
        { label: 'Undo', icon: ArrowUturnLeftIcon, run: (e) => chain(e).undo().run() },
        { label: 'Redo', icon: ArrowUturnRightIcon, run: (e) => chain(e).redo().run() },
    ],
];

export default function RichEditor({
    label,
    value,
    onChange,
    required,
    error,
    helper,
}: {
    label: string;
    value: string | null;
    onChange: (html: string | null) => void;
    required?: boolean;
    error?: string;
    helper?: ReactNode;
}) {
    const id = useId();
    const editor = useEditor({
        extensions: richContentExtensions,
        content: value ?? '',
        immediatelyRender: false,
        editorProps: {
            attributes: {
                id,
                class: 'prose-admin min-h-32 px-5 py-3 text-sm outline-none',
            },
        },
        onUpdate: ({ editor }) => onChange(editor.isEmpty ? null : phpHtml(editor.getHTML())),
    });
    const active = useEditorState({
        editor,
        selector: ({ editor }) =>
            editor ? tools.flat().map((tool) => tool.active?.(editor) ?? false) : tools.flat().map(() => false),
    });

    let index = 0;

    return (
        <div className="grid gap-y-2">
            <label htmlFor={id} className="text-sm font-medium text-zinc-950" onClick={() => editor?.commands.focus()}>
                {label}
                {required && <sup className="font-medium text-red-600">*</sup>}
            </label>
            <div
                className={cx(
                    'overflow-hidden rounded-lg bg-white shadow-sm ring-1 focus-within:ring-2',
                    error ? 'ring-red-600' : 'ring-zinc-950/10 focus-within:ring-amber-500',
                )}
            >
                <div className="flex flex-wrap gap-x-3 gap-y-1 border-b border-zinc-100 px-2.5 py-2" role="toolbar">
                    {tools.map((group, groupIndex) => (
                        <div key={groupIndex} className="flex gap-x-1">
                            {group.map((tool) => {
                                const isActive = active?.[index++] ?? false;
                                const Icon = tool.icon;
                                return (
                                    <button
                                        key={tool.label}
                                        type="button"
                                        title={tool.label}
                                        aria-label={tool.label}
                                        aria-pressed={isActive}
                                        onClick={() => editor && tool.run(editor)}
                                        className={cx(
                                            'flex size-8 items-center justify-center rounded-lg text-sm font-semibold transition hover:bg-zinc-50',
                                            isActive ? 'bg-zinc-50 text-amber-600' : 'text-zinc-700',
                                        )}
                                    >
                                        {typeof Icon === 'string' ? Icon : <Icon className="size-5" />}
                                    </button>
                                );
                            })}
                        </div>
                    ))}
                </div>
                <EditorContent editor={editor} />
            </div>
            {helper && <p className="text-sm text-zinc-500">{helper}</p>}
            {error && <p className="text-sm text-red-600">{error}</p>}
        </div>
    );
}
