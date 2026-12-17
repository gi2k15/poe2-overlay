import { invoke } from '@tauri-apps/api/core';
import { listen } from '@tauri-apps/api/event';
import { getCurrentWindow } from '@tauri-apps/api/window';
import { applyAppearance, setEditMode, type EditCallbacks } from './edit';
import { renderGuide } from './guide';
import type { Appearance, GuideView, Snapshot } from './types';

async function start(): Promise<void> {
  const root = document.getElementById('guia');
  if (!root) return;

  const snap = await invoke<Snapshot>('get_snapshot');
  let view: GuideView = snap.view;
  let appearance: Appearance = snap.appearance;
  let editing = snap.editMode;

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

  // renderGuide apaga os filhos do root, então a barra e a alça são recriadas a cada render.
  const refresh = () => {
    renderGuide(root, view);
    applyAppearance(root, appearance);
    setEditMode(root, editing, { appearance, characters: view.characters, current: view.character }, cb);
  };
  refresh();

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
    applyAppearance(root, appearance);
  });
  await listen<boolean>('visible', (e) => {
    root.style.visibility = e.payload ? '' : 'hidden';
  });
}

window.addEventListener('DOMContentLoaded', () => {
  void start();
});
