// @vitest-environment jsdom
import { describe, expect, it } from 'vitest';
import { renderMathInHtml } from '../../components/common/MathText';
import { cardCode, cardFrontText, cardTextToHtml } from '../cardText';

describe('cardTextToHtml', () => {
  it('never lets HTML through', () => {
    const attacks = ['<img src=x onerror=alert(1)>', '`<script>x</script>`', '**<b onclick="x">**', '```\n</code><script>x\n```', '- <svg onload=x>', '- a\n  - <svg onload=x>', '$<img src=x onerror=x>$'];
    for (const attack of attacks) {
      const shown = document.createElement('div');
      shown.innerHTML = renderMathInHtml(cardTextToHtml(attack));
      expect(shown.querySelector('img, script, b, svg[onload], [onclick], [onerror]')).toBeNull();
    }
  });

  it('formats code, bold and lists', () => {
    expect(cardTextToHtml('Use **`append`**:\n- one\n- two\n\n1. first\n2. second')).toBe(
      '<p>Use <strong><code>append</code></strong>:</p><ul><li>one</li><li>two</li></ul><ol><li>first</li><li>second</li></ol>'
    );
  });

  it('keeps nested lists nested', () => {
    const cases: [string, string][] = [
      // Two, three or four spaces, or a tab
      ...['  ', '   ', '    ', '\t'].map((indent): [string, string] => [
        `1. a\n${indent}- x\n${indent}- y\n2. b`,
        '<ol><li>a<ul><li>x</li><li>y</li></ul></li><li>b</li></ol>',
      ]),
      ['- a\n  - b\n    - c\n  - d\n- e', '<ul><li>a<ul><li>b<ul><li>c</li></ul></li><li>d</li></ul></li><li>e</li></ul>'],
      ['- a\n    - b\n  - c', '<ul><li>a<ul><li>b</li><li>c</li></ul></li></ul>'],
      ['- a\n  - b\n    - c\nend', '<ul><li>a<ul><li>b<ul><li>c</li></ul></li></ul></li></ul><p>end</p>'],
      // A different kind of list on the same level
      ['- a\n  - b\n  1. c\n- d', '<ul><li>a<ul><li>b</li></ul><ol><li>c</li></ol></li><li>d</li></ul>'],
      ['p\n- a\n1. b', '<p>p</p><ul><li>a</li></ul><ol><li>b</li></ol>'],
      // Not nested: a whole list that is indented, and numbers aligned on the right
      ['  - a\n  - b\n- c', '<ul><li>a</li><li>b</li><li>c</li></ul>'],
      [' 9. a\n10. b\n 11. c', '<ol><li>a</li><li>b</li><li>c</li></ol>'],
      ['- a\n\n  - **b**\n\n- `c`', '<ul><li>a<ul><li><strong>b</strong></li></ul></li><li><code>c</code></li></ul>'],
    ];
    for (const [text, html] of cases) expect(cardTextToHtml(text)).toBe(html);
  });

  it('keeps code blocks exactly as written', () => {
    expect(cardTextToHtml('Like this:\n```python\ndef f(**kw):\n    return "$a$" < 2\n\n- x\n```\nDone')).toBe(
      '<p>Like this:</p><pre><code>def f(**kw):\n    return &quot;$a$&quot; &lt; 2\n\n- x</code></pre><p>Done</p>'
    );
  });

  it('leaves operators alone and keeps math renderable', () => {
    expect(cardTextToHtml('2 ** 3 ** 4 and *args')).toBe('<p>2 ** 3 ** 4 and *args</p>');
    const rendered = renderMathInHtml(cardTextToHtml('Bound: $x < y$, cost `$HOME`'));
    expect(rendered).toContain('class="katex"');
    expect(rendered).toContain('<code>$HOME</code>');
  });

  it('formats code and bold between variables', () => {
    expect(cardTextToHtml('$HOME is **not** `$PATH`')).toBe('<p>$HOME is <strong>not</strong> <code>$PATH</code></p>');
  });

  it('separates paragraphs but keeps single line breaks', () => {
    expect(cardTextToHtml('a\nb\r\n\r\nc')).toBe('<p>a\nb</p><p>c</p>');
  });
});

describe('double stars', () => {
  it('are kept when they are code', () => {
    const code = [
      'f(*args, **kwargs) and g(**opts)',
      '2**3 and 4**5',
      'x**2 + y**2 = z**2',
      '(a)**(b) or x[i]**(n) or y[i]**n',
      '{**a, **b} or {**a,**b} or dict(**a)**2',
      'src/**/*.ts and test/**/*.ts, or a/**, b/**',
      'int **p, char **q; int **',
      'The password is *****',
      '2 ** 3 ** 2',
      '**kwargs',
    ];
    for (const text of code) {
      expect(cardFrontText(text)).toBe(text);
      const shown = document.createElement('div');
      shown.innerHTML = cardTextToHtml(text);
      expect(shown.textContent).toBe(text);
      expect(shown.querySelector('strong')).toBeNull();
    }
    expect(cardFrontText('What does **kwargs do, and `**`?')).toBe('What does **kwargs do, and **?');
  });

  it('still make text bold', () => {
    const cases: [string, string][] = [
      ['**Bold**', '<strong>Bold</strong>'],
      ['(**one**, **two words**).', '(<strong>one</strong>, <strong>two words</strong>).'],
      ['**Time**/**Space**: **O(n)**!', '<strong>Time</strong>/<strong>Space</strong>: <strong>O(n)</strong>!'],
      ['"**a**"—**b**', '&quot;<strong>a</strong>&quot;—<strong>b</strong>'],
      ['这是**粗体**文字', '这是<strong>粗体</strong>文字'],
      ['**use `a**b` here**', '<strong>use <code>a**b</code> here</strong>'],
      ['***both***', '<strong>*both*</strong>'],
      ['2**3 is **8**', '2**3 is <strong>8</strong>'],
      ['Pass **kwargs or **nothing** here', 'Pass **kwargs or <strong>nothing</strong> here'],
      ['f(**kw) is **not** g(**kw)', 'f(**kw) is <strong>not</strong> g(**kw)'],
    ];
    for (const [text, html] of cases) expect(cardTextToHtml(text)).toBe(`<p>${html}</p>`);
  });
});

describe('cardFrontText', () => {
  it('removes code and bold marks but keeps math and operators', () => {
    expect(cardFrontText('What does **`list.append(x)`** do in $O(1)$?')).toBe('What does list.append(x) do in $O(1)$?');
    expect(cardFrontText('What is 2 ** 3 ** 2?')).toBe('What is 2 ** 3 ** 2?');
  });
});

describe('cardCode', () => {
  it('removes a surrounding fence and blank lines but keeps indentation', () => {
    expect(cardCode('```python\nfor x in xs:\n    print(x)\n```\n')).toBe('for x in xs:\n    print(x)');
    expect(cardCode('\n  \n    a = 1\r\n    b = 2\n\n')).toBe('    a = 1\n    b = 2');
  });

  it('leaves backticks inside the code alone', () => {
    const code = 'const s = `a ${b}`;\nconst f = "```";';
    expect(cardCode(code)).toBe(code);
  });
});
