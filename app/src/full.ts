import { invoke } from '@tauri-apps/api/core';
import { listen } from '@tauri-apps/api/event';
import { getCurrentWindow } from '@tauri-apps/api/window';
import { applyFullVisible, bindHeaderActions, renderFullGuide, scrollToCurrent } from './full-guide';
import { installFullRepaint } from './repaint';
import type { FullGuide } from './types';

async function start(): Promise<void> {
  const root = document.getElementById('completo');
  if (!root) return;
  const invalidate = installFullRepaint(document, root);
  // Sem evento de ponteiro a janela transparente grande às vezes abre só com a barra de rolagem
  // pintada (WebKit sem DMA-BUF). Enquanto visível, força um repaint total a cada 150ms.
  let ticker: number | undefined;
  const setTicker = (on: boolean) => {
    if (on && ticker === undefined) ticker = window.setInterval(invalidate, 150);
    if (!on && ticker !== undefined) {
      window.clearInterval(ticker);
      ticker = undefined;
    }
  };

  bindHeaderActions(root, {
    onStartMove: () => void getCurrentWindow().startDragging(),
    // O Rust oculta e grava a geometria (mesmo caminho do F8).
    onClose: () => void invoke('hide_full_guide').catch((e) => console.error(e)),
  });
  document.getElementById('alca')?.addEventListener('mousedown', (e) => {
    e.preventDefault();
    void getCurrentWindow().startResizeDragging('SouthEast');
  });
  invoke<number>('get_full_opacity')
    .then((op) => document.documentElement.style.setProperty('--op', String(op)))
    .catch((e) => console.error(e));

  // Os listen são registrados antes do get_full_guide para não perder eventos. Um evento que
  // chegue antes do snapshot é mais novo, então o snapshot só preenche se ainda não houver guia.
  let guide: FullGuide | null = null;
  let ready = false;
  let scrolled = false;

  const onGoto = (visit: number, step: number) => {
    // Quem re-renderiza é o evento full-guide que volta do Rust.
    invoke('goto_step', { visit, step }).catch((e) => console.error(e));
  };

  const refresh = () => {
    if (!ready || !guide) return;
    renderFullGuide(root, guide, onGoto);
    // Só o primeiro render rola; os seguintes não tiram o leitor de onde está.
    if (!scrolled) {
      scrolled = true;
      scrollToCurrent(root);
    }
  };

  await listen<FullGuide>('full-guide', (e) => {
    guide = e.payload;
    refresh();
  });
  // Estado inicial oculto (classe no HTML); o evento é mais novo que o snapshot.
  let visible: boolean | null = null;
  await listen<boolean>('full-guide-visible', (e) => {
    visible = e.payload;
    applyFullVisible(document.body, visible);
    setTicker(visible);
    if (visible) scrollToCurrent(root);
  });
  invoke<boolean>('get_full_visible')
    .then((v) => {
      visible ??= v;
      applyFullVisible(document.body, visible);
      setTicker(visible);
      if (visible) scrollToCurrent(root);
    })
    .catch((e) => console.error(e));

  let snap: FullGuide;
  try {
    snap = await invoke<FullGuide>('get_full_guide');
  } catch (e) {
    console.error(e);
    const aviso = document.createElement('p');
    aviso.className = 'aviso';
    aviso.textContent = 'Não foi possível carregar o guia completo.';
    root.replaceChildren(aviso);
    return;
  }
  guide ??= snap;
  ready = true;
  refresh();
}

window.addEventListener('DOMContentLoaded', () => {
  void start();
});
