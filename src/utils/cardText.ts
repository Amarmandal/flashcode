import { MATH_PATTERN } from './mathPattern';

const escapeHtml = (text: string): string =>
  text.replace(/&/g, '&amp;').replace(/</g, '&lt;').replace(/>/g, '&gt;').replace(/"/g, '&quot;');

const codeSpan = '`[^`\\n]+`';

/**
 * `**` is also an operator (2**3), an argument marker (**kwargs) and a wildcard (src/**), so bold must
 * start after and end before something that cannot be part of code, with no other `**` in between.
 * The first group is the character before it: a lookbehind would stop the app from loading in older
 * versions of Safari's engine.
 */
const bold =
  String.raw`(^|[^\w*)\]])\*\*(?=\*?[^\s*/])` +
  `((?:${codeSpan}|[^\`\\n*]|\\*(?!\\*))*?(?:${codeSpan}|[^\\s*/\`])\\*?)` +
  String.raw`\*\*(?![\w*([])`;

/** Code, then marked math (kept as is for MathText), then bold. */
const inlinePattern = new RegExp(`(${codeSpan})|(${MATH_PATTERN})|${bold}`, 'g');

function inlineToHtml(text: string): string {
  let html = '';
  let cursor = 0;
  for (const match of text.matchAll(inlinePattern)) {
    const [whole, code, formula, before, strong] = match;
    html += escapeHtml(text.slice(cursor, match.index));
    if (code !== undefined) html += `<code>${escapeHtml(code.slice(1, -1))}</code>`;
    else if (formula !== undefined) html += escapeHtml(formula);
    else html += `${escapeHtml(before)}<strong>${inlineToHtml(strong)}</strong>`;
    cursor = match.index + whole.length;
  }
  return html + escapeHtml(text.slice(cursor));
}

interface List {
  tag: 'ul' | 'ol';
  /** Of its latest item, in spaces. */
  indent: number;
  items: { text: string; lists: List[] }[];
}

/** Less than this is a badly aligned item of the same list, e.g. " 9." above "10.". */
const NESTED_INDENT = 2;

const listToHtml = ({ tag, items }: List): string =>
  `<${tag}>${items
    .map(({ text, lists }) => `<li>${inlineToHtml(text)}${lists.map(listToHtml).join('')}</li>`)
    .join('')}</${tag}>`;

function blocksToHtml(text: string): string {
  let html = '';
  let paragraph: string[] = [];
  /** The list being read, from the outermost to the innermost level. */
  let levels: List[] = [];

  const flush = () => {
    if (paragraph.length > 0) html += `<p>${inlineToHtml(paragraph.join('\n'))}</p>`;
    if (levels.length > 0) html += listToHtml(levels[0]);
    paragraph = [];
    levels = [];
  };

  const addItem = (tag: List['tag'], indent: number, itemText: string) => {
    const isInside = (level?: List): boolean => level !== undefined && indent >= level.indent + NESTED_INDENT;

    while (levels.length > 1 && !isInside(levels[levels.length - 2])) levels.pop();
    const current = levels[levels.length - 1];
    if (current?.tag === tag && !isInside(current)) {
      current.items.push({ text: itemText, lists: [] });
      current.indent = indent;
      return;
    }

    // A new list: inside the latest item, or next to the current list if only the kind differs
    if (!isInside(current)) {
      if (levels.length > 1) levels.pop();
      else flush();
    }
    const list: List = { tag, indent, items: [{ text: itemText, lists: [] }] };
    levels[levels.length - 1]?.items.slice(-1)[0].lists.push(list);
    levels.push(list);
  };

  for (const line of text.split('\n')) {
    const item = /^(\s*)(?:([-*])|\d+[.)])\s+(.+)$/.exec(line);
    if (item) {
      addItem(item[2] ? 'ul' : 'ol', item[1].replace(/\t/g, '    ').length, item[3]);
    } else if (line.trim()) {
      if (levels.length > 0) flush();
      paragraph.push(line);
    } else if (levels.length === 0) {
      flush();
    }
  }
  flush();
  return html;
}

/** AI apps sometimes wrap code in a Markdown fence, which would end up on the card. */
export function cardCode(text: string): string {
  const code = text.replace(/\r\n?/g, '\n');
  const fenced = /^\s*```[^\n`]*\n([\s\S]*?)\n?[ \t]*```\s*$/.exec(code);
  return (fenced ? fenced[1] : code).replace(/^(?:[ \t]*\n)+/, '').trimEnd();
}

/** Fronts are saved as plain text, but AI apps often add code and bold marks anyway. */
export function cardFrontText(text: string): string {
  return text.replace(
    inlinePattern,
    (whole: string, code?: string, _math?: string, before?: string, strong?: string) => {
      if (code !== undefined) return code.slice(1, -1);
      return strong === undefined ? whole : `${before}${cardFrontText(strong)}`;
    }
  );
}

/**
 * Turns an AI app's answer into the HTML that cards are saved as. Everything is
 * escaped first, so the only tags in the result are the ones added here.
 */
export function cardTextToHtml(text: string): string {
  return text
    .replace(/\r\n?/g, '\n')
    .split(/^[ \t]*```[^\n`]*\n([\s\S]*?)\n?^[ \t]*```[ \t]*$/m)
    .map((part, index) => (index % 2 === 1 ? `<pre><code>${escapeHtml(part)}</code></pre>` : blocksToHtml(part)))
    .join('');
}
