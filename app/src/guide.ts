import { renderMarkup } from './markup';
import type { GuideView } from './types';

function el(tag: string, cls?: string, text?: string): HTMLElement {
  const e = document.createElement(tag);
  if (cls) e.className = cls;
  if (text !== undefined) e.textContent = text;
  return e;
}

// Anexa a recompensa do passo abaixo do texto. Só textContent/renderMarkup.
// O rótulo vem da tela, não da rota: vale também quando o passo é o atual ou já foi feito.
export function appendStepText(li: HTMLElement, text: string, optional: boolean): void {
  if (optional) li.append(el('span', 'rotulo-opc', '(OPCIONAL)'), ' ');
  li.append(renderMarkup(text, document));
}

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
  const titulo = el('span', 'titulo');
  titulo.append(el('span', 'zona', view.zoneName));
  const { areaLevel, charLevel } = view;
  if (areaLevel !== null || charLevel !== null) {
    // (nível do mapa/nível do personagem)
    let cor = '';
    if (areaLevel !== null && charLevel !== null && charLevel !== areaLevel) {
      cor = charLevel < areaLevel ? 'abaixo' : 'acima';
    }
    const niveis = el('span', 'niveis');
    niveis.append(`(${areaLevel ?? '?'}/`, el('span', cor, String(charLevel ?? '?')), ')');
    titulo.append(' ', niveis);
  }
  cab.append(titulo, el('span', 'ato', `Ato ${view.act} · passo ${view.stepIndex + 1}/${view.stepCount}`));
  nodes.push(cab);

  if (view.offRoute) nodes.push(el('div', 'fora', `fora da rota: ${view.offRoute}`));

  const ol = el('ol');
  view.steps.forEach((step, i) => {
    const li = el('li');
    if (step.done) li.className = 'feito';
    else if (i === view.stepIndex) li.className = 'atual';
    else if (step.optional) li.className = 'opc';
    appendStepText(li, step.text, step.optional);
    appendReward(li, step.reward);
    ol.append(li);
  });
  nodes.push(ol);

  if (view.tips.length > 0) {
    const prox = el('div', 'prox');
    prox.append(el('span', 'dica', 'Dica:'), ' ', renderMarkup(view.tips[0], document));
    nodes.push(prox);
  }

  if (view.notice) nodes.push(el('div', 'aviso', view.notice));

  const rodape = el('div', 'rodape');
  rodape.append(el('span', undefined, view.hotkeyHint), el('span', undefined, view.sourcesLabel));
  nodes.push(rodape);

  root.replaceChildren(...nodes);
}
