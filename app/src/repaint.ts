// Repaint total da janela a cada mudança parcial.
//
// A janela do overlay é transparente (RGBA) e o WebKitGTK roda sem DMA-BUF (GPU NVIDIA). Nesse
// modo, quando só uma região é repintada (hover de slider/select, caret, foco), o resto da janela
// é apresentado como transparente e a interface "some". Se a mesma mudança também invalidar a
// janela inteira, o repaint cobre tudo no mesmo quadro e não há flash. A camada abaixo existe só
// para isso: ela cobre a viewport e troca de alfa (valores que diferem em 8 bits) a cada evento.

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
  return invalidate;
}
