import type { Appearance } from './types';

export interface EditCallbacks {
  onAppearance(a: { opacity: number; fontSize: number }): void;
  onSelectCharacter(name: string): void;
  onStartMove(): void;
  onStartResize(): void;
}

export interface EditState {
  appearance: Appearance;
  characters: string[];
  current: string | null;
}

export function applyAppearance(root: HTMLElement, a: Appearance): void {
  root.style.setProperty('--op', String(a.opacity));
  root.style.fontSize = `${a.fontSize}px`;
  root.style.fontFamily = `"${a.fontFamily}", "Noto Sans", sans-serif`;
}

function el<K extends keyof HTMLElementTagNameMap>(tag: K, cls?: string, text?: string): HTMLElementTagNameMap[K] {
  const e = document.createElement(tag);
  if (cls) e.className = cls;
  if (text !== undefined) e.textContent = text;
  return e;
}

export function setEditMode(root: HTMLElement, on: boolean, s: EditState, cb: EditCallbacks): void {
  // Idempotente: remove sempre a barra e a alça antigas antes de recriar.
  root.querySelectorAll(':scope > .barra, :scope > .alca').forEach((n) => n.remove());
  root.classList.toggle('edicao', on);
  if (!on) return;

  const barra = el('div', 'barra');
  barra.append(el('span', undefined, 'Guia · opacidade'));

  const range = el('input');
  range.type = 'range';
  range.min = '30';
  range.max = '100';
  range.value = String(Math.round(s.appearance.opacity * 100));
  const pct = el('span', undefined, `${range.value}%`);

  const font = el('input');
  font.type = 'number';
  font.min = '10';
  font.max = '24';
  font.value = String(s.appearance.fontSize);

  const emit = () => {
    cb.onAppearance({ opacity: Number(range.value) / 100, fontSize: Number(font.value) });
  };
  range.addEventListener('input', () => {
    pct.textContent = `${range.value}%`;
    emit();
  });
  font.addEventListener('input', emit);

  const select = el('select');
  if (s.current === null) {
    const o = el('option', undefined, '(sem personagem)');
    o.disabled = true;
    o.selected = true;
    select.append(o);
  }
  for (const name of s.characters) {
    const o = el('option', undefined, name);
    o.value = name;
    o.selected = name === s.current;
    select.append(o);
  }
  select.addEventListener('change', () => cb.onSelectCharacter(select.value));

  const fontLabel = el('label', undefined, 'fonte ');
  fontLabel.append(font);
  barra.append(range, pct, fontLabel, select, el('span', undefined, 'Esc sai'));

  barra.addEventListener('mousedown', (e) => {
    if ((e.target as HTMLElement).closest('input, select, option, label')) return;
    cb.onStartMove();
  });

  const alca = el('div', 'alca');
  alca.addEventListener('mousedown', (e) => {
    e.stopPropagation();
    cb.onStartResize();
  });

  root.prepend(barra);
  root.append(alca);
}
