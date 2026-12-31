// @vitest-environment jsdom
import { describe, it, expect } from 'vitest';
import { parseMathText, renderMathInHtml } from '../MathText';

describe('MathText parsing and HTML rendering', () => {
  it('parses inline LaTeX delimited by single dollar signs', () => {
    const segments = parseMathText('Test LaTeX: $P_{ue}(C, p) \\le \\frac{M-1}{q^n}$');
    expect(segments).toEqual([
      { value: 'Test LaTeX: ', isMath: false },
      { value: 'P_{ue}(C, p) \\le \\frac{M-1}{q^n}', isMath: true, display: false },
    ]);
  });

  it('parses display LaTeX delimited by $$ and \\[...\\]', () => {
    const blockDollar = parseMathText('Formula: $$\\sum_{i=0}^{n} A_i(C)$$');
    expect(blockDollar[1]).toEqual({
      value: '\\sum_{i=0}^{n} A_i(C)',
      isMath: true,
      display: true,
    });

    const bracketBlock = parseMathText('\\[\\frac{a}{b}\\]');
    expect(bracketBlock).toEqual([
      { value: '\\frac{a}{b}', isMath: true, display: true },
    ]);
  });

  it('renders LaTeX inside plain-text answers including inequality signs', () => {
    const rendered = renderMathInHtml('Bound: $x < y$ and $P_{ue}(C, p) \\le \\frac{M-1}{q^n}$');
    expect(rendered).toContain('class="katex"');
    expect(rendered).toContain('Bound: ');
    expect(rendered).not.toContain('$P_{ue}');
  });

  it('renders LaTeX inside rich Tiptap HTML while preserving tags and skipping code blocks', () => {
    const html =
      '<p>The bound is <strong>$P_{ue}(C, p) \\le \\frac{M-1}{q^n}$</strong></p>' +
      '<code>$not_math$</code>' +
      '<ul><li>Inline \\(x^2 + 1\\)</li></ul>';
    const rendered = renderMathInHtml(html);

    expect(rendered).toContain('<strong>');
    expect(rendered).toContain('<ul><li>Inline ');
    expect(rendered).toContain('class="katex"');
    expect(rendered).toContain('<code>$not_math$</code>');
    expect(rendered).not.toContain('$P_{ue}');
  });

  it('wraps display equations in math-display span inside HTML', () => {
    const rendered = renderMathInHtml('<p>$$\\frac{M-1}{q^n}$$</p>');
    expect(rendered).toContain('class="math-display"');
    expect(rendered).toContain('katex-display');
  });

  it('leaves unmarked text alone, even when it looks like math', () => {
    for (const text of ['list.append(x) and a.copy()', 'x = 5', 'snake_case', 'n^2', '\\frac{a}{b}', 'print(nums[1:4])']) {
      expect(parseMathText(text)).toEqual([{ value: text, isMath: false }]);
      expect(renderMathInHtml(`<p>${text}</p>`)).toBe(`<p>${text}</p>`);
    }
  });

  it('renders marked math next to code-like text', () => {
    expect(parseMathText('insert(0, x) is \\(O(n)\\), append(x) is $O(1)$')).toEqual([
      { value: 'insert(0, x) is ', isMath: false },
      { value: 'O(n)', isMath: true, display: false },
      { value: ', append(x) is ', isMath: false },
      { value: 'O(1)', isMath: true, display: false },
    ]);
  });

  it('leaves variables, prices and templates alone', () => {
    const texts = [
      'What do $HOME and $PATH hold?', 'echo $HOME:$PATH', 'cd $HOME/$USER', '$a+$b, $a.$b, $x=$y;$z=1', '"$a" and "$b"',
      'It costs $5 or $10.', '$5-$10, $5,$10', 'US$5 and US$10', '5$ or 10$', '${a}-${b} and ${c}', "$('#a') and $('#b')",
      'What do $? and $! mean?', '$(pwd) and $(ls)', 'if ($a && $b)', 'Only $HOME', '$x\n$',
    ];
    for (const text of texts) expect(parseMathText(text)).toEqual([{ value: text, isMath: false }]);
  });

  it('finds math next to letters, brackets, prices and variables', () => {
    const cases: [string, string[]][] = [
      ['the $n$th item, $k$-th, ($i$), "$j$"', ['n', 'k', 'i', 'j']],
      ['$f$(x) and $O(n)$.', ['f', 'O(n)']],
      ['$ x + 1 $ and $5$', [' x + 1 ', '5']],
      ['It costs $5 for $n$ items', ['n']],
      ['$HOME is found in $O(1)$', ['O(1)']],
      ['$$a$$ then $b$, \\(c\\) and \\[d\\]', ['a', 'b', 'c', 'd']],
      ['时间$O(n)$，空间$O(1)$', ['O(n)', 'O(1)']],
      ['${n \\choose k}$ and $\\{1, 2\\}$', ['{n \\choose k}', '\\{1, 2\\}']],
    ];
    for (const [text, math] of cases) {
      const found = parseMathText(text).filter((segment) => segment.isMath);
      expect(found.map((segment) => segment.value)).toEqual(math);
    }
  });
});
