import { readFileSync } from 'node:fs';
import { expect, test } from 'vitest';

const css = (f: string) => readFileSync(new URL(`./${f}`, import.meta.url), 'utf8');
const rule = (src: string, sel: string) => {
  const m = src.match(new RegExp(`(?:^|\\})\\s*${sel.replace(/[.>]/g, '\\$&')}\\s*\\{([^}]*)\\}`, 'm'));
  return m ? m[1] : '';
};

test('rodapé preso à base nas duas janelas', () => {
  const base = css('styles.css');
  const r = rule(base, '.guia > .rodape');
  expect(r).toContain('position: sticky');
  expect(r).toContain('bottom: 0');
  expect(r).toContain('margin-top: auto');
  expect(rule(base, '.guia')).toContain('flex-direction: column');
  expect(rule(css('full.css'), '.completo > .rodape')).toMatch(/background:\s*#141414/);
});

test('a barra de edição não encolhe em janelas baixas (os botões cairiam sobre o texto)', () => {
  expect(rule(css('styles.css'), '.barra')).toContain('flex-shrink: 0');
});

test('janela do mapa: imagem inteira, rodapé cinza e entrada no build', () => {
  const map = css('map.css');
  expect(rule(map, '.mapa img')).toContain('object-fit: contain');
  expect(rule(map, '.mapa > .rodape')).toContain('color: #999999');
  expect(css('../vite.config.ts')).toContain('map.html');
});
