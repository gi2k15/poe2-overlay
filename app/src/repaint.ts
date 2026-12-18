// Repaint total da janela a cada mudança parcial.
//
// A janela do overlay é transparente (RGBA) e o WebKitGTK roda sem DMA-BUF (GPU NVIDIA). Nesse
// modo, quando só uma região é repintada (hover de slider/select, caret, foco), o resto da janela
// é apresentado como transparente e a interface "some". Se a mesma mudança também invalidar a
// janela inteira, o repaint cobre tudo no mesmo quadro e não há flash. A camada abaixo existe só
// para isso: ela cobre a viewport e troca de alfa (valores que diferem em 8 bits) a cada evento.

import { getCurrentWindow } from '@tauri-apps/api/window';

const EVENTS = [
  'pointerover',
  'pointerout',
  'pointermove',
  'pointerdown',
  'pointerup',
  'input',
  'change',
  'focusin',
  'focusout',
  'keydown',
] as const;

// Eventos de janela/página que ocorrem ao voltar do Alt+Tab, sem nenhum evento de ponteiro.
const WINDOW_EVENTS = ['focus', 'blur', 'resize', 'pageshow'] as const;
const DOC_EVENTS = ['visibilitychange', 'fullscreenchange'] as const;

/** Instala a camada e os ouvintes em `host`. Devolve `invalidate`, que força um repaint total. */
export function installFullRepaint(doc: Document, host: HTMLElement): () => void {
  let layer = doc.getElementById('repaint-layer') as HTMLElement | null;
  if (!layer) {
    layer = doc.createElement('div');
    layer.id = 'repaint-layer';
    layer.setAttribute('aria-hidden', 'true');
    layer.dataset.tick = '0';
    doc.body.append(layer);
  }
  const target = layer;
  const invalidate = () => {
    target.dataset.tick = target.dataset.tick === '1' ? '0' : '1';
  };
  // Captura: pega o evento mesmo se algum filho o interromper.
  for (const type of EVENTS) host.addEventListener(type, invalidate, { capture: true, passive: true });

  // Ao ser exposta de novo, o repaint às vezes só pega no quadro seguinte: invalida em alguns
  // quadros seguidos e uma vez mais depois de ~100ms. Sequência finita, sem laço.
  const win = doc.defaultView;
  if (win) {
    let burst = 0;
    const invalidateBurst = () => {
      invalidate();
      const id = ++burst;
      let frames = 0;
      const step = () => {
        if (id !== burst) return;
        invalidate();
        if (++frames < 2) win.requestAnimationFrame(step);
      };
      win.requestAnimationFrame(step);
      win.setTimeout(() => {
        if (id === burst) invalidate();
      }, 100);
    };
    for (const type of WINDOW_EVENTS) win.addEventListener(type, invalidateBurst, { passive: true });
    for (const type of DOC_EVENTS) doc.addEventListener(type, invalidateBurst, { passive: true });
    // Foco da janela nativa (Tauri); fora do Tauri (testes/navegador) a chamada falha e é ignorada.
    try {
      getCurrentWindow().onFocusChanged(invalidateBurst).catch(() => {});
    } catch {
      /* sem runtime Tauri */
    }
  }
  return invalidate;
}
