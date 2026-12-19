// @vitest-environment jsdom
import { beforeEach, expect, test, vi } from 'vitest';
import { bindHeaderActions, renderFullGuide, scrollToCurrent } from './full-guide';
import type { FullGuide } from './types';

const base: FullGuide = {
  acts: [
    {
      act: 1,
      visits: [
        {
          index: 0,
          zoneName: 'The Riverbank',
          areaLevel: 1,
          steps: [
            { text: 'Siga a estrada', optional: false, reward: null },
            { text: 'Mate os monstros', optional: false, reward: null },
          ],
          tips: [],
        },
        {
          index: 1,
          zoneName: 'Clearfell',
          areaLevel: 2,
          steps: [
            { text: 'Pegue o {area:waypoint}', optional: false, reward: null },
            { text: 'Mate {boss:Beira}', optional: false, reward: '{buff:+30 de Spirit}' },
            { text: '<b>opcional</b>', optional: true, reward: null },
          ],
          tips: ['venda {quest:itens}'],
        },
      ],
    },
    {
      act: 2,
      visits: [
        {
          index: 2,
          zoneName: 'G2_9',
          areaLevel: null,
          steps: [{ text: 'Explore', optional: false, reward: null }],
          tips: [],
        },
      ],
    },
  ],
  cursor: { visit: 1, step: 1 },
  character: 'Bruno',
};

let root: HTMLElement;
beforeEach(() => {
  root = document.createElement('div');
});
const render = (over: Partial<FullGuide> = {}, onGoto: (v: number, s: number) => void = () => {}) =>
  renderFullGuide(root, { ...base, ...over }, onGoto);

test('marca feito, atual e opcional pela posição', () => {
  render();
  const cls = (v: number) => [...root.querySelectorAll(`li[data-visit="${v}"]`)].map((l) => l.className);
  expect(cls(0)).toEqual(['feito', 'feito']);
  expect(cls(1)).toEqual(['feito', 'atual', 'opc']);
  expect(cls(2)).toEqual(['']);
});
test('visitas feitas recolhidas, atual e futuras abertas', () => {
  render();
  const d = (v: number) => root.querySelector<HTMLDetailsElement>(`details[data-visit="${v}"]`)!;
  expect([d(0).open, d(1).open, d(2).open]).toEqual([false, true, true]);
  expect(d(0).classList.contains('feita')).toBe(true);
  expect(d(1).classList.contains('atual')).toBe(true);
});
test('atos, nome e nível', () => {
  render();
  expect([...root.querySelectorAll('section.ato-sec h2')].map((h) => h.textContent)).toEqual(['Ato 1', 'Ato 2']);
  expect(root.querySelector('details[data-visit="1"] .nivel-area')!.textContent).toBe('nível 2');
  expect(root.querySelector('details[data-visit="2"] .nivel-area')).toBeNull();
  expect(root.querySelector('details[data-visit="2"] summary .zona')!.textContent).toBe('G2_9');
});
test('clique no texto colorido move para aquele passo', () => {
  const onGoto = vi.fn();
  render({}, onGoto);
  root.querySelector<HTMLElement>('li[data-visit="1"][data-step="1"] .boss')!.click();
  expect(onGoto).toHaveBeenCalledExactlyOnceWith(1, 1);
});
test('re-render não duplica o clique', () => {
  const onGoto = vi.fn();
  render({}, onGoto);
  render({}, onGoto);
  root.querySelector<HTMLElement>('li[data-visit="0"][data-step="0"]')!.click();
  expect(onGoto).toHaveBeenCalledTimes(1);
});
test('marcação e HTML literal', () => {
  render();
  const li = root.querySelector('li[data-visit="1"][data-step="2"]')!;
  expect(li.querySelector('b')).toBeNull();
  expect(li.textContent).toBe('<b>opcional</b>');
  expect(root.querySelector('details[data-visit="1"] .prox')!.textContent).toBe('Dica: venda itens');
});
test('cabeçalho e aviso de clique', () => {
  render({ character: null });
  expect(root.querySelector('.cab .ato')!.textContent).toBe('sem personagem');
  expect(root.querySelector('.dica-clique')!.textContent).toBe('Clique num passo para marcar “estou aqui”.');
});
test('rota sem atos mostra aviso', () => {
  render({ acts: [] });
  expect(root.querySelector('.aviso')!.textContent).toBe('A rota ainda não tem atos.');
  expect(root.querySelector('li')).toBeNull();
});
test('scrollToCurrent centraliza o passo atual', () => {
  const spy = vi.fn();
  const original = Element.prototype.scrollIntoView;
  Element.prototype.scrollIntoView = spy; // jsdom não implementa
  try {
    render();
    scrollToCurrent(root);
  } finally {
    Element.prototype.scrollIntoView = original;
  }
  expect(spy).toHaveBeenCalledWith({ block: 'center' });
  expect(spy.mock.contexts[0]).toBe(root.querySelector('li.atual'));
});

test('botão fechar no cabeçalho, só com textContent', () => {
  render();
  const b = root.querySelector<HTMLButtonElement>('.cab button.fechar')!;
  expect([b.textContent, b.title, b.type]).toEqual(['✕', 'Fechar (F8)', 'button']);
});
test('arrastar e fechar por delegação sobrevivem a re-render sem duplicar', () => {
  const onStartMove = vi.fn();
  const onClose = vi.fn();
  bindHeaderActions(root, { onStartMove, onClose });
  render();
  render();
  const down = (n: Element) => n.dispatchEvent(new MouseEvent('mousedown', { bubbles: true, button: 0 }));
  down(root.querySelector('.cab .zona')!);
  expect(onStartMove).toHaveBeenCalledTimes(1);
  down(root.querySelector('.cab button.fechar')!);
  down(root.querySelector('details')!);
  expect(onStartMove).toHaveBeenCalledTimes(1);
  root.querySelector<HTMLElement>('.cab button.fechar')!.click();
  expect(onClose).toHaveBeenCalledTimes(1);
});

test('recompensa no guia completo', () => {
  render();
  const r = root.querySelector('li[data-visit="1"][data-step="1"] .recompensa')!;
  expect(r.textContent).toBe('Recompensa: +30 de Spirit');
});
