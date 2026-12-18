# Guia completo: design

Data: 18/12/2026. Escopo: uma tela com a rota inteira da campanha, além do overlay atual.

## Intenção

O Bruno quer consultar **em que etapa está**, **o que vem pela frente** e **(des)marcar etapas como concluídas**, sem depender só da janela do overlay, que mostra apenas a zona atual.

## Objetivos

- Listar todos os atos, visitas e passos da rota, com o que já foi feito (riscado), a posição atual (em destaque) e o que vem depois.
- Clicar num passo move a posição do personagem para ele ("estou aqui"). Tudo antes fica feito, tudo depois fica por vir. O overlay passa a mostrar essa zona.
- Abrir e fechar por um atalho global (padrão F8, configurável) sem derrubar o jogo.
- Atualizar sozinha quando o overlay detectar uma zona nova ou o Bruno mudar de passo pelos atalhos.

## Não objetivos

- Marcar passos isolados (checklist independente). Foi decidido que o clique move a posição.
- Janela de mapa e layouts (Fase 5).
- Trocar de personagem, ajustar aparência ou editar o guia nessa tela (v1).
- Guardar tamanho e posição da janela entre execuções (v1; tamanho padrão fixo).

## Anti-objetivos

- Qualquer mudança que reintroduza bloqueio dentro de um handler de atalho (regra do projeto: handlers só enfileiram ações).
- Mexer no click-through do overlay ou no modo edição.

## Abordagens consideradas

| | A. Janela normal "Guia completo" | B. Painel interativo dentro do overlay |
|---|---|---|
| Prós | Simples; rolagem e clique nativos; reaproveita o estado atual | Fica sobre o jogo, sem Alt+Tab |
| Contras | Rouba o foco do jogo ao clicar | Toca a parte mais frágil (repaint e modo edição no Wayland) numa janela de 380 px |

**Escolhida: A** (decisão do Bruno, 18/12). A B pode vir depois reaproveitando a mesma lista.

Sobre a marcação: **clique move a posição** (escolhida pelo Bruno) em vez de checklist independente, que exigiria um segundo estado de progresso.

## Como funciona

- **Rust.** Um comando `get_full_guide` devolve a rota inteira (atos, visitas com nome e nível da área, passos com texto e opcional, dicas), a posição atual e o personagem. Um evento `full-guide` com o mesmo conteúdo é emitido para a janela nova a cada mudança de posição (nas mesmas `Effect`s que hoje atualizam o overlay). Um comando `goto_step(visit, step)` valida os índices contra a rota, chama um novo `Tracker::set_cursor`, grava o progresso e dispara os efeitos (overlay e janela nova).
- **Janela.** Rótulo próprio (`full-guide`), com decorações, redimensionável, focável, fora do "sempre por cima", criada oculta no início. A ação de atalho `ToggleFullGuide` (padrão F8, campo `full_guide` em `[hotkeys]` do `config.toml`) mostra ou oculta e, ao mostrar, foca. Fechar pela janela só oculta. O handler do atalho só enfileira a ação, como os outros.
- **Front.** Segunda página (`full.html` + `full.ts`, entrada extra do Vite). Cada ato é uma seção; cada visita mostra o nome da zona e o nível; os passos usam as mesmas marcações (`renderMarkup`) e o mesmo visual do overlay (feito riscado, atual com barra amarela, opcional em itálico). A visita atual vem aberta e rolada para o centro; as outras podem ser recolhidas. Um aviso curto explica "clique num passo para marcar 'estou aqui'".
- **Rota de exemplo ou rota parcial.** Só os atos presentes em `route.json` aparecem (hoje, só o Ato 1).

## Restrições

- **Regra do KWin.** A regra `[poe2overlay-keep-above]` casa a classe `^(spike|poe2-overlay)\s` e força acima, camada overlay e sem foco. A janela nova tem a mesma classe, então levaria a regra junto e ficaria sem clique. A implementação precisa distinguir as janelas (por título, ou ajustando a regra) e documentar no HANDOFF o ajuste feito em `~/.config/kwinrulesrc`, que está fora do repositório. Isso precisa ser testado com o KWin real.
- Nenhum bloqueio dentro de handlers de atalho; efeitos fora do lock do núcleo (como em `run_effects`).
- `route.json` e `areas.json` continuam sendo as fontes; nada novo no formato.

## O que fica para quem implementar

- Estrutura exata do payload (nomes de campos) e organização dos módulos Rust e TS.
- Como o Vite recebe a segunda página.
- Visual fino (cores, espaçamentos), seguindo o `styles.css` atual.
- Testes: unitários em Rust (`set_cursor` e validação de índices, montagem do payload) e em Vitest (renderização e clique).

## Minhas chamadas (o Bruno pode corrigir)

- Atalho padrão F8.
- A janela não guarda geometria na v1.
- Recolher visitas fica opcional (a visita atual sempre aberta).
- Sem seletor de personagem nessa tela; vale o último personagem ativo.
