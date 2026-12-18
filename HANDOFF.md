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

**Fase 3, pipeline (18/12, Tasks 1–14 feitas e na `main`):** `pipeline/` (Python, uv, pacote `poe2route`) gera `data/areas.json` (RePoE, sem LLM) e `data/route.json` (Atos 1–6, Claude Sonnet 5.5 em duas chamadas por ato: pesquisa com web search + redação estruturada). Só regenera atos cuja fonte mudou; valida (schema, cobertura, recompensas, marcações, ≥2 domínios e ≥1 URL de fato, cópia literal); teto de US$ 5 por execução. Contrato em `contract/` (+ `altAreaIds` no app). Workflows: `ci.yml` e `route-pipeline.yml` (diária 06:17 UTC + manual; PR na branch `route/auto`). 132 testes Python, 77 Rust. Saída da CLI: 1 erros, 2 falha de fonte, 3 falhas de ato sem mudança. `data/` ainda tem a rota de exemplo.

**Próximos passos:**
1. **Task 15 (precisa do Bruno):** `gh secret set ANTHROPIC_API_KEY --repo gi2k15/poe2-overlay`; `gh api -X PUT repos/gi2k15/poe2-overlay/actions/permissions/workflow -f default_workflow_permissions=read -F can_approve_pull_request_reviews=true`; depois `gh workflow run route-pipeline.yml -f force=true` e `gh run watch`. Conferir: `web_search_20250305` aceito pelo sonnet-5-5, reenvio do `content`, `fallbacks`, custo/duração por ato (ajustar `estimated_usd_per_act`), fatos descartados. Não editar a rota à mão: ajustar prompt (subir `PROMPT_VERSION`) ou validador. Atualizar este HANDOFF e o spec ("Decisões do plano da Fase 3") ao fim.
2. Layouts: os dois autores (Path of Levelling 2 e Lolcohol) autorizaram o uso das imagens dos Atos 1–4 (17/12). Antes, confirmar o texto de crédito e se ficam no repositório ou são baixadas.
3. Planos das fases 4 (data loader; remapear o progresso por `areaId` ao trocar de rota), 5 (janela mapa) e 6 (empacotamento).
4. Pendências menores: `excluded` do rascunho sem checagem de id/ato; e-mail do autor em `pipeline/pyproject.toml` (repo público); `{boss:…}` não validado.

**Como rodar:**
- Instalar: `pnpm --dir app install`
- Abrir o app: `cd app && pnpm tauri dev`. O `main.rs` já define `GDK_BACKEND=x11` e `WEBKIT_DISABLE_DMABUF_RENDERER=1`.
- Testes: `cargo test --manifest-path app/src-tauri/Cargo.toml`, `pnpm --dir app vitest run` e `uv run --project pipeline pytest pipeline/tests -q`
- Pipeline sem chave: `uv run --project pipeline poe2route run --dry-run`
- Config: `~/.config/poe2-overlay/config.toml`. Use `log_path` se a descoberta pela Steam falhar.
- Progresso: `~/.local/state/poe2-overlay/progress.json`
- Em outra máquina: recriar a regra do KWin.
