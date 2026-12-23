// Mover e redimensionar a janela pelo próprio app: as janelas não são controladas pelo gerenciador
// de janelas, então startDragging/startResizeDragging não funcionam. O front só mede o deslocamento
// do ponteiro; o Rust calcula, aplica e grava a geometria (drag.rs).

import { invoke } from '@tauri-apps/api/core';

export type DragKind = 'move' | 'resize';

export interface DragApi {
  begin(kind: DragKind): Promise<unknown>;
  update(dx: number, dy: number): Promise<unknown>;
  end(dx: number, dy: number): Promise<unknown>;
}

/** Seletores CSS; `resize` tem prioridade sobre `move`, e `ignore` nunca inicia arraste. */
export interface DragTargets {
  move: string;
  resize: string;
  ignore: string;
}

const tauriApi: DragApi = {
  begin: (kind) => invoke('drag_begin', { kind }),
  update: (dx, dy) => invoke('drag_update', { dx, dy }),
  end: (dx, dy) => invoke('drag_end', { dx, dy }),
};

interface Drag {
  pointerId: number;
  x0: number;
  y0: number;
  dx: number;
  dy: number;
  moved: boolean;
  ended: boolean;
  wake: () => void;
}

/** Os listeners e a captura ficam em `host`, que sobrevive aos re-renders do conteúdo. */
export function installWindowDrag(host: HTMLElement, targets: DragTargets, api: DragApi = tauriApi): void {
  let active: Drag | null = null;
  // Um arraste só começa a falar com o Rust depois que o anterior terminou.
  let queue: Promise<void> = Promise.resolve();

  // Uma chamada por vez: enquanto uma está em voo, só o último deslocamento fica guardado.
  const run = async (d: Drag, kind: DragKind): Promise<void> => {
    try {
      await api.begin(kind);
    } catch (e) {
      console.error(e);
      if (active === d) active = null;
      return;
    }
    while (!d.ended) {
      if (d.moved) {
        d.moved = false;
        await api.update(d.dx, d.dy).catch((e) => console.error(e));
      } else {
        await new Promise<void>((resolve) => (d.wake = resolve));
      }
    }
    await api.end(d.dx, d.dy).catch((e) => console.error(e));
  };

  const measure = (d: Drag, e: PointerEvent) => {
    // screenX/screenY não dependem da posição da janela, que muda durante o arraste.
    d.dx = e.screenX - d.x0;
    d.dy = e.screenY - d.y0;
    d.moved = true;
  };
  const finish = (d: Drag) => {
    active = null;
    d.ended = true;
    d.wake();
  };

  host.addEventListener('pointerdown', (e) => {
    const target = e.target as Element;
    if (active || e.button !== 0 || target.closest(targets.ignore)) return;
    const kind: DragKind | null = target.closest(targets.resize) ? 'resize' : target.closest(targets.move) ? 'move' : null;
    if (!kind) return;
    e.preventDefault();
    host.setPointerCapture(e.pointerId);
    const d: Drag = {
      pointerId: e.pointerId, x0: e.screenX, y0: e.screenY, dx: 0, dy: 0, moved: false, ended: false, wake: () => {},
    };
    active = d;
    queue = queue.then(() => run(d, kind));
  });
  host.addEventListener('pointermove', (e) => {
    const d = active;
    if (!d || e.pointerId !== d.pointerId) return;
    // Botão já solto: o pointerup se perdeu.
    if ((e.buttons & 1) === 0) return finish(d);
    measure(d, e);
    d.wake();
  });
  host.addEventListener('pointerup', (e) => {
    const d = active;
    if (!d || e.pointerId !== d.pointerId || e.button !== 0) return;
    measure(d, e);
    finish(d);
  });
  for (const type of ['pointercancel', 'lostpointercapture'] as const) {
    host.addEventListener(type, (e) => {
      if (active && e.pointerId === active.pointerId) finish(active);
    });
  }
}
