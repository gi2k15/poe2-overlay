import { readFileSync } from 'node:fs';
import { expect, test } from 'vitest';
import { PALETTE, contrastRatio } from './palette';

test('cores exatas do spec', () =>
  expect(PALETTE).toMatchObject({
    texto: '#FFFFFF',
    buff: '#7CFC8A',
    quest: '#FFD75F',
    area: '#6FD3FF',
    boss: '#FF8A8A',
    trial: '#D7A8FF',
    opcional: '#B8B8B8',
    dica: '#FFB86B',
  }));

test.each(Object.entries(PALETTE))('%s tem contraste >= 7:1 sobre preto', (_, c) =>
  expect(contrastRatio(c, '#000000')).toBeGreaterThanOrEqual(7));

test('contraste conhecido', () => {
  expect(contrastRatio('#FFFFFF', '#000000')).toBeCloseTo(21, 1);
  expect(contrastRatio('#777777', '#000000')).toBeLessThan(7);
});

test('styles.css usa as mesmas cores', () => {
  const css = readFileSync(new URL('./styles.css', import.meta.url), 'utf8');
  for (const [token, hex] of Object.entries(PALETTE)) {
    const m = css.match(new RegExp(`--${token}:\\s*(#[0-9a-fA-F]{6})`));
    expect(m, `--${token} ausente`).not.toBeNull();
    expect(m![1].toLowerCase()).toBe(hex.toLowerCase());
  }
});
