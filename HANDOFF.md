# HANDOFF

**Objetivo:** overlay para Linux (CachyOS/KDE Wayland) que guia a campanha do Path of Exile 2 1.0 com o máximo de dicas e com layouts de mapa. Ele lê o `Client.txt` e mostra o guia da zona atual.

**Feito (na `main`):**
- **Fase 1, spike:** a janela fica por cima do jogo, o clique atravessa e os atalhos globais funcionam com o jogo em foco. O resultado está em `docs/superpowers/spike-result.md`.
- **Fase 2, núcleo local (`app/`):**
  - lê o log (parser, tail e descoberta pela Steam);
  - tem config, progresso por personagem e a janela guia conforme o mockup;
  - tem modo edição (opacidade, fonte, personagem, mover e redimensionar);
  - segue a rota de exemplo do Ato 1 (`data/`).
- **Testes:** 73 em Rust, incluindo o `Client.txt` real anonimizado, e 34 em Vitest. Tarefas 1 a 15 revisadas, mais a revisão final do branch.

**Decisões:**
- **Stack e jogo:** Tauri 2 + TS sem framework, em XWayland, com o jogo em janela sem borda.
- **Atalhos:** Alt+↓/↑ (presos à visita), Alt+→, F9 para o modo edição (o Esc só vale dentro dele) e F10 para mostrar e ocultar.
- **Cor:** cinza `#999999`.
- **Ajustes do spike:** o F10 esconde por CSS, sem `hide()`. O Esc tem flush pelo re-registro da tecla de edição, por um bug do `global-hotkey` 0.8. Usa `WEBKIT_DISABLE_DMABUF_RENDERER=1` (NVIDIA). A geometria é salva em pixels físicos.
- **Arquivos inválidos:** um `config.toml` inválido nunca é sobrescrito. Um `progress.json` ilegível vai para `.corrupt`.

**Requisito do sistema:** a regra do KWin `[poe2overlay-keep-above]` em `~/.config/kwinrulesrc`. Ela vale para a classe `^(spike|poe2-overlay)\s` (regex, completa) e força acima, camada overlay e sem foco. O PoE2 se declara em tela cheia e, sem essa regra, cobre o overlay. Há backup em `~/.config/kwinrulesrc.bak-poe2overlay`.

**Estado atual:** todo o código está pronto, revisado e na `main`. O Bruno testou com o jogo (17/12): zona, cidade, atalhos, modo edição (F9/Esc/slider), Alt+Tab e F10 passaram. O teste achou um deadlock (o handler do atalho bloqueava a thread de eventos do X11 enquanto a thread principal esperava por ela), corrigido com uma fila de ações em `lib.rs` (`Dispatcher`). Regra: nunca bloquear dentro de um handler de atalho. Outro achado do teste: com a janela transparente e o WebKit sem DMA-BUF, um repaint parcial (hover de slider/select, caret) apaga o resto da janela. `app/src/repaint.ts` força um repaint total no mesmo quadro de cada evento de ponteiro, foco ou input (camada `#repaint-layer`), e o caret do campo de fonte fica invisível.

**Fase 3 planejada (17/12):** `docs/superpowers/plans/2026-12-17-pipeline-rota.md`, com 15 tarefas. O pipeline em Python (`pipeline/`, uv) faz o seguinte:
- gera o `areas.json` a partir do RePoE (dados do jogo 1.0; a tabela Cargo da wiki ainda não tem a 1.0);
- gera a rota dos Atos 1–6 com o Claude (pesquisa web + redação), só para os atos cujas fontes mudaram;
- valida tudo e abre PR por uma Action diária ou manual.

Decisões do Bruno: Sonnet 5.5, teto de US$ 5 por execução, checagem diária, o Claude só roda quando há mudança. Única mudança no app: `altAreaIds` para as variantes de área.

**Próximos passos:**
1. Executar o plano da Fase 3 numa sessão nova (subagent-driven). A Task 15 precisa do Bruno para criar o secret `ANTHROPIC_API_KEY`, liberar a criação de PR pela Action e fazer a primeira execução.
2. Layouts: os dois autores (do Path of Levelling 2 e o Lolcohol) já autorizaram o uso das imagens dos Atos 1–4, segundo o Bruno (17/12/2026). Antes de incluir as imagens, confirmar com o Bruno o texto de crédito e se elas ficam no repositório ou são baixadas do site.
3. Planos das fases 4 (data loader), 5 (janela mapa) e 6 (empacotamento).

**Como rodar:**
- Instalar: `pnpm --dir app install`
- Abrir o app: `cd app && pnpm tauri dev`. O `main.rs` já define `GDK_BACKEND=x11` e `WEBKIT_DISABLE_DMABUF_RENDERER=1`.
- Testes: `cargo test --manifest-path app/src-tauri/Cargo.toml` e `pnpm --dir app vitest run`
- Config: `~/.config/poe2-overlay/config.toml`. Use `log_path` se a descoberta pela Steam falhar.
- Progresso: `~/.local/state/poe2-overlay/progress.json`
- Em outra máquina: recriar a regra do KWin.
