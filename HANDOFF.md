# HANDOFF

**Objetivo:** overlay para Linux (CachyOS/KDE Wayland) que guia a campanha do Path of Exile 2 1.0 com o máximo de dicas e com layouts de mapa. Ele lê o `Client.txt` e mostra o guia da zona atual.

**Feito:** design aprovado (`docs/superpowers/specs/2026-12-16-overlay-campanha-design.md`, mockup `overlay.mockup.html`). Plano das fases 1–2 em `docs/superpowers/plans/2026-12-16-spike-e-nucleo-local.md` (16 tarefas, pedido de permissão no Apêndice A). Execução com subagent-driven no branch `feat/spike-nucleo` (worktree `.worktrees/spike-nucleo`): **Task 1 (spike) concluída e revisada**; Task 2 (checklist com o jogo) em andamento.

**Decisões principais:** Tauri 2 + TS sobre XWayland, jogo em janela sem borda. Click-through; Alt+↓/↑ passos, Alt+→ layout, F9 edição (Esc só dentro dele), F10 mostrar/ocultar. Cinza `#999999`. Rota gerada pelo pipeline; layouts do Path of Levelling 2 só com permissão.

**Descobertas do spike (levar para a Task 13 e o `spike-result.md`):**
- GPU NVIDIA RTX 5070 + webkit2gtk 2.54: precisa de `WEBKIT_DISABLE_DMABUF_RENDERER=1`, senão a janela não desenha ("Failed to create GBM buffer").
- O PoE2 (`steam_app_2694490`) se declara tela cheia mesmo sem borda e cobre "manter acima". Solução: regra do KWin `[poe2overlay-keep-above]` em `~/.config/kwinrulesrc` (classe `^(spike|poe2-overlay) `, acima + camada overlay + sem foco). Backup em `~/.config/kwinrulesrc.bak-poe2overlay`. O app real precisa ter WM_CLASS `poe2-overlay`.
- Bug do `global-hotkey` 0.8 (X11): `unregister` não dá flush e o Esc fica preso. Contorno: depois do unregister, `register` de um atalho já ativo (F9) para forçar o flush.
- `hide()`/`show()` no X11 deixa frame parcial. O F10 deve esconder por CSS e ligar o click-through, sem desmapear a janela.
- Checklist rodada 1: itens 1–6 ok; 7 (Esc) e o frame parcial falharam, já corrigidos no commit `0980421`, faltando reteste.

**Próximos passos:**
1. Reteste do Bruno: item 6 (F10 + skill), item 7 (F9 → Esc sai → Esc abre menu do jogo), Alt+Tab sem F10. Mandar `plasmashell --version`.
2. Escrever `docs/superpowers/spike-result.md` (Task 2 Step 6–7), com `variaveis_ambiente: GDK_BACKEND=x11 WEBKIT_DISABLE_DMABUF_RENDERER=1` e a regra do KWin.
3. Seguir o plano da Task 3 em diante no mesmo branch. O ledger está em `.worktrees/spike-nucleo/.superpowers/sdd/2026-12-16-spike-e-nucleo-local/progress.md` (só nesta máquina).
4. Revisar e enviar o pedido de permissão (Apêndice A). Depois: planos das fases 3–6.

**Como rodar o spike:**
`cd .worktrees/spike-nucleo/spike && WEBKIT_DISABLE_DMABUF_RENDERER=1 GDK_BACKEND=x11 pnpm tauri dev` (em outra máquina: `git worktree add .worktrees/spike-nucleo feat/spike-nucleo` e `pnpm install` em `spike/`).
