import type { TokenKind } from './palette';

export type Segment = { kind: TokenKind | null; text: string };

const MARKUP = /\{(buff|quest|area|boss|trial|opcional|dica):([^{}]+)\}/g;

// Divide o texto em segmentos. Marcações inválidas ficam como texto literal.
export function parseMarkup(text: string): Segment[] {
  const out: Segment[] = [];
  const pushText = (t: string) => {
    if (!t) return;
    const last = out[out.length - 1];
    if (last && last.kind === null) last.text += t;
    else out.push({ kind: null, text: t });
  };
  let pos = 0;
  for (const m of text.matchAll(MARKUP)) {
    pushText(text.slice(pos, m.index));
    out.push({ kind: m[1] as TokenKind, text: m[2] });
    pos = m.index! + m[0].length;
  }
  pushText(text.slice(pos));
  return out;
}

// Renderiza só com textContent/createTextNode; nunca interpreta HTML.
export function renderMarkup(text: string, doc: Document = document): DocumentFragment {
  const frag = doc.createDocumentFragment();
  for (const seg of parseMarkup(text)) {
    if (seg.kind === null) {
      frag.append(doc.createTextNode(seg.text));
    } else {
      const span = doc.createElement('span');
      span.className = seg.kind;
      span.textContent = seg.text;
      frag.append(span);
    }
  }
  return frag;
}
