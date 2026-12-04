// The rich editor's schema and output, matching the Filament RichEditor the PHP app used. Filament
// stores the HTML that tiptap-php renders from the editor's document, so the description and
// "What to expect" columns hold the same markup whichever app saved them.
import { TableKit } from '@tiptap/extension-table';
import { Subscript } from '@tiptap/extension-subscript';
import { Superscript } from '@tiptap/extension-superscript';
import { TextAlign } from '@tiptap/extension-text-align';
import { StarterKit } from '@tiptap/starter-kit';

export const richContentExtensions = [
    StarterKit.configure({
        heading: { levels: [2, 3] },
        link: { openOnClick: false, HTMLAttributes: { target: null, rel: null } },
        trailingNode: false,
    }),
    Subscript,
    Superscript,
    TextAlign.configure({
        types: ['heading', 'paragraph'],
        alignments: ['start', 'center', 'end', 'justify'],
        defaultAlignment: null,
    }),
    TableKit.configure({ table: { resizable: false } }),
];

/**
 * TipTap's HTML in tiptap-php's dialect: no table sizing, the default `start` alignment left out,
 * and quotes and spaces escaped as PHP's `htmlspecialchars` escapes them.
 */
export function phpHtml(html: string): string {
    return html
        .replace(/<colgroup>.*?<\/colgroup>/g, '')
        .replace(/<table style="[^"]*">/g, '<table>')
        .replace(/ colspan="1"| rowspan="1"| style="text-align: start;?"/g, '')
        .replace(/>([^<]+)</g, (_, text: string) => `>${text.replaceAll('"', '&quot;')}<`)
        .replaceAll("'", '&#039;')
        .replaceAll('&nbsp;', '\u00a0');
}
