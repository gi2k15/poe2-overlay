# HANDOFF

**Objetivo:** overlay para Linux (CachyOS/KDE Wayland) que guia a campanha do Path of Exile 2 1.0 com o máximo de dicas e com layouts de mapa. Ele lê o `Client.txt` e mostra o guia da zona atual.

**Feito (na `main`):**
- **Fase 1, spike:** a janela fica por cima do jogo, o clique atravessa e os atalhos globais funcionam com o jogo em foco. O resultado está em `docs/superpowers/spike-result.md`.
- **Fase 2, núcleo local (`app/`):**
  - lê o log (parser, tail e descoberta pela Steam);
  - tem config, progresso por personagem e a janela guia conforme o mockup;
  - tem modo edição (opacidade, fonte, personagem, mover e redimensionar);
  - segue a rota de exemplo do Ato 1 (`data/`).
- **Testes (23/12):** 217 em Rust (212 + 5 com o `Client.txt` real anonimizado), 88 em Vitest e 112 em pytest.

**Decisões:**
- **Stack e jogo:** Tauri 2 + TS sem framework, em XWayland, com o jogo em janela sem borda.
- **Atalhos:** Alt+↓ conclui o passo atual (no último passo da visita avança para a próxima) e Alt+↑ desmarca o anterior dentro da visita, Alt+→, F9 para o modo edição (o Esc só vale dentro dele), F10 para mostrar e ocultar e F11 para o guia completo (F8 é o screenshot do jogo; atalhos não podem repetir os do jogo, conferir `[ACTION_KEYS]` no `poe2_production_Config.ini`).
- **Cor:** cinza `#999999`.
- **Ajustes do spike:** o F10 esconde por CSS, sem `hide()`. O Esc tem flush pelo re-registro da tecla de edição, por um bug do `global-hotkey` 0.8. Usa `WEBKIT_DISABLE_DMABUF_RENDERER=1` (NVIDIA). A geometria é salva em pixels físicos.
- **Arquivos inválidos:** um `config.toml` inválido nunca é sobrescrito. Um `progress.json` ilegível vai para `.corrupt`.

**Janelas (Fase 6, parte 1, 23/12):** overlay e guia completo são X11 `override-redirect` (`unmanaged.rs`): ficam por cima do jogo **sem regra no KWin** nem em outro desktop. Testado só no KDE; nos demais com XWayland é experimental; jogo como cliente Wayland nativo não é suportado. Consequências:
- O gerenciador não move nem dá teclado a essas janelas. Mover e redimensionar são do app (`drag.ts` mede o ponteiro; `drag.rs` + `geometry.rs` calculam, aplicam e gravam **ao soltar**; é o único caminho de gravação). Controles só com mouse: nada de `<select>`, campo de texto ou `startDragging`.
- `make_unmanaged` declara a janela "decorada" de propósito: sem isso o tao/Tauri captura o clique a 5 px da borda e a alça morre.
- `placement.rs` corrige a posição ao abrir, ao entrar na edição, no F11 e quando o jogo ganha foco (monitor desligado), sem regravar o config. O `focus.rs` roda sempre e reergue as janelas quando o jogo ganha foco.
- Testado pelo Bruno no KDE com o jogo e sem as regras do KWin (24/12): passou, inclusive entre dois monitores. As regras antigas foram apagadas (backup `~/.config/kwinrulesrc.bak-janela-universal`). O overlay só dentro do jogo também passou. Falta testar no jogo: monitor desligado com o app aberto, `only_when_game_focused = false` e trocar entre dois personagens.
- **Só dentro do jogo (24/12):** o overlay some no login e na seleção de personagem (`log/world.rs`). Entrar = `Generating level`; sair = cena `(null)` seguida de `(unknown)` (menu principal), nova conexão ao servidor de login, queda, jogo abrindo ou fechando. A loja do jogo também mostra `(unknown)`, mas vinda de uma cena com nome. Vale também com `only_when_game_focused = false`; o modo edição e o guia completo (F11) continuam abrindo no menu, e sem `Client.txt` o overlay aparece para mostrar o aviso.
- **Personagem pelo log antigo (24/12):** ao abrir, `log/history.rs` lê o log inteiro e usa o último personagem que subiu de nível. Não troca um personagem já em uso, só o acrescenta à lista.

