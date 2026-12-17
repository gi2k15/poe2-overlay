# HANDOFF

**Objetivo:** overlay para Linux (CachyOS/KDE Wayland) que guia a campanha do Path of Exile 2 1.0 com o máximo de dicas e com layouts de mapa. Ele lê o `Client.txt` e mostra o guia da zona atual.

**Feito (branch `feat/spike-nucleo`, worktree `.worktrees/spike-nucleo`):**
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

**Estado atual:** todo o código está pronto e revisado. Falta o teste manual com o jogo (Task 16, Step 1) e o merge na `main`.

**Próximos passos:**
1. Teste manual do Bruno, com o PoE2 aberto e um personagem no Ato 1:
   - o guia segue a zona sozinho e a cidade não muda o passo;
   - Alt+↓/↑ funcionam com o jogo em foco;
   - F9: a barra aparece, o slider muda a opacidade, o campo de fonte aceita teclado (se não aceitar, trocar por botões −/+), dá para arrastar e redimensionar, e o Esc sai do modo;
   - depois de sair, o Esc abre o menu do jogo;
   - o F10 várias vezes e o Alt+Tab não deixam frame parcial;
   - ao reabrir, a posição, o tamanho, a opacidade e a fonte são mantidos;
   - a posição padrão cai no monitor principal (DP-3).
2. Merge de `feat/spike-nucleo` na `main`.
3. Revisar e enviar o pedido de permissão (Apêndice A do plano).
4. Planos das fases 3 (pipeline), 4 (data loader), 5 (janela mapa) e 6 (empacotamento).

**Como rodar:**
- Instalar: `pnpm --dir app install`
- Abrir o app: `cd app && pnpm tauri dev`. O `main.rs` já define `GDK_BACKEND=x11` e `WEBKIT_DISABLE_DMABUF_RENDERER=1`.
- Testes: `cargo test --manifest-path app/src-tauri/Cargo.toml` e `pnpm --dir app vitest run`
- Config: `~/.config/poe2-overlay/config.toml`. Use `log_path` se a descoberta pela Steam falhar.
- Progresso: `~/.local/state/poe2-overlay/progress.json`
- Em outra máquina: `git worktree add .worktrees/spike-nucleo feat/spike-nucleo` e recriar a regra do KWin.
