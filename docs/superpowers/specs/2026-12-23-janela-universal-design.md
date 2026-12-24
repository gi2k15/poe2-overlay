# Janela universal: overlay por cima do jogo sem depender do desktop (Fase 6, parte 1)

Data: 2026-12-23 · Fase 6 do [design do overlay](2026-12-16-overlay-campanha-design.md) · **Status: aprovado pelo Bruno em 23/12**

## Por quê

O Bruno quer distribuir o overlay para outros jogadores, em qualquer desktop Linux. Hoje ele só fica por cima do jogo graças a uma regra do KWin criada à mão, que só existe no KDE e que um pacote não resolve sozinho.

A Fase 6 tem duas partes. **Esta é a primeira: a janela.** A distribuição (download, instalação, instruções, licença e conteúdo de terceiros) terá design próprio depois.

## Objetivos

- Overlay e guia completo ficam por cima do PoE2 sem nenhuma configuração do jogador no desktop.
- O modo edição e o guia completo continuam podendo mover e redimensionar.
- Tudo o que o modo edição faz hoje continua possível, só com o mouse.
- Testado no KDE Plasma Wayland. Nos demais desktops com XWayland: **experimental**, declarado como tal.

## Não-objetivos

- Testar em GNOME, Hyprland ou outros antes de publicar (decisão do Bruno, 23/12).
- Jogo rodando como cliente Wayland nativo (ex.: `PROTON_ENABLE_WAYLAND=1`) e sessões sem XWayland: não suportados.
- Extensão do GNOME, `layer-shell`, regras por compositor.
- Empacotamento e instalação (parte 2).

## Anti-objetivos

- Regredir no KDE do Bruno: clique que não atravessa, atalhos, F11, sumir fora do jogo, piscadas.
- Ficar preso: uma janela que não dá para mover, fechar ou tirar da frente.
- Perder a geometria salva de `[guide]` e `[full_guide_window]`.

## Fatos (protótipo de 23/12, branch local `spike/override-redirect`)

- Com `set_override_redirect(true)` na GdkWindow antes do primeiro `show`, a janela ficou `override_redirect=1` (conferido via Xlib) e, no KDE, passou: por cima do jogo (também após Alt+Tab e troca de zona), clique atravessa, atalhos, F11 (abre, clica, rola), some fora do jogo.
- No modo edição, **só os sliders funcionaram**. Arrastar (`startDragging`), redimensionar (`startResizeDragging`) e digitar falharam: o gerenciador de janelas não controla a janela nem lhe dá foco de teclado.
- **Repetido com as duas regras do KWin desativadas (23/12, KWin 6.8.4), com o jogo:** passou em tudo (por cima do jogo, também após Alt+Tab e troca de zona; clique atravessa; F11 abre, clica e rola; some fora do jogo). Controle: sem as regras, o app gerenciado fica coberto pelo jogo. O KWin põe a janela não gerenciada na camada 9; o jogo em foco fica na 5.
- **Resultado final (24/12), versão definitiva sem as regras do KWin, com o jogo:** passou (por cima, atalhos, mover e redimensionar entre monitores, Esc no meio do arraste, guia completo, reabrir no mesmo lugar). Não testados no jogo: monitor desligado e `only_when_game_focused = false`.
- Controles hoje (`app/src/edit.ts`): slider de opacidade, `input[type=number]` da fonte e `select` de personagem.
- Relatos de terceiros (issues/PRs, não é documentação oficial): o Mutter mantém janelas override-redirect acima de tudo; em alguns compositores o jogo sobe ao ganhar foco e é preciso reerguer a janela.

## Abordagens consideradas

- **A. Janela X11 override-redirect (escolhida):** um código para todos os desktops, sem configuração. Custo: mover e redimensionar passam a ser nossos.
- **B. Adaptador por desktop** (regra do KWin automática, `layer-shell`, extensão do GNOME): melhor integração, três soluções para manter; o GNOME não tem `layer-shell`.
- **C. Só KDE:** mais barato, não atende "qualquer desktop".

## Design

1. **Override-redirect sempre** (overlay e guia completo), antes do primeiro `show`. Sem opção para voltar à janela gerenciada: sem a regra do KWin ela ficaria atrás do jogo.
2. **Reerguer:** quando o `focus.rs` vê o jogo ganhar foco, as janelas visíveis são trazidas para a frente (`raise`), na thread principal.
3. **Mover e redimensionar pelo app:** arraste pelo mesmo lugar de hoje (o quadro no modo edição; o cabeçalho e a alça no guia completo), com eventos de ponteiro e captura no front, aplicando posição e tamanho na janela. Respeita os tamanhos mínimos atuais, mantém ao menos parte do cabeçalho dentro de algum monitor e grava a geometria como hoje (pixels físicos).
4. **Sem teclado:** o campo da fonte vira botões −/+ (mesmos limites de hoje) e a lista de personagens vira uma lista de botões na própria página (sem popup nativo). Slider fica.
5. **Regra do KWin:** deixa de ser requisito. O app não mexe no `kwinrulesrc`; o HANDOFF diz que a regra antiga pode ser removida (é inócua). Antes de encerrar, verificar no KDE com a regra desativada.

## Riscos

- Em GNOME, Hyprland etc. nada é verificado; atalhos globais, detecção de foco, transparência ou o próprio "por cima" podem falhar. Aceito: experimental.
- Janela override-redirect não aparece no Alt+Tab nem na barra de tarefas e fica acima de outros apps enquanto visível. O overlay some fora do jogo; o guia completo fica até o F11/✕ (como hoje).
- Arraste próprio pode repintar mal no WebKit sem DMA-BUF (mitigar com `repaint.ts`).

## Decisões minhas (para o Bruno corrigir)

- Sem modo "janela gerenciada" de reserva.
- Botões no lugar do campo numérico e da lista, para não precisar de foco de teclado.
- Reerguer só na transição de foco do jogo, sem temporizador.
- O app não apaga a regra antiga do KWin.
- Tamanho mínimo do overlay: hoje não há; fixa-se um pequeno em que a barra de edição e a alça continuem usáveis (o guia completo mantém 420×320).
- O poller do `focus.rs` passa a rodar sempre (para reerguer mesmo com `only_when_game_focused = false`); a opção continua decidindo só a visibilidade.
- A regra de manter parte da janela dentro de um monitor vale também ao abrir, sem regravar o `config.toml` por isso.
- **Primeira tarefa do plano:** repetir o teste do protótipo no KDE com as duas regras do KWin desativadas (no teste de 23/12 elas estavam ativas; a abordagem depende disso). Repetir no final.

## Fica para o construtor

Onde aplicar o override-redirect e o `raise`; comandos ou API do Tauri para posição e tamanho; aparência dos botões; matemática do arraste com escala e vários monitores; testes.
