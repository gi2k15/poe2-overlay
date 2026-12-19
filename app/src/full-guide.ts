import { renderMarkup } from './markup';
import type { FullGuide } from './types';

function el<K extends keyof HTMLElementTagNameMap>(tag: K, cls?: string, text?: string): HTMLElementTagNameMap[K] {
  const e = document.createElement(tag);
  if (cls) e.className = cls;
  if (text !== undefined) e.textContent = text;
  return e;
}

// Substitui os filhos de `root` (mantém o próprio nó e o scrollTop). Só textContent/renderMarkup.
export function renderFullGuide(
  root: HTMLElement,
  guide: FullGuide,
  onGoto: (visit: number, step: number) => void,
): void {
  const { cursor } = guide;
  const nodes: Node[] = [];

  const cab = el('div', 'cab');
  const fechar = el('button', 'fechar', '✕');
  fechar.type = 'button';
  fechar.title = 'Fechar (F8)';
  cab.append(el('span', 'zona', 'Guia completo'), el('span', 'ato', guide.character ?? 'sem personagem'), fechar);
  nodes.push(cab);

  if (guide.acts.length === 0) {
    nodes.push(el('div', 'aviso', 'A rota ainda não tem atos.'));
    root.replaceChildren(...nodes);
    return;
  }

  nodes.push(el('div', 'dica-clique', 'Clique num passo para marcar “estou aqui”.'));

  for (const act of guide.acts) {
    const sec = el('section', 'ato-sec');
    sec.append(el('h2', undefined, `Ato ${act.act}`));
    for (const visit of act.visits) {
      const feita = visit.index < cursor.visit;
      const atual = visit.index === cursor.visit;
      const det = el('details', ['visita', feita ? 'feita' : '', atual ? 'atual' : ''].filter(Boolean).join(' '));
      det.dataset.visit = String(visit.index);
      det.open = visit.index >= cursor.visit;

      const summary = el('summary');
      summary.append(el('span', 'zona', visit.zoneName));
      if (visit.areaLevel !== null) summary.append(el('span', 'nivel-area', `nível ${visit.areaLevel}`));
      det.append(summary);

      const ol = el('ol');
      visit.steps.forEach((step, i) => {
        const li = el('li');
        li.dataset.visit = String(visit.index);
        li.dataset.step = String(i);
        if (feita || (atual && i < cursor.step)) li.className = 'feito';
        else if (atual && i === cursor.step) li.className = 'atual';
        else if (step.optional) li.className = 'opc';
        li.append(renderMarkup(step.text, document));
        li.addEventListener('click', () => onGoto(visit.index, i));
        ol.append(li);
      });
      det.append(ol);

      for (const tip of visit.tips) {
        const prox = el('div', 'prox');
        prox.append(el('span', 'dica', 'Dica:'), ' ', renderMarkup(tip, document));
        det.append(prox);
      }
      sec.append(det);
    }
    nodes.push(sec);
  }

  root.replaceChildren(...nodes);
}

export function scrollToCurrent(root: HTMLElement): void {
  const alvo = root.querySelector('li.atual') ?? root.querySelector('details.visita.atual');
  alvo?.scrollIntoView({ block: 'center' });
}

// Delegação em `root`, uma vez: sobrevive aos re-renders (que só trocam os filhos) sem acumular listeners.
export function bindHeaderActions(root: HTMLElement, actions: { onStartMove: () => void; onClose: () => void }): void {
  root.addEventListener('mousedown', (e) => {
    const target = e.target as HTMLElement;
    if (e.button !== 0 || !target.closest('.cab') || target.closest('button')) return;
    actions.onStartMove();
  });
  root.addEventListener('click', (e) => {
    if ((e.target as HTMLElement).closest('.cab button.fechar')) actions.onClose();
  });
}

/** Alterna a classe que deixa a página transparente e sem cliques enquanto a janela está "oculta". */
export function applyFullVisible(body: HTMLElement, visible: boolean): void {
  body.classList.toggle('oculto', !visible);
}
