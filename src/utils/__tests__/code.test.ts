// @vitest-environment jsdom
import { describe, expect, it } from 'vitest';
import { dedent, htmlDecode } from '../code';

describe('htmlDecode', () => {
  it('decodes stored quotes and comparison operators', () => {
    expect(htmlDecode('git commit -m &quot;msg&quot;')).toBe('git commit -m "msg"');
    expect(htmlDecode('a &lt; b &amp;&amp; c')).toBe('a < b && c');
  });

  it('keeps leading indentation', () => {
    expect(htmlDecode('    seen = {}\n    for w in words:')).toBe('    seen = {}\n    for w in words:');
  });

  it('keeps tags that belong to the code', () => {
    expect(htmlDecode('&lt;div&gt;hi&lt;/div&gt;')).toBe('<div>hi</div>');
    expect(htmlDecode('<div>hi</div>')).toBe('<div>hi</div>');
  });
});

describe('dedent', () => {
  it('removes shared indentation and keeps relative indentation', () => {
    expect(dedent('    seen = {}\n    for w in words:\n        add(w)')).toBe('seen = {}\nfor w in words:\n    add(w)');
  });

  it('ignores blank lines when finding the shared indent', () => {
    expect(dedent('  a\n\n  b')).toBe('a\n\nb');
  });

  it('leaves code that starts at the margin unchanged', () => {
    const code = 'def f():\n    return 1';
    expect(dedent(code)).toBe(code);
  });

  it('handles tabs and empty input', () => {
    expect(dedent('\ta\n\t\tb')).toBe('a\n\tb');
    expect(dedent('')).toBe('');
  });
});
