// @vitest-environment jsdom
import { beforeEach, expect, test, vi } from 'vitest';
import { installFullRepaint } from './repaint';

let host: HTMLElement;

beforeEach(() => {
  document.body.replaceChildren();
  host = document.createElement('div');
  document.body.append(host);
});

const layer = () => document.getElementById('repaint-layer') as HTMLElement;

test('cria uma única camada, mesmo se instalado duas vezes', () => {
  installFullRepaint(document, host);
  installFullRepaint(document, host);
  expect(document.querySelectorAll('#repaint-layer').length).toBe(1);
  expect(layer().getAttribute('aria-hidden')).toBe('true');
});

test.each(['pointerover', 'pointerout', 'pointermove', 'pointerdown', 'pointerup', 'input', 'change', 'focusin', 'focusout', 'keydown'])(
  'o evento %s alterna a camada',
  (type) => {
    installFullRepaint(document, host);
    const child = document.createElement('input');
    host.append(child);
    const before = layer().dataset.tick;
    child.dispatchEvent(new Event(type, { bubbles: true }));
    expect(layer().dataset.tick).not.toBe(before);
  },
);

test('toques seguidos continuam alternando', () => {
  installFullRepaint(document, host);
  const seen = new Set<string | undefined>();
  for (let i = 0; i < 4; i++) {
    host.dispatchEvent(new Event('pointermove', { bubbles: true }));
    seen.add(layer().dataset.tick);
  }
  expect(seen.size).toBe(2);
});

test('invalidate() pode ser chamado direto', () => {
  const inv = installFullRepaint(document, host);
  const before = layer().dataset.tick;
  inv();
  expect(layer().dataset.tick).not.toBe(before);
});

test.each([
  ['window', 'focus'],
  ['window', 'blur'],
  ['window', 'resize'],
  ['window', 'pageshow'],
  ['document', 'visibilitychange'],
  ['document', 'fullscreenchange'],
])('%s %s invalida em vários quadros e termina', (where, type) => {
  vi.useFakeTimers();
  try {
    installFullRepaint(document, host);
    const before = layer().dataset.tick;
    (where === 'window' ? window : document).dispatchEvent(new Event(type));
    expect(layer().dataset.tick).not.toBe(before);
    const afterEvent = layer().dataset.tick;
    vi.advanceTimersByTime(20);
    expect(layer().dataset.tick).not.toBe(afterEvent);
    vi.advanceTimersByTime(1000);
    const settled = layer().dataset.tick;
    vi.advanceTimersByTime(1000);
    expect(layer().dataset.tick).toBe(settled);
  } finally {
    vi.useRealTimers();
  }
});
