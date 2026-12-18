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

**Rumo novo (18/12): sem API do Claude.** A API exige créditos pagos à parte do plano Pro, então o pipeline LLM foi removido (`272ebc6`). A rota (`data/route.json`) agora é escrita localmente pelo Claude Code (pesquisa na web + dados do RePoE/wiki) e o Bruno sobe pelo GitHub. O `pipeline/` ficou só determinístico: `poe2route areas` gera `data/areas.json` (RePoE, versão 1.0.0.5.2, já gerado) e `poe2route validate [--acts 1,2] [--offline]` confere a rota (schema, cobertura de áreas, recompensas da wiki, marcações, ≥2 domínios e ≥1 URL de fato, cópia literal). Notas de pesquisa: `pipeline/state/facts/act-N.json` (as URLs citadas num passo precisam estar ali). Sem workflow de geração; `ci.yml` testa pipeline e app.

**Ato 1 feito:** `data/route.json` tem só o Ato 1 (20 visitas, 5 recompensas permanentes, 5 áreas Conquerors e `G1_10` em `excluded`), validado online sem erros nem avisos. Fontes: poe2wiki, Maxroll e poe2db (Destructoid, Overgear, Mobalytics, game8 dão 403 ao leitor). **Falta revisar no jogo.**

**Guia completo (design aprovado em 18/12):** `docs/superpowers/specs/2026-12-18-guia-completo-design.md` (janela normal F8 com a rota inteira; clicar num passo move a posição; atenção à regra do KWin, que casa a mesma classe e tiraria o foco da janela nova). Plano aprovado: `docs/superpowers/plans/2026-12-18-guia-completo.md` (7 tarefas; a 7 é manual: regra do KWin passa a casar também o título exato `poe2-overlay`, teste com o jogo). Execução por subagentes (implementador + revisor por tarefa) numa sessão com Sonnet.

**Próximos passos:**
0. Executar o plano do Guia completo (subagent-driven-development).
1. Bruno confere o Ato 1 jogando (ordem, textos, tamanho dos passos); ajustamos o formato antes dos outros atos.
2. Atos 2–6 (um por vez): pesquisar, escrever, `uv run --project pipeline poe2route validate --acts N`. Atos 5–6 não têm tabela de recompensas na wiki (aviso esperado).
3. Layouts: os dois autores (Path of Levelling 2 e Lolcohol) autorizaram o uso das imagens dos Atos 1–4 (17/12). Confirmar o texto de crédito e se ficam no repositório ou são baixadas.
4. Fases 4 (data loader; remapear o progresso por `areaId` ao trocar de rota), 5 (janela mapa) e 6 (empacotamento).
5. Limpeza menor: os docs do plano da Fase 3 (`docs/superpowers/plans/2026-12-17-pipeline-rota.md`) descrevem o pipeline com LLM, hoje obsoleto; e-mail do autor em `pipeline/pyproject.toml`.

**Como rodar:**
- Instalar: `pnpm --dir app install`
- Abrir o app: `cd app && pnpm tauri dev`. O `main.rs` já define `GDK_BACKEND=x11` e `WEBKIT_DISABLE_DMABUF_RENDERER=1`.
- Testes: `cargo test --manifest-path app/src-tauri/Cargo.toml`, `pnpm --dir app vitest run` e `uv run --project pipeline pytest pipeline/tests -q`
- Pipeline: `uv run --project pipeline poe2route areas` e `... validate`
- Config: `~/.config/poe2-overlay/config.toml`. Use `log_path` se a descoberta pela Steam falhar.
- Progresso: `~/.local/state/poe2-overlay/progress.json`
- Em outra máquina: recriar a regra do KWin.
