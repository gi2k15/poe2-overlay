# HANDOFF

**Objetivo:** overlay para Linux (CachyOS/KDE Wayland) que guia a campanha do Path of Exile 2 1.0 com o máximo de dicas e com layouts de mapa. Ele lê o `Client.txt` e mostra o guia da zona atual.

**Feito (na `main`):**
- **Fase 1, spike:** a janela fica por cima do jogo, o clique atravessa e os atalhos globais funcionam com o jogo em foco. O resultado está em `docs/superpowers/spike-result.md`.
- **Fase 2, núcleo local (`app/`):**
  - lê o log (parser, tail e descoberta pela Steam);
  - tem config, progresso por personagem e a janela guia conforme o mockup;
  - tem modo edição (opacidade, fonte, personagem, mover e redimensionar);
  - segue a rota de exemplo do Ato 1 (`data/`).
- **Testes:** 99 em Rust (94 + 5 com o `Client.txt` real anonimizado) e 57 em Vitest. Tarefas 1 a 15 revisadas, mais a revisão final do branch.

**Decisões:**
- **Stack e jogo:** Tauri 2 + TS sem framework, em XWayland, com o jogo em janela sem borda.
- **Atalhos:** Alt+↓/↑ (presos à visita), Alt+→, F9 para o modo edição (o Esc só vale dentro dele), F10 para mostrar e ocultar e F8 para o guia completo.
- **Cor:** cinza `#999999`.
- **Ajustes do spike:** o F10 esconde por CSS, sem `hide()`. O Esc tem flush pelo re-registro da tecla de edição, por um bug do `global-hotkey` 0.8. Usa `WEBKIT_DISABLE_DMABUF_RENDERER=1` (NVIDIA). A geometria é salva em pixels físicos.
- **Arquivos inválidos:** um `config.toml` inválido nunca é sobrescrito. Um `progress.json` ilegível vai para `.corrupt`.

**Requisito do sistema:** a regra do KWin `[poe2overlay-keep-above]` em `~/.config/kwinrulesrc`. Ela vale para a classe `^(spike|poe2-overlay)\s` (regex, completa) e força acima, camada overlay e sem foco. O PoE2 se declara em tela cheia e, sem essa regra, cobre o overlay. Há backup em `~/.config/kwinrulesrc.bak-poe2overlay`.

**Estado atual:** todo o código está pronto, revisado e na `main`. O Bruno testou com o jogo (17/12): zona, cidade, atalhos, modo edição (F9/Esc/slider), Alt+Tab e F10 passaram. O teste achou um deadlock (o handler do atalho bloqueava a thread de eventos do X11 enquanto a thread principal esperava por ela), corrigido com uma fila de ações em `lib.rs` (`Dispatcher`). Regra: nunca bloquear dentro de um handler de atalho. Outro achado do teste: com a janela transparente e o WebKit sem DMA-BUF, um repaint parcial (hover de slider/select, caret) apaga o resto da janela. `app/src/repaint.ts` força um repaint total no mesmo quadro de cada evento de ponteiro, foco ou input (camada `#repaint-layer`), e o caret do campo de fonte fica invisível.

**Rumo novo (18/12): sem API do Claude.** A API exige créditos pagos à parte do plano Pro, então o pipeline LLM foi removido (`272ebc6`). A rota (`data/route.json`) agora é escrita localmente pelo Claude Code (pesquisa na web + dados do RePoE/wiki) e o Bruno sobe pelo GitHub. O `pipeline/` ficou só determinístico: `poe2route areas` gera `data/areas.json` (RePoE, versão 1.0.0.5.2, já gerado) e `poe2route validate [--acts 1,2] [--offline]` confere a rota (schema, cobertura de áreas, recompensas da wiki, marcações, ≥2 domínios e ≥1 URL de fato, cópia literal). Notas de pesquisa: `pipeline/state/facts/act-N.json` (as URLs citadas num passo precisam estar ali). Sem workflow de geração; `ci.yml` testa pipeline e app.

**Ato 2 feito (19/12):** 17 visitas (`G2_3` Halani Gates duas vezes, com `altAreaIds`), 4 recompensas permanentes (+2 pontos de Weapon Set em Keth e em Deshar, +1 Charm Slot e bônus em Valley of the Titans, +10% resistência a raio nos Spires), opcionais (Balbala/Trial of the Sekhemas, Kabala, Ancient Vows, Tradition's Toll). Validado online sem erros nem avisos (`validate --acts 2`). Excluídos: 5 áreas Conquerors, `G2_13` (Trial) e `G2_11` (The Dreadnought's Wake, ausente das três fontes; confirmar no jogo). Ordem após Jamanra segue o Maxroll (as rotas do ato podem ser feitas em qualquer ordem). Na recompensa do Relic Altar o Maxroll diz "30% de duração do charm", mas wiki e poe2db dizem "15% de recuperação de mana por Flasks": usei a wiki. Falta conferir no jogo: se o Sun/Kabala Clan Relic ficam mesmo onde as fontes dizem, e a transição Spires→Caravan→Dreadnought.

