const escapeHtml = (text: string): string =>
  text.replace(/&/g, '&amp;').replace(/</g, '&lt;').replace(/>/g, '&gt;').replace(/"/g, '&quot;');

/** Code, then marked math (kept as is for MathText), then bold. */
const inlinePattern =
  /`([^`\n]+)`|(\$\$[\s\S]+?\$\$|\$[^$\n]+?\$|\\\([\s\S]+?\\\)|\\\[[\s\S]+?\\\])|\*\*(\S|\S[^\n]*?\S)\*\*/g;

function inlineToHtml(text: string): string {
  let html = '';
  let cursor = 0;
  for (const match of text.matchAll(inlinePattern)) {
    html += escapeHtml(text.slice(cursor, match.index));
    if (match[1] !== undefined) html += `<code>${escapeHtml(match[1])}</code>`;
    else if (match[2] !== undefined) html += escapeHtml(match[2]);
    else html += `<strong>${inlineToHtml(match[3])}</strong>`;
    cursor = match.index + match[0].length;
  }
  return html + escapeHtml(text.slice(cursor));
}

function blocksToHtml(text: string): string {
  let html = '';
  let paragraph: string[] = [];
  let list = null as { tag: 'ul' | 'ol'; items: string[] } | null;

  const flush = () => {
    if (paragraph.length > 0) html += `<p>${inlineToHtml(paragraph.join('\n'))}</p>`;
    if (list) html += `<${list.tag}>${list.items.map((item) => `<li>${inlineToHtml(item)}</li>`).join('')}</${list.tag}>`;
    paragraph = [];
    list = null;
  };

  for (const line of text.split('\n')) {
    const item = /^\s*(?:([-*])|\d+[.)])\s+(.+)$/.exec(line);
    if (item) {
      const tag = item[1] ? 'ul' : 'ol';
      if (list?.tag !== tag) {
        flush();
        list = { tag, items: [] };
      }
      list.items.push(item[2]);
    } else if (line.trim()) {
      if (list) flush();
      paragraph.push(line);
    } else if (!list) {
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
  return text.replace(inlinePattern, (whole, code?: string, _math?: string, bold?: string) =>
    code ?? (bold === undefined ? whole : cardFrontText(bold))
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
