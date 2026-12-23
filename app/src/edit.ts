import type { Appearance } from './types';

// Mesmos limites do FONT_SIZE_RANGE do Rust (config.rs).
const FONT_MIN = 10;
const FONT_MAX = 24;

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
  root.style.fontFamily = a.fontFamily;
}

function el<K extends keyof HTMLElementTagNameMap>(tag: K, cls?: string, text?: string): HTMLElementTagNameMap[K] {
  const e = document.createElement(tag);
  if (cls) e.className = cls;
  if (text !== undefined) e.textContent = text;
  return e;
}

function button(cls: string, text: string, label?: string): HTMLButtonElement {
  const b = el('button', cls, text);
  b.type = 'button';
  if (label) b.setAttribute('aria-label', label);
  return b;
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

  // Variável local: o evento `appearance` não recria a barra.
  let fontSize = s.appearance.fontSize;
  const menos = button('fonte-menos', '−', 'Diminuir fonte');
  const valor = el('span', 'fonte-valor');
  const mais = button('fonte-mais', '+', 'Aumentar fonte');
  const showFont = () => {
    valor.textContent = String(fontSize);
    menos.disabled = fontSize <= FONT_MIN;
    mais.disabled = fontSize >= FONT_MAX;
  };
  showFont();

  const emit = () => {
    cb.onAppearance({ opacity: Number(range.value) / 100, fontSize });
  };
  range.addEventListener('input', () => {
    pct.textContent = `${range.value}%`;
    emit();
  });
  const changeFont = (delta: number) => {
    fontSize = Math.min(FONT_MAX, Math.max(FONT_MIN, fontSize + delta));
    showFont();
    emit();
  };
  menos.addEventListener('click', () => changeFont(-1));
  mais.addEventListener('click', () => changeFont(1));

  const fonte = el('span', 'fonte', 'fonte');
  fonte.append(menos, valor, mais);

  // Botões na página, e não um <select>: a janela não recebe foco de teclado nem abre popup nativo.
  const personagens = el('div', 'personagens');
  if (s.current === null) personagens.append(el('span', undefined, '(sem personagem)'));
  for (const name of s.characters) {
    const b = button('personagem', name);
    b.title = name;
    b.setAttribute('aria-pressed', String(name === s.current));
    if (name !== s.current) b.addEventListener('click', () => cb.onSelectCharacter(name));
    personagens.append(b);
  }

  barra.append(range, pct, fonte, el('span', undefined, 'Esc sai'), personagens);

  barra.addEventListener('mousedown', (e) => {
    if ((e.target as HTMLElement).closest('input, button, .personagens')) return;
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
