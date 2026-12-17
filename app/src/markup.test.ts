// @vitest-environment jsdom
import { expect, test } from 'vitest';
import { parseMarkup, renderMarkup } from './markup';

test('texto simples', () =>
  expect(parseMarkup('Siga em frente')).toEqual([{ kind: null, text: 'Siga em frente' }]));

test('várias marcações', () =>
  expect(parseMarkup('Mate {boss:Beira} → {buff:+10% frio}')).toEqual([
    { kind: null, text: 'Mate ' },
    { kind: 'boss', text: 'Beira' },
    { kind: null, text: ' → ' },
    { kind: 'buff', text: '+10% frio' },
  ]));

test('malformed_markup_is_literal', () => {
  expect(parseMarkup('{boss:Beira')).toEqual([{ kind: null, text: '{boss:Beira' }]);
  expect(parseMarkup('{xyz:a}')).toEqual([{ kind: null, text: '{xyz:a}' }]);
});

test('html_is_never_interpreted', () => {
  const f = renderMarkup('<img src=x onerror=alert(1)> {area:<b>A</b>}');
  const d = document.createElement('div');
  d.append(f);
  expect(d.querySelector('img,b')).toBeNull();
  expect(d.querySelector('span.area')!.textContent).toBe('<b>A</b>');
});
