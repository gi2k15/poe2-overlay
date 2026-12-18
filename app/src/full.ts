import { invoke } from '@tauri-apps/api/core';
import { listen } from '@tauri-apps/api/event';
import { renderFullGuide, scrollToCurrent } from './full-guide';
import type { FullGuide } from './types';

async function start(): Promise<void> {
  const root = document.getElementById('completo');
  if (!root) return;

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
  await listen('full-guide-shown', () => {
    scrollToCurrent(root);
  });

  const snap = await invoke<FullGuide>('get_full_guide');
  guide ??= snap;
  ready = true;
  refresh();
}

window.addEventListener('DOMContentLoaded', () => {
  void start();
});