**Atos 4–6 feitos (19/12), com ressalvas:** Ato 4 com 15 visitas e 5 recompensas permanentes conferidas com a wiki (Journey's End, Whakapanu Island, Eye of Hinekora, Halls of the Dead, Abandoned Prison); validado online sem erros nem avisos. O Ato 4 é não linear (ilhas em qualquer ordem, nível sobe ao concluir as outras): segui a ordem sugerida do Maxroll; Journey's End, Eye of Hinekora e Halls of the Dead são puláveis; Isle of Decay, Brinerot Cove, Plunder's Point e Trial of the Ancestors ficaram em `excluded`. **Atos 5 (17 visitas) e 6 (7 visitas) são só esqueleto:** o Maxroll ainda não os cobre, então vêm da ordem do mapa da wiki e dos chefes/missões da wiki e do poe2db (≥2 domínios), sem recompensas, sem dicas e sem fim de ato detalhado; a ordem entre áreas vizinhas (por exemplo Plaza of Patrons/Grand Arena, Hallowed Tombs/Blighted Crypt, Fallen Estates/Den of Pleasure, Estate of the High Templar/Undercroft) é inferida e pode divergir do jogo; o aviso de "sem tabela de recompensas na wiki" é esperado. Falta conferir tudo no jogo e enriquecer os Atos 5–6 quando houver guias.

**Ato 3 feito (19/12):** 16 visitas, 5 recompensas permanentes (+2 pontos de Weapon Set em Jungle Ruins e em Aggorat, bênção à escolha em The Venom Crypts, +10% resistência a fogo em Jiquani's Machinarium, +30 Spirit em The Azak Bog), com Venom Crypts, Azak Bog e Molten Vault como visitas puláveis. Validado online sem erros nem avisos (`validate --acts 3`). Excluídos: 4 áreas Conquerors, Mystic Refuge, Trial/Temple of Chaos e `G3_15` (Library of Kamasa, ausente das três fontes; confirmar no jogo). Divergências entre fontes: o Azak Bog sai de The Matlan Waterways (Maxroll) ou de Infested Barrens (poe2db), segui o Maxroll; Matlan Waterways é sem waypoint no texto e com waypoint na tabela do poe2db; usei sem. Falta conferir no jogo: ordem Marsh → Jungle Ruins → Infested Barrens → Chimeral Wetlands e a volta pelo Sanctum até Matlan Waterways.

**Ato 1 feito:** `data/route.json` tem só o Ato 1 (20 visitas, 5 recompensas permanentes, 5 áreas Conquerors e `G1_10` em `excluded`), validado online sem erros nem avisos. Fontes: poe2wiki, Maxroll e poe2db (Destructoid, Overgear, Mobalytics, game8 dão 403 ao leitor). **Falta revisar no jogo.**

**Overlay só com o jogo em foco (18/12):** `focus.rs` (x11rb, polling 300 ms de `_NET_ACTIVE_WINDOW`) esconde o overlay por CSS quando a janela ativa não é o PoE2 (`steam_app_2694490`/título `Path of Exile 2`) nem o próprio app; F10 e modo edição continuam valendo; desligar com `only_when_game_focused = false` no `config.toml`. Não verificado no jogo: se `_NET_ACTIVE_WINDOW` muda no Alt+Tab (com app Wayland nativo ativo o valor é fixo, 0x200000, e o overlay deve esconder).

**Guia completo (F8) — código pronto na `main` (18/12), falta só o teste com o jogo (Tarefa 7):** janela `full-guide` sem decoração e OPACA (a versão transparente piscava/abria só com a barra de rolagem no WebKit sem DMA-BUF, mesmo com hide por CSS e repaint periódico; F8 usa `hide()`/`show()` nativos e o estado `SHOWN`) (arrasta pelo cabeçalho, ✕ oculta, alça no canto redimensiona; posição/tamanho em `[full_guide_window]` (a opacidade do config não tem efeito aqui) do `config.toml`, salvos ao ocultar; criada oculta) com a rota inteira; clicar num passo move a posição (`goto_step`, valida índices, salva); atualiza sozinha pelo evento `full-guide`. Fechar o overlay encerra o app. Spec: `docs/superpowers/specs/2026-12-18-guia-completo-design.md`; plano: `docs/superpowers/plans/2026-12-18-guia-completo.md`. Tarefas 1–6 revisadas (revisão final feita). **Regras do KWin (18/12):** a do overlay casa classe e título `poe2-overlay`; uma segunda regra `[poe2overlay-full-guide]` (título exato `Guia completo — poe2-overlay`, acima/overlay, aceita foco) mantém o guia completo por cima do jogo após o Alt+Tab (backups `.bak-guia-completo` e `.bak-guia-completo-2`; a segunda ainda não foi testada). Antes: casa classe `^(spike|poe2-overlay)\s` **e** título exato `poe2-overlay` (backup `~/.config/kwinrulesrc.bak-guia-completo`). **Pendente (Tarefa 7):** testar com o jogo: foco ao apertar F8 com o jogo em tela cheia (prevenção de roubo de foco do KWin), falhas de repaint na janela nova (se houver, chamar `installFullRepaint(document, root)` em `full.ts`), F8 repetido sem travar, Alt+Tab/barra de tarefas. Para recriar em outra máquina (depois do backup `cp ~/.config/kwinrulesrc ~/.config/kwinrulesrc.bak-guia-completo`): `kwriteconfig6 --file kwinrulesrc --group poe2overlay-keep-above --key title poe2-overlay`, `... --key titlematch 1`, `qdbus6 org.kde.KWin /KWin reconfigure`. Minors deixados: salvar config clona antes do `SaveLock` (pode perder a geometria numa corrida rara), `hide_full_guide` faz I/O síncrono, `cargo fmt` (rustfmt não instalado; `generate_handler!` irregular), `app.exit` pode ser chamado duas vezes no encerramento (inofensivo), clique numa visita à frente recolhe as anteriores.

**Próximos passos:**
0. Tarefa 7 do Guia completo: o Bruno testa com o jogo (F8, foco, repaint); reiniciar o app antes.
1. Bruno confere o Ato 1 jogando (ordem, textos, tamanho dos passos); ajustamos o formato antes dos outros atos.
2. Enriquecer os Atos 5–6 (recompensas, opcionais, dicas) quando surgirem guias; conferir os Atos 2–6 no jogo.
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
