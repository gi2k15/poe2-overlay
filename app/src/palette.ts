// Paleta do overlay: todas as cores têm contraste >= 7:1 sobre preto.
export type TokenKind = 'buff' | 'quest' | 'area' | 'boss' | 'trial' | 'opcional' | 'dica';

export const PALETTE: Record<'texto' | TokenKind | 'feito' | 'rodape', string> = {
  texto: '#FFFFFF',
  buff: '#7CFC8A',
  quest: '#FFD75F',
  area: '#6FD3FF',
  boss: '#FF8A8A',
  trial: '#D7A8FF',
  opcional: '#B8B8B8',
  dica: '#FFB86B',
  // O mockup usava #777/#888, abaixo de 7:1; #999999 dá 7,37:1.
  feito: '#999999',
  rodape: '#999999',
};

// Luminância relativa (WCAG 2.x) de uma cor #RRGGBB.
function luminance(hex: string): number {
  const h = hex.replace('#', '');
  const [r, g, b] = [0, 2, 4].map((i) => {
    const c = parseInt(h.slice(i, i + 2), 16) / 255;
    return c <= 0.03928 ? c / 12.92 : Math.pow((c + 0.055) / 1.055, 2.4);
  });
  return 0.2126 * r + 0.7152 * g + 0.0722 * b;
}

// Razão de contraste WCAG entre duas cores #RRGGBB.
export function contrastRatio(fg: string, bg: string): number {
  const [a, b] = [luminance(fg), luminance(bg)];
  return (Math.max(a, b) + 0.05) / (Math.min(a, b) + 0.05);
}
