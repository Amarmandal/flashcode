// @vitest-environment jsdom
import { describe, expect, it } from 'vitest';
import { renderMathInHtml } from '../../components/common/MathText';
import { cardCode, cardFrontText, cardTextToHtml } from '../cardText';

describe('cardTextToHtml', () => {
  it('never lets HTML through', () => {
    const attacks = ['<img src=x onerror=alert(1)>', '`<script>x</script>`', '**<b onclick="x">**', '```\n</code><script>x\n```', '- <svg onload=x>', '$<img src=x onerror=x>$'];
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

  it('separates paragraphs but keeps single line breaks', () => {
    expect(cardTextToHtml('a\nb\r\n\r\nc')).toBe('<p>a\nb</p><p>c</p>');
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
