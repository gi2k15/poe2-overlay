// @vitest-environment jsdom
import { beforeEach, expect, test } from 'vitest';
import { renderGuide } from './guide';
import type { GuideView } from './types';

const base: GuideView = {
  zoneName: 'Clearfell',
  act: 1,
  stepIndex: 2,
  stepCount: 5,
  areaLevel: 3,
  charLevel: 5,
  character: 'Bruno',
  characters: ['Bruno'],
  offRoute: null,
  steps: [
    { text: 'Pegue o {area:waypoint}', optional: false, reward: null, done: true },
    { text: 'Siga a estrada', optional: false, reward: null, done: true },
    { text: 'Mate {boss:Beira}', optional: false, reward: '{buff:+10% frio} <b>x</b>', done: false },
    { text: 'Opcional: limpe o acampamento', optional: true, reward: null, done: false },
    { text: 'Saia para {area:The Grelwood}', optional: false, reward: null, done: false },
  ],
  tips: ['venda os itens azuis'],
  sourcesLabel: 'dados: poe2wiki',
  hotkeyHint: 'Alt+↓ avança',
  notice: null,
};

let root: HTMLElement;
beforeEach(() => {
  root = document.createElement('div');
});
const render = (over: Partial<GuideView> = {}) => renderGuide(root, { ...base, ...over });
const q = (s: string) => root.querySelector(s)!;
const lis = () => [...root.querySelectorAll('li')];

test('cabeçalho', () => {
  render();
  expect(q('.zona').textContent).toBe('Clearfell');
  expect(q('.ato').textContent).toBe('Ato 1 · passo 3/5');
});

test('classes dos passos vêm de done', () => {
  render();
  expect(lis().map((l) => l.className)).toEqual(['feito', 'feito', 'atual', 'opc', '']);
  render({ steps: base.steps.map((s, i) => ({ ...s, done: i === 4 })), stepIndex: 0 });
  expect(lis().map((l) => l.className)).toEqual(['atual', '', '', 'opc', 'feito']);
});

test('marcação dentro do passo', () => {
  render();
  expect(lis()[2].querySelector('span.boss')).not.toBeNull();
});

test('níveis ao lado do nome do mapa', () => {
  render();
  expect(q('.titulo').textContent).toBe('Clearfell (3/5)');
  expect(q('.niveis .acima').textContent).toBe('5');
});

test('cor do nível do personagem: verde abaixo, normal igual, vermelho acima', () => {
  render({ charLevel: 2 });
  expect(q('.niveis span').className).toBe('abaixo');
  render({ charLevel: 3 });
  expect(q('.niveis span').className).toBe('');
  render({ charLevel: 4 });
  expect(q('.niveis span').className).toBe('acima');
});

test('nível parcial ou ausente', () => {
  render({ charLevel: null });
  expect(q('.titulo').textContent).toBe('Clearfell (3/?)');
  render({ areaLevel: null });
  expect(q('.titulo').textContent).toBe('Clearfell (?/5)');
  render({ areaLevel: null, charLevel: null });
  expect(q('.titulo').textContent).toBe('Clearfell');
});

test('fora da rota', () => {
  render({ offRoute: 'Abyss_Hub' });
  expect(q('.fora').textContent).toContain('fora da rota: Abyss_Hub');
  render();
  expect(root.querySelector('.fora')).toBeNull();
});

test('dica, rodapé e aviso', () => {
  render({ notice: 'Client.txt não encontrado' });
  expect(q('.prox').textContent).toBe('Dica: venda os itens azuis');
  expect(q('.rodape').children[0].textContent).toBe('Alt+↓ avança');
  expect(q('.rodape').children[1].textContent).toBe('dados: poe2wiki');
  expect(q('.aviso').textContent).toBe('Client.txt não encontrado');
  render({ tips: [] });
  expect(root.querySelector('.prox')).toBeNull();
  expect(root.querySelector('.aviso')).toBeNull();
});

test('dica com marcação vira span colorido e HTML não é interpretado', () => {
  render({ tips: ['Fale com {quest:Renly} <b>agora</b>'] });
  const prox = q('.prox');
  expect(prox.textContent).toBe('Dica: Fale com Renly <b>agora</b>');
  expect(prox.querySelector('span.quest')!.textContent).toBe('Renly');
  expect(prox.querySelector('b')).toBeNull();
});

test('re-render substitui o conteúdo', () => {
  render();
  render();
  expect(root.querySelectorAll('.cab').length).toBe(1);
});

test('recompensa abaixo do texto, com marcação e sem HTML', () => {
  render();
  const r = lis()[2].querySelector('.recompensa')!;
  expect(r.textContent).toBe('Recompensa: +10% frio <b>x</b>');
  expect(r.querySelector('span.buff')!.textContent).toBe('+10% frio');
  expect(r.querySelector('b')).toBeNull();
  expect(lis()[0].querySelector('.recompensa')).toBeNull();
});

test('passo opcional leva (OPCIONAL) na frente, também quando é o atual ou está feito', () => {
  const opc = { text: 'Mate {boss:Areagne}', optional: true, reward: null, done: false };
  render({ steps: [opc, { ...opc, done: true }, { ...opc, optional: false }], stepIndex: 0 });
  expect(lis().map((l) => l.textContent)).toEqual(['(OPCIONAL) Mate Areagne', '(OPCIONAL) Mate Areagne', 'Mate Areagne']);
});

test('rodapé é o último nó, depois do aviso', () => {
  render({ notice: 'x' });
  expect(root.lastElementChild!.className).toBe('rodape');
  expect(root.querySelector('.aviso')!.nextElementSibling!.className).toBe('rodape');
});