**Estado atual:** todo o código está pronto, revisado e na `main`. O Bruno testou com o jogo (17/12): zona, cidade, atalhos, modo edição (F9/Esc/slider), Alt+Tab e F10 passaram. O teste achou um deadlock (o handler do atalho bloqueava a thread de eventos do X11 enquanto a thread principal esperava por ela), corrigido com uma fila de ações em `lib.rs` (`Dispatcher`). Regra: nunca bloquear dentro de um handler de atalho. Outro achado do teste: com a janela transparente e o WebKit sem DMA-BUF, um repaint parcial (hover de slider/select, caret) apaga o resto da janela. `app/src/repaint.ts` força um repaint total no mesmo quadro de cada evento de ponteiro, foco ou input (camada `#repaint-layer`), e o caret do campo de fonte fica invisível.

**Rumo novo (18/12): sem API do Claude.** A API exige créditos pagos à parte do plano Pro, então o pipeline LLM foi removido (`272ebc6`). A rota (`data/route.json`) agora é escrita localmente pelo Claude Code (pesquisa na web + dados do RePoE/wiki) e o Bruno sobe pelo GitHub. O `pipeline/` ficou só determinístico: `poe2route areas` gera `data/areas.json` (RePoE, versão 1.0.0.5.2, já gerado) e `poe2route validate [--acts 1,2] [--offline]` confere a rota (schema, cobertura de áreas, recompensas da wiki, marcações, ≥2 domínios e ≥1 URL de fato, cópia literal). Notas de pesquisa: `pipeline/state/facts/act-N.json` (as URLs citadas num passo precisam estar ali). Sem workflow de geração; `ci.yml` testa pipeline e app.

**Ato 2 feito (19/12):** 17 visitas (`G2_3` Halani Gates duas vezes, com `altAreaIds`), 4 recompensas permanentes (+2 pontos de Weapon Set em Keth e em Deshar, +1 Charm Slot e bônus em Valley of the Titans, +10% resistência a raio nos Spires), opcionais (Balbala/Trial of the Sekhemas, Kabala, Ancient Vows, Tradition's Toll). Validado online sem erros nem avisos (`validate --acts 2`). Excluídos: 5 áreas Conquerors, `G2_13` (Trial) e `G2_11` (The Dreadnought's Wake, ausente das três fontes; confirmar no jogo). Ordem após Jamanra segue o Maxroll (as rotas do ato podem ser feitas em qualquer ordem). Na recompensa do Relic Altar o Maxroll diz "30% de duração do charm", mas wiki e poe2db dizem "15% de recuperação de mana por Flasks": usei a wiki. Falta conferir no jogo: se o Sun/Kabala Clan Relic ficam mesmo onde as fontes dizem, e a transição Spires→Caravan→Dreadnought.

