import { invoke } from '@tauri-apps/api/core';
import { listen } from '@tauri-apps/api/event';
import { getCurrentWindow } from '@tauri-apps/api/window';
import { applyAppearance, setEditMode, type EditCallbacks } from './edit';
import { renderGuide } from './guide';
import { installFullRepaint } from './repaint';
import type { Appearance, GuideView, Snapshot } from './types';

async function start(): Promise<void> {
  const root = document.getElementById('guia');
  if (!root) return;
  installFullRepaint(document, root);

  // Os listen são registrados antes do get_snapshot para não perder eventos. Um evento que
  // chegue antes do snapshot é mais novo para aquele campo, então o snapshot só preenche o que falta.
  let view: GuideView | null = null;
  let appearance: Appearance | null = null;
  let editing: boolean | null = null;
  let visible: boolean | null = null;
  let ready = false;

  const refresh = () => {
    if (!ready || !view || !appearance) return;
    // renderGuide apaga os filhos do root, então a barra e a alça são recriadas a cada render.
    renderGuide(root, view);
    applyAppearance(root, appearance);
    setEditMode(root, editing ?? false, { appearance, characters: view.characters, current: view.character }, cb);
  };

  const applyVisible = () => {
    root.style.visibility = visible === false ? 'hidden' : '';
  };

  await listen<GuideView>('guide-view', (e) => {
    view = e.payload;
    refresh();
  });
  await listen<boolean>('edit-mode', (e) => {
    editing = e.payload;
    refresh();
  });
  await listen<Appearance>('appearance', (e) => {
    appearance = e.payload;
    if (ready) applyAppearance(root, appearance);
  });
  await listen<boolean>('visible', (e) => {
    visible = e.payload;
    applyVisible();
  });

  const cb: EditCallbacks = {
    onAppearance: ({ opacity, fontSize }) => {
      void invoke('set_appearance', { opacity, fontSize });
    },
    onSelectCharacter: (name) => {
      void invoke('select_character', { name });
    },
    onStartMove: () => {
      void getCurrentWindow().startDragging();
    },
    onStartResize: () => {
      void getCurrentWindow().startResizeDragging('SouthEast');
    },
  };

  const snap = await invoke<Snapshot>('get_snapshot');
  view ??= snap.view;
  appearance ??= snap.appearance;
  editing ??= snap.editMode;
  visible ??= snap.visible;
  applyVisible();
  ready = true;
  refresh();
}

window.addEventListener('DOMContentLoaded', () => {
  void start();
});
