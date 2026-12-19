import { renderMarkup } from './markup';
import type { GuideView } from './types';

function el(tag: string, cls?: string, text?: string): HTMLElement {
  const e = document.createElement(tag);
  if (cls) e.className = cls;
  if (text !== undefined) e.textContent = text;
  return e;
}

// Anexa a recompensa do passo abaixo do texto. Só textContent/renderMarkup.
export function appendReward(li: HTMLElement, reward: string | null): void {
  if (reward === null) return;
  const div = el('div', 'recompensa');
  div.append('Recompensa: ', renderMarkup(reward, document));
  li.append(div);
}

// Substitui todo o conteúdo de `root` pela visão do guia. Só textContent/renderMarkup.
export function renderGuide(root: HTMLElement, view: GuideView): void {
  const nodes: Node[] = [];

  const cab = el('div', 'cab');
  cab.append(
    el('span', 'zona', view.zoneName),
    el('span', 'ato', `Ato ${view.act} · passo ${view.stepIndex + 1}/${view.stepCount}`),
  );
  nodes.push(cab);

  if (view.offRoute) nodes.push(el('div', 'fora', `fora da rota: ${view.offRoute}`));

  const { areaLevel, charLevel } = view;
  if (areaLevel !== null || charLevel !== null) {
    const nivel = el('div', 'nivel');
    if (areaLevel !== null) nivel.append(`Nível da área ${areaLevel}`);
    if (areaLevel !== null && charLevel !== null) nivel.append(' · ');
    if (charLevel !== null) {
      nivel.append('você ');
      const ok = areaLevel === null || charLevel >= areaLevel;
      nivel.append(el('span', ok ? 'ok' : 'baixo', String(charLevel)));
    }
    nodes.push(nivel);
  }

  const ol = el('ol');
  view.steps.forEach((step, i) => {
    const li = el('li');
    if (i < view.stepIndex) li.className = 'feito';
    else if (i === view.stepIndex) li.className = 'atual';
    else if (step.optional) li.className = 'opc';
    li.append(renderMarkup(step.text, document));
    appendReward(li, step.reward);
    ol.append(li);
  });
  nodes.push(ol);

  if (view.tips.length > 0) {
    const prox = el('div', 'prox');
    prox.append(el('span', 'dica', 'Dica:'), ' ', renderMarkup(view.tips[0], document));
    nodes.push(prox);
  }

  const rodape = el('div', 'rodape');
  rodape.append(el('span', undefined, view.hotkeyHint), el('span', undefined, view.sourcesLabel));
  nodes.push(rodape);

  if (view.notice) nodes.push(el('div', 'aviso', view.notice));

  root.replaceChildren(...nodes);
}