**Atos 4–6 feitos (19/12), com ressalvas:** Ato 4 com 15 visitas e 5 recompensas permanentes conferidas com a wiki (Journey's End, Whakapanu Island, Eye of Hinekora, Halls of the Dead, Abandoned Prison); validado online sem erros nem avisos. O Ato 4 é não linear (ilhas em qualquer ordem, nível sobe ao concluir as outras): segui a ordem sugerida do Maxroll; Journey's End, Eye of Hinekora e Halls of the Dead são puláveis; Isle of Decay, Brinerot Cove, Plunder's Point e Trial of the Ancestors ficaram em `excluded`. **Atos 5 (17 visitas) e 6 (7 visitas) são só esqueleto:** o Maxroll ainda não os cobre, então vêm da ordem do mapa da wiki e dos chefes/missões da wiki e do poe2db (≥2 domínios), sem recompensas, sem dicas e sem fim de ato detalhado; a ordem entre áreas vizinhas (por exemplo Plaza of Patrons/Grand Arena, Hallowed Tombs/Blighted Crypt, Fallen Estates/Den of Pleasure, Estate of the High Templar/Undercroft) é inferida e pode divergir do jogo; o aviso de "sem tabela de recompensas na wiki" é esperado. Falta conferir tudo no jogo e enriquecer os Atos 5–6 quando houver guias.

**Ato 3 feito (19/12):** 16 visitas, 5 recompensas permanentes (+2 pontos de Weapon Set em Jungle Ruins e em Aggorat, bênção à escolha em The Venom Crypts, +10% resistência a fogo em Jiquani's Machinarium, +30 Spirit em The Azak Bog), com Venom Crypts, Azak Bog e Molten Vault como visitas puláveis. Validado online sem erros nem avisos (`validate --acts 3`). Excluídos: 4 áreas Conquerors, Mystic Refuge, Trial/Temple of Chaos e `G3_15` (Library of Kamasa, ausente das três fontes; confirmar no jogo). Divergências entre fontes: o Azak Bog sai de The Matlan Waterways (Maxroll) ou de Infested Barrens (poe2db), segui o Maxroll; Matlan Waterways é sem waypoint no texto e com waypoint na tabela do poe2db; usei sem. Falta conferir no jogo: ordem Marsh → Jungle Ruins → Infested Barrens → Chimeral Wetlands e a volta pelo Sanctum até Matlan Waterways.

**Ato 1 feito:** `data/route.json` tem só o Ato 1 (20 visitas, 5 recompensas permanentes, 5 áreas Conquerors e `G1_10` em `excluded`), validado online sem erros nem avisos. Fontes: poe2wiki, Maxroll e poe2db (Destructoid, Overgear, Mobalytics, game8 dão 403 ao leitor). **Falta revisar no jogo.**

**Overlay só com o jogo em foco (18/12):** `focus.rs` (x11rb, polling 300 ms de `_NET_ACTIVE_WINDOW`) esconde o overlay por CSS quando a janela ativa não é o PoE2 (`steam_app_2694490`/título `Path of Exile 2`) nem o próprio app; F10 e modo edição continuam valendo; desligar com `only_when_game_focused = false` no `config.toml`. Não verificado no jogo: se `_NET_ACTIVE_WINDOW` muda no Alt+Tab (com app Wayland nativo ativo o valor é fixo, 0x200000, e o overlay deve esconder).

**Guia completo (F11), ajustes concluídos na `main` (19/12):** F11 só abre com o jogo em foco (`only_when_game_focused`); atos colapsáveis (a escolha do leitor é lembrada entre re-renders); passos com `reward`; conclusão por passo com `done` em `progress.json` (clique alterna, Shift+clique alterna este e os anteriores; o cursor só avança; progresso antigo é migrado); legendas de atalho fixas na base das duas janelas (cinza `#999999`, tecla do F11 vinda do config). Janela `full-guide` sem decoração e OPACA (a transparente piscava no WebKit sem DMA-BUF); F11 usa `hide()`/`show()` e o estado `SHOWN`; arrasta pelo cabeçalho, ✕ oculta, geometria em `[full_guide_window]` do `config.toml`. Spec: `docs/superpowers/specs/2026-12-19-guia-completo-ajustes-design.md`. Minor: `cargo fmt` indisponível.

**Ícone na bandeja (23/12):** `tray.rs` (Tauri `tray-icon`; requer `libayatana-appindicator`, e sem ela o app abre com aviso). Menu: overlay (F10), guia completo (abre mesmo sem o jogo em foco), modo edição (F9), abrir `config.toml` e Sair (salva a geometria). O menu só enfileira no `Dispatcher`. Conferido via D-Bus: guia, edição, config e Sair. O Tauri não emite clique no ícone no Linux. O ícone ainda é o padrão do Tauri (`app/src-tauri/icons/`).

**Próximo grande passo: Fase 6, parte 2 (distribuição)**, com design próprio: download, instalação, instruções, licença e conteúdo de terceiros.

**Próximos passos:**
0. **Bruno testa no jogo (reiniciar o app antes):** F11 com outro app em foco (não deve abrir), F11 com o jogo (foco, repaint, F11 repetido, Alt+Tab), Shift+clique entre atos, progresso antigo abrindo no mesmo passo, legenda na base com poucos passos nas duas janelas.
1. Bruno confere o Ato 1 jogando (ordem, textos, tamanho dos passos); ajustamos o formato antes dos outros atos.
2. Enriquecer os Atos 5–6 (recompensas, opcionais, dicas) quando surgirem guias; conferir os Atos 2–6 no jogo.
3. Layouts (janela de mapa, Fase 5) **em espera**: o Bruno só aceita fontes atualizadas depois do 1.0 e hoje não há nenhuma (Path of Levelling 2 e Mobalytics são de antes de 11/12/2026; Maxroll, wiki e poe2db não têm mapas). Design pronto, com a direção "baixar sob demanda com cache e commit fixo", em `docs/superpowers/specs/2026-12-19-mapa-layouts-design.md`. `scripts/update-guides` vigia a data das imagens (`LAYOUT_SOURCES`) e avisa quando houver fonte pós-1.0; os autores (Kami-Guru, Lolcohol) autorizaram o uso dos Atos 1–4 em 17/12, mas isso não resolve a defasagem.
4. Fase 4 (data loader) concluída no código; falta o Bruno verificar: abrir o app com rede e ver o cache em `~/.cache/poe2-overlay/data/`. Depois: Fase 5 (mapa, em espera, item 3) e Fase 6 (empacotamento).
5. Limpeza menor: os docs do plano da Fase 3 (`docs/superpowers/plans/2026-12-17-pipeline-rota.md`) descrevem o pipeline com LLM, hoje obsoleto; e-mail do autor em `pipeline/pyproject.toml`.

**Data loader (Fase 4):** o app lê `~/.cache/poe2-overlay/data/` (o cache só vale com o mesmo hash dos dados embutidos), baixa do `main` ao abrir, em segundo plano, e a rota nova vale na próxima abertura (aviso no rodapé). O progresso é remapeado por âncora de zona. `auto_update_data` e `data_url` ficam no `config.toml`. O `raw.githubusercontent` pode levar ~5 min para refletir um push. Em `pnpm tauri dev` (build de debug) o cache e o download ficam desligados, para a rota local valer; use `POE2_DATA_UPDATE=1` para testar o loader. O `update-guides` carimba `generatedAt` quando a rota muda.

**Atualizar os guias:** `scripts/update-guides` baixa o RePoE (atualiza `data/areas.json`), valida a rota online e relata mudanças de versão/áreas e pontos a rever (`pipeline/out/update-report.md`). Se houver áreas mudadas ou problemas, chama `claude -p` local (plano Pro; remove `ANTHROPIC_API_KEY` do ambiente, nunca usa a API paga) para propor edições em `data/route.json` e nos fatos; nunca faz commit nem push, o diff fica para revisar. Flags: `--check-only` (só relata), `--no-claude`, `--model`. Só a versão do jogo mudar é aviso (em 19/12 o RePoE está em 1.0.0.5.3 e a rota em 1.0.0.5.2, sem áreas mudadas). Testes em `pipeline/tests/test_update_guides.py`.

**Como rodar:**
- Instalar: `pnpm --dir app install`
- Abrir o app: `cd app && pnpm tauri dev`. O `main.rs` já define `GDK_BACKEND=x11` e `WEBKIT_DISABLE_DMABUF_RENDERER=1`.
- Testes: `cargo test --manifest-path app/src-tauri/Cargo.toml`, `pnpm --dir app vitest run` e `uv run --project pipeline --frozen pytest pipeline/tests -q`
- Pipeline: `uv run --project pipeline poe2route areas` e `... validate`
- Config: `~/.config/poe2-overlay/config.toml`. Use `log_path` se a descoberta pela Steam falhar.
- Progresso: `~/.local/state/poe2-overlay/progress.json`
- Em outra máquina: nada a configurar no desktop.
