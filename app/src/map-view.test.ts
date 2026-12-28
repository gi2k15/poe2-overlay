// @vitest-environment jsdom
import { beforeEach, expect, test, vi } from 'vitest';
import { createMapView } from './map-view';
import type { MapPayload } from './types';

const base: MapPayload = {
  revision: 1,
  visible: true,
  editMode: false,
  opacity: 1,
  index: 0,
  count: 2,
  hotkey: 'Alt+→',
  credit: 'PoL2 (Kami-Guru) / Lolcohol',
  outdated: true,
  status: 'ready',
  imagePath: '/cache/meus mapas/G1_4.png',
};

let root: HTMLElement;
let onPaint: ReturnType<typeof vi.fn<() => void>>;
let render: (p: MapPayload) => void;
let revision: number;
beforeEach(() => {
  root = document.createElement('div');
  root.className = 'mapa';
  onPaint = vi.fn<() => void>();
  render = createMapView(root, (p) => 'asset:' + p, onPaint);
  revision = 0;
});
const show = (over: Partial<MapPayload> = {}) => render({ ...base, revision: ++revision, ...over });

const imgs = () => root.querySelectorAll('img');
const img = () => root.querySelector('img')!;
const lines = () => [...root.querySelectorAll('.rodape > *')].map((n) => n.textContent);

test('ready', () => {
  show();
  expect(img().getAttribute('src')).toBe('asset:/cache/meus mapas/G1_4.png');
  expect(lines()).toEqual(['Layout 1/2 · Alt+→', 'pré-1.0, pode divergir · PoL2 (Kami-Guru) / Lolcohol']);
});

test('one image', () => {
  show({ count: 1, outdated: false });
  expect(lines()).toEqual(['Layout 1/1', 'PoL2 (Kami-Guru) / Lolcohol']);
});

test('loading', () => {
  show({ status: 'loading', imagePath: null });
  expect(root.textContent).toContain('baixando mapa…');
  expect(imgs()).toHaveLength(0);
  expect(root.textContent).toContain(base.credit);
});

test('unavailable', () => {
  show({ status: 'unavailable', imagePath: null, count: 1, hotkey: 'F6' });
  expect(root.textContent).toContain('mapa indisponível · F6 tenta de novo');
  expect(root.textContent).toContain(base.credit);
  expect(imgs()).toHaveLength(0);
});

test('edit mode', () => {
  const empty: Partial<MapPayload> = { editMode: true, status: 'empty', imagePath: null, count: 0, credit: '' };
  show(empty);
  show(empty);
  expect(root.querySelectorAll('.barra')).toHaveLength(1);
  expect(root.querySelectorAll('.alca')).toHaveLength(1);
  expect(root.querySelector('.barra')!.textContent).toBe('Mapa · arraste para mover · Esc sai');
  expect(root.classList.contains('edicao')).toBe(true);
  expect(root.textContent).toContain('posição do mapa');
  expect(root.querySelector('.rodape')).toBeNull();
  show({ editMode: true });
  expect(root.firstElementChild!.className).toBe('barra');
  expect(root.lastElementChild!.className).toBe('alca');
  expect(root.querySelector('.rodape')).not.toBeNull();
  show();
  expect(root.querySelector('.barra')).toBeNull();
  expect(root.querySelector('.alca')).toBeNull();
  expect(root.classList.contains('edicao')).toBe(false);
});

test('visibility and opacity', () => {
  show({ visible: false, opacity: 0.5 });
  expect(root.style.visibility).toBe('hidden');
  expect(root.style.opacity).toBe('0.5');
  show();
  expect(root.style.visibility).toBe('');
});

test('older revision is ignored', () => {
  render({ ...base, revision: 3, imagePath: '/G1_4.png' });
  render({ ...base, revision: 2, imagePath: '/G1_2.png' });
  render({ ...base, revision: 3, imagePath: '/G1_3.png' });
  expect(img().getAttribute('src')).toBe('asset:/G1_4.png');
  expect(onPaint).toHaveBeenCalledTimes(1);
});

test('same image keeps the element', () => {
  show();
  const first = img();
  show();
  expect(img()).toBe(first);
  show({ imagePath: '/outro.png' });
  expect(imgs()).toHaveLength(1);
  expect(img()).not.toBe(first);
});

test('undecodable image', () => {
  show();
  const first = img();
  first.dispatchEvent(new Event('error'));
  expect(imgs()).toHaveLength(0);
  expect(root.textContent).toContain('mapa indisponível · Alt+→ tenta de novo');
  expect(root.textContent).toContain(base.credit);
  show();
  const second = img();
  expect(second).not.toBe(first);
  const paints = onPaint.mock.calls.length;
  first.dispatchEvent(new Event('error'));
  expect(img()).toBe(second);
  expect(onPaint).toHaveBeenCalledTimes(paints);
});

test('credit is text', () => {
  show({ credit: '<b>x</b>', outdated: false });
  expect(lines()[1]).toBe('<b>x</b>');
  expect(root.querySelector('b')).toBeNull();
});

test('onPaint', () => {
  show();
  expect(onPaint).toHaveBeenCalledTimes(1);
  img().dispatchEvent(new Event('load'));
  expect(onPaint).toHaveBeenCalledTimes(2);
  img().dispatchEvent(new Event('error'));
  expect(onPaint).toHaveBeenCalledTimes(3);
});
