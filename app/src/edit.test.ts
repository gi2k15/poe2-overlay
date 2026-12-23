// @vitest-environment jsdom
import { beforeEach, expect, test, vi } from 'vitest';
import { applyAppearance, setEditMode } from './edit';

let root: HTMLElement;
const s = { appearance: { opacity: 0.82, fontSize: 14, fontFamily: 'Inter' }, characters: ['A', 'B'], current: 'A' as string | null };
const mkcb = () => ({ onAppearance: vi.fn(), onSelectCharacter: vi.fn(), onStartMove: vi.fn(), onStartResize: vi.fn() });
let cb = mkcb();

beforeEach(() => {
  document.body.innerHTML = '<div id="guia" class="guia"><p>conteúdo</p></div>';
  root = document.getElementById('guia')!;
  cb = mkcb();
});

test('entra e sai do modo', () => {
  setEditMode(root, true, s, cb);
  expect(root.querySelector('.barra')).not.toBeNull();
  expect(root.querySelector('.alca')).not.toBeNull();
  expect(root.classList.contains('edicao')).toBe(true);
  setEditMode(root, false, s, cb);
  expect(root.querySelector('.barra, .alca')).toBeNull();
  expect(root.classList.contains('edicao')).toBe(false);
});

test('é idempotente', () => {
  setEditMode(root, true, s, cb);
  setEditMode(root, true, s, cb);
  expect(root.querySelectorAll('.barra').length).toBe(1);
  expect(root.querySelectorAll('.alca').length).toBe(1);
});

test('opacidade chama o callback', () => {
  setEditMode(root, true, s, cb);
  const r = root.querySelector<HTMLInputElement>('input[type=range]')!;
  expect(r.min).toBe('30');
  expect(r.max).toBe('100');
  expect(r.value).toBe('82');
  r.value = '50';
  r.dispatchEvent(new Event('input', { bubbles: true }));
  expect(cb.onAppearance).toHaveBeenCalledWith({ opacity: 0.5, fontSize: 14 });
});

const q = (sel: string) => root.querySelector<HTMLButtonElement>(sel)!;

test('botões da fonte respeitam 10..24 e acumulam cliques', () => {
  setEditMode(root, true, s, cb);
  q('.fonte-mais').click();
  q('.fonte-mais').click();
  expect(cb.onAppearance).toHaveBeenLastCalledWith({ opacity: 0.82, fontSize: 16 });
  expect(q('.fonte-valor').textContent).toBe('16');
  setEditMode(root, true, { ...s, appearance: { ...s.appearance, fontSize: 24 } }, cb);
  expect(q('.fonte-mais').disabled).toBe(true);
  setEditMode(root, true, { ...s, appearance: { ...s.appearance, fontSize: 10 } }, cb);
  expect(q('.fonte-menos').disabled).toBe(true);
});

test('chegar ao limite desabilita o botão e voltar o reabilita', () => {
  setEditMode(root, true, { ...s, appearance: { ...s.appearance, fontSize: 23 } }, cb);
  q('.fonte-mais').click();
  expect(q('.fonte-mais').disabled).toBe(true);
  q('.fonte-menos').click();
  expect(q('.fonte-mais').disabled).toBe(false);
  expect(cb.onAppearance).toHaveBeenLastCalledWith({ opacity: 0.82, fontSize: 23 });
});

test('personagens são botões; o atual fica marcado e não dispara', () => {
  setEditMode(root, true, s, cb);
  const b = [...root.querySelectorAll<HTMLButtonElement>('.personagens .personagem')];
  expect(b.map((x) => [x.textContent, x.getAttribute('aria-pressed')])).toEqual([['A', 'true'], ['B', 'false']]);
  b[0].click();
  expect(cb.onSelectCharacter).not.toHaveBeenCalled();
  b[1].click();
  expect(cb.onSelectCharacter).toHaveBeenCalledWith('B');
});

test('sem personagem atual mostra o aviso', () => {
  setEditMode(root, true, { ...s, current: null }, cb);
  expect(root.querySelector('.personagens')!.textContent).toContain('(sem personagem)');
  expect(root.querySelector('[aria-pressed="true"]')).toBeNull();
});

test('nenhum controle pede teclado ou popup nativo', () => {
  setEditMode(root, true, s, cb);
  expect(root.querySelector('select, input:not([type=range])')).toBeNull();
});

test('alça e barra', () => {
  setEditMode(root, true, s, cb);
  root.querySelector('.alca')!.dispatchEvent(new MouseEvent('mousedown', { bubbles: true }));
  expect(cb.onStartResize).toHaveBeenCalledTimes(1);
  expect(cb.onStartMove).not.toHaveBeenCalled();
  root.querySelector('.barra')!.dispatchEvent(new MouseEvent('mousedown', { bubbles: true }));
  expect(cb.onStartMove).toHaveBeenCalledTimes(1);
  root.querySelector('input')!.dispatchEvent(new MouseEvent('mousedown', { bubbles: true }));
  root.querySelector('.personagens')!.dispatchEvent(new MouseEvent('mousedown', { bubbles: true }));
  expect(cb.onStartMove).toHaveBeenCalledTimes(1);
});

test('applyAppearance mantém a lista de fontes sem aspas globais', () => {
  applyAppearance(root, { opacity: 0.5, fontSize: 16, fontFamily: 'Inter, Noto Sans, sans-serif' });
  expect(root.style.fontFamily).toBe('Inter, Noto Sans, sans-serif');
});

test('applyAppearance', () => {
  applyAppearance(root, { opacity: 0.5, fontSize: 16, fontFamily: 'Inter' });
  expect(root.style.getPropertyValue('--op')).toBe('0.5');
  expect(root.style.fontSize).toBe('16px');
  expect(root.style.fontFamily).toContain('Inter');
});
