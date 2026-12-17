# HANDOFF

**Objetivo:** overlay para Linux (CachyOS/KDE Wayland) que guia a campanha do Path of Exile 2 1.0 com o máximo de dicas e com layouts de mapa. Ele lê o `Client.txt` e mostra o guia da zona atual.

**Feito:** design aprovado (`docs/superpowers/specs/2026-12-16-overlay-campanha-design.md`) com mockup (`overlay.mockup.html`). Plano das fases 1 e 2 (spike + núcleo local) em `docs/superpowers/plans/2026-12-16-spike-e-nucleo-local.md`, com 16 tarefas e o rascunho do pedido de permissão dos layouts no Apêndice A. Licença MIT adicionada.

**Decisões principais:** Tauri 2 + TS sobre XWayland, com o jogo em janela sem borda. Click-through; Alt+↓/↑ passos (presos à visita atual), Alt+→ layout, F9 modo edição (Esc só dentro dele), F10 mostrar/ocultar. Cinza `#999999` no lugar do `#777`/`#888` do mockup, por causa do contraste de 7:1. Rota gerada pelo pipeline (GitHub Action + API do Claude), fatos em ≥2 fontes, PR incremental. Layouts dos Atos 1–4 do Path of Levelling 2 só com permissão.

**Descobertas:** o `Client.txt` da 1.0 já existe em `~/Games/Steam/steamapps/common/Path of Exile 2/logs/` e foi autorizado como fixture (anonimizado). Ele não tem a linha `You have entered` e usa CRLF. Há áreas `Conquerors_*`, `Abyss_*` e `Sanctum_*` para conferir no plano do pipeline.

**Estado atual:** plano escrito, ainda sem código.

**Próximos passos:**
1. Executar o plano numa sessão nova (recomendado: subagent-driven), começando pelo spike (Tasks 1–2, que precisam do jogo aberto).
2. Revisar e enviar o pedido de permissão (Apêndice A do plano).
3. Depois: planos das fases 3 (pipeline), 4 (data loader), 5 (janela mapa) e 6 (empacotamento).

**Como rodar:** ainda não há nada para rodar.
