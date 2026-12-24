// @vitest-environment jsdom
import { beforeEach, expect, test, vi } from 'vitest';
import { bindHeaderActions, renderFullGuide, scrollToCurrent } from './full-guide';
import type { ClickMode, FullGuide } from './types';

const base: FullGuide = {
  hotkeyHint: 'F11 fecha · Clique vai ao passo · Ctrl+clique conclui · Shift+clique conclui até aqui',
  acts: [
    {
      act: 1,
      visits: [
        {
          index: 0,
          zoneName: 'The Riverbank',
          areaLevel: 1,
          steps: [
            { text: 'Siga a estrada', optional: false, reward: null, done: true },
            { text: 'Mate os monstros', optional: false, reward: null, done: true },
          ],
          tips: [],
        },
        {
          index: 1,
          zoneName: 'Clearfell',
          areaLevel: 2,
          steps: [
            { text: 'Pegue o {area:waypoint}', optional: false, reward: null, done: true },
            { text: 'Mate {boss:Beira}', optional: false, reward: '{buff:+30 de Spirit}', done: false },
            { text: '<b>opcional</b>', optional: true, reward: null, done: false },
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
          steps: [{ text: 'Explore', optional: false, reward: null, done: false }],
          tips: [],
        },
      ],
    },
  ],
  cursor: { visit: 1, step: 1 },
  character: 'Bruno',
  update: 'none',
};

let root: HTMLElement;
beforeEach(() => {
  root = document.createElement('div');
});
const render = (
  over: Partial<FullGuide> = {},
  onStep: (v: number, s: number, m: ClickMode) => void = () => {},
  openActs: Map<number, boolean> = new Map(),
) => renderFullGuide(root, { ...base, ...over }, { onStep }, openActs);
const cls = (v: number) => [...root.querySelectorAll(`li[data-visit="${v}"]`)].map((l) => l.className);
const li = (v: number, s: number) => root.querySelector<HTMLElement>(`li[data-visit="${v}"][data-step="${s}"]`)!;
const acts = () => [...root.querySelectorAll<HTMLDetailsElement>('details.ato-sec')];

test('classes vêm de done e do passo atual', () => {
  render();
  expect(cls(0)).toEqual(['feito', 'feito']);
  expect(cls(1)).toEqual(['feito', 'atual', 'opc']);
  expect(cls(2)).toEqual(['']);
});
test('passo concluído à frente aparece feito sem virar atual', () => {
  const g = structuredClone(base);
  g.acts[1].visits[0].steps[0].done = true;
  render({ acts: g.acts });
  expect(cls(2)).toEqual(['feito']);
  expect(cls(1)[1]).toBe('atual');
});
test('visita feita só quando todos os passos estão done', () => {
  render();
  const d = (v: number) => root.querySelector<HTMLDetailsElement>(`details[data-visit="${v}"]`)!;
  expect([d(0).open, d(1).open, d(2).open]).toEqual([false, true, true]);
  expect(d(0).classList.contains('feita')).toBe(true);
  expect(d(1).classList.contains('feita')).toBe(false);
  expect(d(1).classList.contains('atual')).toBe(true);
});
test('atos, nome e nível', () => {
  render();
  expect([...root.querySelectorAll('details.ato-sec > summary')].map((h) => h.textContent)).toEqual(['Ato 1', 'Ato 2']);
  expect(root.querySelector('details[data-visit="1"] .nivel-area')!.textContent).toBe('nível 2');
  expect(root.querySelector('details[data-visit="2"] .nivel-area')).toBeNull();
  expect(root.querySelector('details[data-visit="2"] summary .zona')!.textContent).toBe('G2_9');
});
test('passo opcional leva (OPCIONAL) na frente', () => {
  render();
  const textos = [...root.querySelectorAll('li')].map((l) => l.textContent!);
  expect(textos.filter((t) => t.startsWith('(OPCIONAL) '))).toEqual(['(OPCIONAL) <b>opcional</b>']);
});

test('clique no texto colorido alterna aquele passo', () => {
  const onStep = vi.fn();
  render({}, onStep);
  root.querySelector<HTMLElement>('li[data-visit="1"][data-step="1"] .boss')!.click();
  expect(onStep).toHaveBeenCalledExactlyOnceWith(1, 1, 'go');
});
test('clique vai ao passo; ctrl conclui; shift conclui até aqui', () => {
  const onStep = vi.fn();
  render({}, onStep);
  li(1, 1).dispatchEvent(new MouseEvent('click', { bubbles: true }));
  li(2, 0).dispatchEvent(new MouseEvent('click', { bubbles: true, shiftKey: true }));
  li(2, 0).dispatchEvent(new MouseEvent('click', { bubbles: true, ctrlKey: true }));
  expect(onStep.mock.calls).toEqual([[1, 1, 'go'], [2, 0, 'doneUpTo'], [2, 0, 'done']]);
});
test('re-render não duplica o clique', () => {
  const onStep = vi.fn();
  render({}, onStep);
  render({}, onStep);
  li(0, 0).click();
  expect(onStep).toHaveBeenCalledTimes(1);
});
test('ato do passo atual aberto, os outros recolhidos', () => {
  render();
  expect(acts().map((d) => [d.dataset.act, d.open])).toEqual([['1', true], ['2', false]]);
  expect(acts()[0].querySelector(':scope > summary')!.textContent).toBe('Ato 1');
});
test('ato recolhido pelo leitor continua recolhido após re-render', () => {
  const openActs = new Map<number, boolean>();
  render({}, undefined, openActs);
  acts()[0].querySelector('summary')!.click();
  render({}, undefined, openActs);
  expect(acts()[0].open).toBe(false);
  render({ cursor: { visit: 2, step: 0 } }, undefined, openActs);
  expect(acts().map((d) => d.open)).toEqual([false, true]);
});
test('rota toda concluída: último ato aberto', () => {
  const g = structuredClone(base);
  for (const a of g.acts) for (const v of a.visits) for (const s of v.steps) s.done = true;
  render({ acts: g.acts, cursor: { visit: 2, step: 0 } });
  expect(acts().map((d) => d.open)).toEqual([false, true]);
  expect(cls(2)).toEqual(['feito']);
});
test('marcação e HTML literal', () => {
  render();
  const li = root.querySelector('li[data-visit="1"][data-step="2"]')!;
  expect(li.querySelector('b')).toBeNull();
  expect(li.textContent).toBe('(OPCIONAL) <b>opcional</b>');
  expect(root.querySelector('details[data-visit="1"] .prox')!.textContent).toBe('Dica: venda itens');
});
test('cabeçalho', () => {
  render({ character: null });
  expect(root.querySelector('.cab .ato')!.textContent).toBe('sem personagem');
});
test('aviso de clique', () => {
  render();
  expect(root.querySelector('.dica-clique')!.textContent).toBe('Clique põe o guia no passo; Ctrl+clique conclui; Shift+clique conclui este e os anteriores.');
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
  expect([b.textContent, b.title, b.type]).toEqual(['✕', 'Fechar', 'button']);
});
test('fechar por delegação sobrevive a re-render sem duplicar', () => {
  const onClose = vi.fn();
  bindHeaderActions(root, { onClose, onUpdate: () => {} });
  render();
  render();
  root.querySelector<HTMLElement>('.cab button.fechar')!.click();
  expect(onClose).toHaveBeenCalledTimes(1);
});

test('recompensa no guia completo', () => {
  render();
  const r = root.querySelector('li[data-visit="1"][data-step="1"] .recompensa')!;
  expect(r.textContent).toBe('Recompensa: +30 de Spirit');
});

test('legenda fixa no fim, também sem atos', () => {
  render();
  expect(root.lastElementChild!.className).toBe('rodape');
  expect(root.lastElementChild!.textContent).toBe('F11 fecha · Clique vai ao passo · Ctrl+clique conclui · Shift+clique conclui até aqui');
  render({ acts: [] });
  expect(root.lastElementChild!.className).toBe('rodape');
});

test('sem atualização, nada aparece', () => {
  render();
  expect(root.querySelector('.atualizacao')).toBeNull();
});
test('rota nova mostra o botão, também sem atos', () => {
  for (const over of [{}, { acts: [] }]) {
    render({ update: 'available', ...over });
    expect(root.querySelector('.atualizacao')!.textContent).toContain('Há uma versão nova dos guias.');
    expect(root.querySelector('button.atualizar')!.textContent).toBe('Atualizar guias');
  }
});
test('durante a atualização o botão fica desligado', () => {
  render({ update: 'applying' });
  const b = root.querySelector<HTMLButtonElement>('button.atualizar')!;
  expect([b.disabled, b.textContent]).toEqual([true, 'Atualizando…']);
});
test('falha permite tentar de novo', () => {
  render({ update: 'failed' });
  expect(root.querySelector('.atualizacao')!.textContent).toContain('Não foi possível atualizar os guias.');
  expect(root.querySelector<HTMLButtonElement>('button.atualizar')!.disabled).toBe(false);
});
test('o clique chama onUpdate uma vez, mesmo após re-render', () => {
  const onUpdate = vi.fn();
  bindHeaderActions(root, { onClose: () => {}, onUpdate });
  render({ update: 'available' });
  render({ update: 'available' });
  root.querySelector<HTMLButtonElement>('button.atualizar')!.click();
  expect(onUpdate).toHaveBeenCalledTimes(1);
});
