import { invoke } from '@tauri-apps/api/core';
import { listen } from '@tauri-apps/api/event';
import { installWindowDrag } from './drag';
import { bindHeaderActions, renderFullGuide, scrollToCurrent } from './full-guide';
import { installFullRepaint } from './repaint';
import type { ClickMode, FullGuide } from './types';

async function start(): Promise<void> {
  const root = document.getElementById('completo');
  if (!root) return;
  installFullRepaint(document, root);

  bindHeaderActions(root, {
    // O Rust oculta e grava a geometria (mesmo caminho do F11).
    onClose: () => void invoke('hide_full_guide').catch((e) => console.error(e)),
    onUpdate: () => void invoke('update_guides').catch((e) => console.error(e)),
  });
  // No body: a alça fica fora do #completo.
  installWindowDrag(document.body, { move: '.cab', resize: '#alca', ignore: 'button' });
  // Os listen são registrados antes do get_full_guide para não perder eventos. Um evento que
  // chegue antes do snapshot é mais novo, então o snapshot só preenche se ainda não houver guia.
  let guide: FullGuide | null = null;
  let ready = false;
  let scrolled = false;

  // Estado aberto/fechado dos atos escolhido pelo leitor; só muda por ação dele.
  const openActs = new Map<number, boolean>();
  const onStep = (visit: number, step: number, mode: ClickMode) => {
    // Quem re-renderiza é o evento full-guide que volta do Rust.
    invoke('click_step', { visit, step, mode }).catch((e) => console.error(e));
  };

  const refresh = () => {
    if (!ready || !guide) return;
    renderFullGuide(root, guide, { onStep }, openActs);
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
  await listen('full-guide-shown', () => scrollToCurrent(root));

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
