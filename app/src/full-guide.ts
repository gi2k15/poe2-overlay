import { appendReward } from './guide';
import { renderMarkup } from './markup';
import type { FullGuide } from './types';

function el<K extends keyof HTMLElementTagNameMap>(tag: K, cls?: string, text?: string): HTMLElementTagNameMap[K] {
  const e = document.createElement(tag);
  if (cls) e.className = cls;
  if (text !== undefined) e.textContent = text;
  return e;
}

export interface FullGuideHandlers {
  onToggle(visit: number, step: number, range: boolean): void;
}

// Substitui os filhos de `root` (mantém o próprio nó e o scrollTop). Só textContent/renderMarkup.
export function renderFullGuide(
  root: HTMLElement,
  guide: FullGuide,
  handlers: FullGuideHandlers,
  openActs: Map<number, boolean>,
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
    nodes.push(el('div', 'aviso', 'A rota ainda não tem atos.'), el('div', 'rodape', guide.hotkeyHint));
    root.replaceChildren(...nodes);
    return;
  }

  nodes.push(el('div', 'dica-clique', 'Clique alterna um passo; Shift+clique alterna este e os anteriores.'));

  for (const act of guide.acts) {
    const sec = el('details', 'ato-sec');
    sec.dataset.act = String(act.act);
    sec.open = openActs.get(act.act) ?? act.visits.some((v) => v.index === cursor.visit);
    const actSummary = el('summary', undefined, `Ato ${act.act}`);
    // Grava a escolha do leitor no clique (o evento toggle também dispara por mudança programática).
    actSummary.addEventListener('click', () => openActs.set(act.act, !sec.open));
    sec.append(actSummary);
    for (const visit of act.visits) {
      const feita = visit.steps.every((st) => st.done);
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
        if (step.done) li.className = 'feito';
        else if (atual && i === cursor.step) li.className = 'atual';
        else if (step.optional) li.className = 'opc';
        li.append(renderMarkup(step.text, document));
        appendReward(li, step.reward);
        li.addEventListener('click', (e) => handlers.onToggle(visit.index, i, e.shiftKey));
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
  nodes.push(el('div', 'rodape', guide.hotkeyHint));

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
