import type { MapPayload } from './types';

function div(cls: string, text?: string): HTMLDivElement {
  const e = document.createElement('div');
  e.className = cls;
  if (text !== undefined) e.textContent = text;
  return e;
}

/** Devolve o render da janela do mapa; `onPaint` avisa que a tela mudou. */
export function createMapView(
  root: HTMLElement,
  toSrc: (path: string) => string,
  onPaint: () => void,
): (p: MapPayload) => void {
  const tela = div('tela');
  const rodape = div('rodape');
  const barra = div('barra', 'Mapa · arraste para mover · Esc sai');
  const alca = div('alca');
  root.replaceChildren(tela);

  let last: MapPayload | null = null;
  // O <img> em tela e o caminho dele; trocar de imagem troca o elemento.
  let shown: { img: HTMLImageElement; path: string } | null = null;

  const message = (text: string) => {
    shown = null;
    tela.replaceChildren(div('mensagem', text));
  };
  const unavailable = (p: MapPayload) => message(`mapa indisponível · ${p.hotkey} tenta de novo`);

  const image = (path: string) => {
    if (shown?.path === path) return;
    const img = document.createElement('img');
    img.alt = '';
    img.draggable = false;
    img.addEventListener('load', () => {
      if (shown?.img === img) onPaint();
    });
    // Arquivo que o WebKit não decodifica: o próximo payload tenta com um elemento novo.
    img.addEventListener('error', () => {
      if (shown?.img !== img || !last) return;
      unavailable(last);
      onPaint();
    });
    img.src = toSrc(path);
    shown = { img, path };
    tela.replaceChildren(img);
  };

  return (p) => {
    if (last && p.revision <= last.revision) return;
    last = p;

    root.style.visibility = p.visible ? '' : 'hidden';
    root.style.opacity = String(p.opacity);
    root.classList.toggle('edicao', p.editMode);
    if (p.editMode) {
      root.prepend(barra);
      root.append(alca);
    } else {
      barra.remove();
      alca.remove();
    }

    if (p.status === 'ready' && p.imagePath !== null) image(p.imagePath);
    else if (p.status === 'loading') message('baixando mapa…');
    else if (p.status === 'unavailable') unavailable(p);
    else message(p.editMode ? 'posição do mapa' : '');

    if (p.status === 'empty') {
      rodape.remove();
    } else {
      const key = p.count > 1 ? ` · ${p.hotkey}` : '';
      const credit = p.outdated ? `pré-1.0, pode divergir · ${p.credit}` : p.credit;
      rodape.replaceChildren(div('layout', `Layout ${p.index + 1}/${p.count}${key}`), div('credito', credit));
      tela.after(rodape);
    }
    onPaint();
  };
}
