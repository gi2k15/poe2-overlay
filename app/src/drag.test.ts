// @vitest-environment jsdom
import { beforeEach, expect, test, vi } from 'vitest';
import { installWindowDrag, type DragApi } from './drag';

const targets = { move: '.barra', resize: '.alca', ignore: 'input, button' };
const HTML = '<div class="barra"><span>x</span><input type="range"><button>b</button></div><p>texto</p><div class="alca"></div>';
let host: HTMLElement;
let calls: unknown[][];
let api: DragApi;

const flush = async () => {
  for (let i = 0; i < 10; i++) await Promise.resolve();
};
const fire = (target: Element, type: string, x: number, y: number, init: PointerEventInit = {}) =>
  target.dispatchEvent(
    new PointerEvent(type, { bubbles: true, cancelable: true, pointerId: 1, isPrimary: true, button: 0, buttons: 1, screenX: x, screenY: y, ...init }),
  );
const el = (s: string) => host.querySelector(s)!;

beforeEach(() => {
  document.body.innerHTML = '<div id="h"></div>';
  host = document.getElementById('h')!;
  host.innerHTML = HTML;
  host.setPointerCapture = vi.fn();
  calls = [];
  api = {
    begin: async (k) => void calls.push(['begin', k]),
    update: async (x, y) => void calls.push(['update', x, y]),
    end: async (x, y) => void calls.push(['end', x, y]),
  };
  installWindowDrag(host, targets, api);
});

test('move: begin, update com o deslocamento desde o início, end', async () => {
  fire(el('.barra span'), 'pointerdown', 100, 100);
  await flush();
  fire(host, 'pointermove', 130, 90);
  await flush();
  fire(host, 'pointerup', 130, 90, { buttons: 0 });
  await flush();
  expect(calls).toEqual([['begin', 'move'], ['update', 30, -10], ['end', 30, -10]]);
  expect(host.setPointerCapture).toHaveBeenCalledWith(1);
});

test('alça dentro da área de mover usa resize', async () => {
  el('.barra').append(el('.alca'));
  fire(el('.alca'), 'pointerdown', 0, 0);
  await flush();
  expect(calls).toEqual([['begin', 'resize']]);
});

test('botão, slider, botão direito e área comum não iniciam arraste', async () => {
  fire(el('button'), 'pointerdown', 0, 0);
  fire(el('input'), 'pointerdown', 0, 0);
  fire(el('p'), 'pointerdown', 0, 0);
  fire(el('.barra'), 'pointerdown', 0, 0, { button: 2, buttons: 2 });
  fire(host, 'pointermove', 50, 50);
  await flush();
  expect(calls).toEqual([]);
});

test('no máximo um update em voo; o último deslocamento vence', async () => {
  let release = () => {};
  api.update = vi.fn((x: number, y: number) => {
    calls.push(['update', x, y]);
    return new Promise<void>((ok) => (release = ok));
  });
  fire(el('.barra'), 'pointerdown', 0, 0);
  await flush();
  fire(host, 'pointermove', 1, 0);
  await flush();
  fire(host, 'pointermove', 2, 0);
  fire(host, 'pointermove', 3, 0);
  await flush();
  expect(calls).toEqual([['begin', 'move'], ['update', 1, 0]]);
  release();
  await flush();
  expect(calls.slice(2)).toEqual([['update', 3, 0]]);
});

test('end sai uma vez só, depois do update pendente', async () => {
  let release = () => {};
  api.update = (x, y) => {
    calls.push(['update', x, y]);
    return new Promise<void>((ok) => (release = ok));
  };
  fire(el('.barra'), 'pointerdown', 0, 0);
  await flush();
  fire(host, 'pointermove', 5, 5);
  await flush();
  fire(host, 'pointerup', 6, 6, { buttons: 0 });
  fire(host, 'lostpointercapture', 0, 0, { buttons: 0 });
  await flush();
  expect(calls[calls.length - 1]).toEqual(['update', 5, 5]);
  release();
  await flush();
  expect(calls.slice(2)).toEqual([['end', 6, 6]]);
});

test.each(['pointercancel', 'pointermove'])('%s sem botão encerra com o último deslocamento', async (type) => {
  fire(el('.barra'), 'pointerdown', 0, 0);
  await flush();
  fire(host, 'pointermove', 7, 8);
  await flush();
  fire(host, type, 500, 500, { buttons: 0 });
  await flush();
  expect(calls[calls.length - 1]).toEqual(['end', 7, 8]);
});

test('continua se o conteúdo do host for recriado no meio', async () => {
  fire(el('.barra'), 'pointerdown', 0, 0);
  await flush();
  host.replaceChildren();
  fire(host, 'pointermove', 9, 0);
  await flush();
  expect(calls[calls.length - 1]).toEqual(['update', 9, 0]);
});

test('begin rejeitado não envia update nem end, e o próximo arraste funciona', async () => {
  const err = vi.spyOn(console, 'error').mockImplementation(() => {});
  const ok = api.begin;
  api.begin = () => Promise.reject(new Error('x'));
  fire(el('.barra'), 'pointerdown', 0, 0);
  fire(host, 'pointermove', 1, 1);
  fire(host, 'pointerup', 1, 1, { buttons: 0 });
  await flush();
  expect(calls).toEqual([]);
  expect(err).toHaveBeenCalled();
  err.mockRestore();
  api.begin = ok;
  fire(el('.barra'), 'pointerdown', 0, 0);
  await flush();
  expect(calls).toEqual([['begin', 'move']]);
});
