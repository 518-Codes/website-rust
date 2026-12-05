// The rich editor's schema: only what the server's Markdown renderer (src/markdown.rs) supports, so
// switching between the rich and Markdown modes loses nothing. StarterKit's input rules turn
// `## `, `**bold**`, `` `code` ``, ```` ``` ````, `> `, and `- ` into formatting as you type.
import { CodeBlockLowlight } from '@tiptap/extension-code-block-lowlight';
import { Image } from '@tiptap/extension-image';
import { TaskItem, TaskList } from '@tiptap/extension-list';
import { TableKit } from '@tiptap/extension-table';
import { Placeholder } from '@tiptap/extensions';
import { Markdown } from '@tiptap/markdown';
import { StarterKit } from '@tiptap/starter-kit';
import { common, createLowlight } from 'lowlight';

export const lowlight = createLowlight(common);

/** The languages the code block picker offers, most common first. */
export const codeLanguages = [
    'rust',
    'typescript',
    'javascript',
    'php',
    'python',
    'go',
    'bash',
    'sql',
    'json',
    'yaml',
    'html',
    'css',
    'java',
    'kotlin',
    'swift',
    'c',
    'cpp',
    'csharp',
    'ruby',
    'diff',
    'markdown',
    'plaintext',
];

export function postExtensions(placeholder: string) {
    return [
        StarterKit.configure({
            heading: { levels: [2, 3] },
            codeBlock: false,
            underline: false,
            link: {
                openOnClick: false,
                autolink: true,
                HTMLAttributes: { rel: 'nofollow ugc noopener', target: null },
            },
        }),
        CodeBlockLowlight.configure({ lowlight, defaultLanguage: null }),
        Image.configure({ inline: false, allowBase64: false }),
        TaskList,
        TaskItem.configure({ nested: true }),
        TableKit.configure({ table: { resizable: false } }),
        Placeholder.configure({ placeholder }),
        Markdown,
    ];
}
