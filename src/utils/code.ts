/**
 * Decodes the HTML entities the backend stores code with. A textarea keeps
 * leading whitespace and literal tags, which parsing as an HTML document drops.
 */
export function htmlDecode(input: string): string {
  const element = document.createElement('textarea');
  element.innerHTML = input;
  return element.value;
}

/**
 * Removes the indentation shared by every line. Mantine's CodeHighlight trims
 * its input, which would otherwise strip the indent from the first line only.
 */
export function dedent(code: string): string {
  const lines = code.split('\n');
  const indents = lines.filter((line) => line.trim()).map((line) => /^[ \t]*/.exec(line)?.[0] ?? '');
  if (indents.length === 0) return code;

  let shared = indents[0];
  for (const indent of indents) {
    while (!indent.startsWith(shared)) shared = shared.slice(0, -1);
  }

  return lines.map((line) => (line.startsWith(shared) ? line.slice(shared.length) : line.trimStart())).join('\n');
}
