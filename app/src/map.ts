import { convertFileSrc, invoke } from '@tauri-apps/api/core';
import { listen } from '@tauri-apps/api/event';
import { installWindowDrag } from './drag';
import { createMapView } from './map-view';
import { installFullRepaint } from './repaint';
import type { MapPayload } from './types';

async function start(): Promise<void> {
  const root = document.getElementById('mapa');
  if (!root) return;
  const invalidate = installFullRepaint(document, root);
  installWindowDrag(root, { move: '.barra', resize: '.alca', ignore: 'button' });
  const render = createMapView(root, (path) => convertFileSrc(path), invalidate);

  // O listen é registrado antes do get_map para não perder eventos; a revisão descarta o mais velho.
  await listen<MapPayload>('map-view', (e) => render(e.payload));
  try {
    render(await invoke<MapPayload>('get_map'));
  } catch (e) {
    console.error(e);
  }
}

window.addEventListener('DOMContentLoaded', () => {
  void start();
});
