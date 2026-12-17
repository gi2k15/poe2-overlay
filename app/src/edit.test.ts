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

test('fonte chama o callback', () => {
  setEditMode(root, true, s, cb);
  const n = root.querySelector<HTMLInputElement>('input[type=number]')!;
  expect(n.min).toBe('10');
  expect(n.max).toBe('24');
  n.value = '16';
  n.dispatchEvent(new Event('input', { bubbles: true }));
  expect(cb.onAppearance).toHaveBeenCalledWith({ opacity: 0.82, fontSize: 16 });
});

test('seletor de personagem', () => {
  setEditMode(root, true, s, cb);
  const sel = root.querySelector<HTMLSelectElement>('select')!;
  expect([...sel.options].map((o) => o.value)).toEqual(['A', 'B']);
  expect(sel.value).toBe('A');
  sel.value = 'B';
  sel.dispatchEvent(new Event('change', { bubbles: true }));
  expect(cb.onSelectCharacter).toHaveBeenCalledWith('B');
});

test('personagem anônimo mostra opção desabilitada', () => {
  setEditMode(root, true, { ...s, current: null }, cb);
  const sel = root.querySelector<HTMLSelectElement>('select')!;
  const o = sel.options[0];
  expect(o.textContent).toBe('(sem personagem)');
  expect(o.disabled).toBe(true);
  expect(sel.selectedIndex).toBe(0);
});

test('alça e barra', () => {
  setEditMode(root, true, s, cb);
  root.querySelector('.alca')!.dispatchEvent(new MouseEvent('mousedown', { bubbles: true }));
  expect(cb.onStartResize).toHaveBeenCalledTimes(1);
  expect(cb.onStartMove).not.toHaveBeenCalled();
  root.querySelector('.barra')!.dispatchEvent(new MouseEvent('mousedown', { bubbles: true }));
  expect(cb.onStartMove).toHaveBeenCalledTimes(1);
  root.querySelector('input')!.dispatchEvent(new MouseEvent('mousedown', { bubbles: true }));
  root.querySelector('select')!.dispatchEvent(new MouseEvent('mousedown', { bubbles: true }));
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
