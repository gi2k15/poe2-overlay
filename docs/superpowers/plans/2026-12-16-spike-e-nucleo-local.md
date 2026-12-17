# Spike e núcleo local: plano de implementação

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Provar que a janela e os atalhos funcionam por cima do PoE2 no KDE Wayland (spike) e entregar o núcleo local: overlay guia que lê o `Client.txt`, acompanha a rota de exemplo do Ato 1 e salva progresso e configuração.

**Architecture:** O spike descartável em `spike/` testa janela transparente, always-on-top, click-through e dois mecanismos de atalho, e registra a escolha em `docs/superpowers/spike-result.md`. O app real em `app/` mantém a lógica em módulos Rust puros (parser, tail, descoberta, rota, estado, config, `AppCore`), que devolvem `Effect`s; só `lib.rs` e `watcher.rs` tocam no Tauri. A UI em TypeScript sem framework recebe um `GuideView` pronto por evento e só renderiza.

**Tech Stack:** Tauri 2, `tauri-plugin-global-shortcut` 2 (Linux: só X11, via `global-hotkey`/`x11rb`), Rust (serde, serde_json, toml, regex), `ashpd` 0.13 (só no spike, feature `global_shortcuts`), TypeScript + Vite + Vitest (jsdom), pnpm.

**Spec:** `docs/superpowers/specs/2026-12-16-overlay-campanha-design.md` (mockup: `docs/superpowers/specs/overlay.mockup.html`)

## Global Constraints

- Plataforma: só Linux (CachyOS, KDE Plasma em Wayland). O PoE2 roda em **Janela sem borda**; tela cheia exclusiva não é suportada.
- Stack: Tauri 2, backend em Rust em `app/src-tauri`, UI em TypeScript + Vite **sem framework** em `app/src`.
- Janela: XWayland (`GDK_BACKEND=x11`), a menos que `docs/superpowers/spike-result.md` diga `janela: layer-shell`.
- Interação: click-through por padrão; **F9** liga o modo edição (mover, redimensionar, opacidade, tamanho da fonte); **Esc** ou **F9** sai.
- Atalhos padrão: **Alt+↓** avança passo · **Alt+↑** volta passo · **Alt+→** próximo layout · **F9** modo edição · **F10** mostrar/ocultar; todos configuráveis. Não usar Ctrl+X nem Alt+letra.
- Arquivos: `~/.config/poe2-overlay/config.toml` (geometria e opacidade de cada janela, fonte, tamanho da fonte, atalhos, caminho do log); `~/.local/state/poe2-overlay/progress.json`. Respeitar `XDG_CONFIG_HOME` e `XDG_STATE_HOME` quando absolutos.
- Janela guia padrão: canto superior direito, **380 px**, opacidade **82%**.
- Paleta (contraste ≥ 7:1 sobre preto, verificado em teste): texto `#FFFFFF`, buff `#7CFC8A`, quest `#FFD75F`, area `#6FD3FF`, boss `#FF8A8A`, trial `#D7A8FF`, opcional `#B8B8B8` itálico, dica `#FFB86B`.
- Licenças: nada de texto ou imagem de terceiros sem permissão; a rota de exemplo usa só fatos simples reescritos e é marcada como exemplo.
- Idioma: textos da UI, docs e mensagens de commit em português do Brasil com acentuação; identificadores de código em inglês.
- Commits: ao fim de cada tarefa, padrão `feat:`/`test:`/`docs:`/`chore:`. Subagentes **não** fazem push.
- Antes de escrever código que use uma API de biblioteca, consultar a documentação atual (Context7). Dependências entram com `cargo add` / `pnpm add` sem fixar versão, salvo onde o plano diz.

## Review Focus

1. **`Client.txt` real usa CRLF e às vezes CR solto, e o jogo grava linhas pela metade** → nenhuma linha perdida, duplicada ou com `\r` no fim. Teste em Task 5 (`poll_handles_crlf_and_partial_line`).
2. **Overlay aberto antes do jogo, ou `log_path` errado** → o guia mostra um aviso em português e continua tentando; não trava. Testes em Task 6 (`manual_path_missing_returns_none`) e Task 12 (`log_not_found_sets_notice`).
3. **`config.toml` editado à mão com erro, ou `progress.json` corrompido** → valores padrão, aviso, e o arquivo do Bruno não é sobrescrito em silêncio. Testes em Task 7 (`invalid_toml_returns_defaults_and_warning`) e Task 9 (`corrupt_file_is_moved_aside`), e em Task 12 (`save_config_skipped_when_config_invalid`).
4. **Atalho inválido ou repetido no config** → só aquela ação volta ao padrão, com aviso; as outras continuam. Teste em Task 12 (`invalid_hotkey_falls_back_to_default`, `duplicate_hotkey_is_ignored`).
5. **Texto de passo com HTML ou marcação malformada (`{boss:` sem fechar, tipo desconhecido)** → aparece literalmente como texto, nunca vira HTML. Teste em Task 10 (`html_is_never_interpreted`, `malformed_markup_is_literal`).

Fatos do `Client.txt` real desta máquina (11 a 16/12, 1.0), usados no plano: linhas terminam em CRLF; `Generating level N area "ID" with seed S` aparece; `: <Char> (<Classe>) is now level N` aparece; **`You have entered` não aparece nenhuma vez**; cidades são `G1_town`, `G2_town`; hideout é `HideoutShoreline`; há áreas fora do padrão `G[1-6]_*` (`Abyss_Hub`, `Conquerors_*`, `Sanctum_*`). Também existe `LatestClient.txt` (só a sessão atual); o plano segue o spec e acompanha `Client.txt`.

---

## Mapa de arquivos

```
spike/                          descartável (Tasks 1–2)
  src-tauri/src/lib.rs          janela, atalhos (plugin | portal), plano B
  src/main.ts, index.html       contador de atalhos e botão de clique
docs/superpowers/spike-result.md  resultado do spike (Task 2)
data/route.json, data/areas.json  rota de exemplo do Ato 1 (Task 3)
app/src-tauri/src/
  main.rs                       GDK_BACKEND e chamada a run()
  lib.rs                        builder Tauri, janela, comandos, executor de Effect (Task 13)
  watcher.rs                    thread: descoberta + tail + AppCore (Task 13)
  route.rs                      tipos de route.json/areas.json, dados embutidos (Task 3)
  log/mod.rs, log/parser.rs     parse_line (Task 4)
  log/tail.rs                   LogTail (Task 5)
  log/discover.rs               libraryfolders.vdf e caminho manual (Task 6)
  paths.rs, config.rs           XDG e config.toml (Task 7)
  state.rs                      Tracker, Progress, GuideView (Task 8)
  storage.rs                    progress.json (Task 9)
  hotkeys.rs, core.rs           HotkeyAction, bindings, AppCore, Effect (Task 12)
app/src-tauri/tests/fixtures/   client-synthetic.txt, client-1.0-real.txt
app/src/
  types.ts                      espelho de GuideView, Appearance, Snapshot
  palette.ts, markup.ts         paleta, contraste, marcações (Task 10)
  guide.ts, styles.css          janela guia (Task 11)
  edit.ts, main.ts              modo edição e ligação com o Tauri (Task 14)
  *.test.ts                     Vitest
```

---

## Fase 1: Spike

### Task 1: App do spike com janela, click-through e atalhos

**Files:**
- Create: `spike/` (scaffold do create-tauri-app), `spike/src-tauri/src/lib.rs`, `spike/src/main.ts`, `spike/index.html`, `spike/src-tauri/capabilities/default.json`
- Modify: `.gitignore` (criar se não existir: `node_modules/`, `target/`, `dist/`)

**Interfaces:**
- Produces: binário do spike com duas variantes de atalho: padrão (plugin, X11) e `--features portal` com `SPIKE_SHORTCUTS=portal`. Evento `spike-key` com payload `{ name: string, count: number }`; evento `spike-clickthrough` com `boolean`.

- [ ] **Step 1: Gerar o projeto.** Na raiz: `pnpm create tauri-app@latest spike --template vanilla-ts --manager pnpm --identifier io.github.gi2k15.poe2overlay.spike -y` (se as flags mudaram, conferir `pnpm create tauri-app@latest --help`; o equivalente interativo é TypeScript, pnpm, Vanilla, TypeScript). Depois `cd spike && pnpm install && pnpm tauri add global-shortcut`.
- [ ] **Step 2: Janela.** Em `tauri.conf.json` deixar `app.windows` vazio e criar a janela em `setup` com `tauri::WebviewWindowBuilder::new(app, "spike", WebviewUrl::App("index.html".into()))` e `.transparent(true).decorations(false).always_on_top(true).skip_taskbar(true).shadow(false).resizable(true).inner_size(380.0, 300.0).focusable(false).visible(false)`; posicionar no canto superior direito do monitor atual (`current_monitor()`, margem 24 px), chamar `set_ignore_cursor_events(true)` e `show()`. Capability `default.json` com `"windows": ["spike"]`, `core:default`, `core:event:default`.
- [ ] **Step 3: Atalhos pelo plugin.** `tauri_plugin_global_shortcut::Builder::new().with_shortcuts(["Alt+ArrowDown","Alt+ArrowUp","Alt+ArrowRight","F9","F10"])?.with_handler(...)`, reagindo só a `ShortcutState::Pressed`. Cada atalho emite `spike-key` com contador. F9 inverte um `AtomicBool` de click-through, chama `set_ignore_cursor_events` e emite `spike-clickthrough`. F10 alterna `hide()`/`show()`.
- [ ] **Step 4: Atalhos pelo portal (feature `portal`).** `cargo add ashpd --no-default-features --features tokio,global_shortcuts --optional` e `[features] portal = ["dep:ashpd"]`. Se `SPIKE_SHORTCUTS=portal`, não registrar o plugin; em `tauri::async_runtime::spawn`: `ashpd::register_host_app("io.github.gi2k15.poe2overlay.spike".try_into()?)`, `GlobalShortcuts::new()`, `create_session(Default::default())`, `bind_shortcuts(&session, &[…], Default::default())` com cinco `NewShortcut::new(id, descrição).preferred_trigger(trigger)`: `step-next`/`ALT+Down`, `step-prev`/`ALT+Up`, `next-layout`/`ALT+Right`, `edit-mode`/`F9`, `toggle-visible`/`F10`, e consumir `receive_activated()`, despachando pelo `shortcut_id()` para a mesma lógica do Step 3. (Formato do trigger e o nome `preferred_trigger` não foram confirmados no Context7; conferir com `cargo doc -p ashpd --open`.)
- [ ] **Step 5: UI.** `index.html`/`main.ts`: fundo `rgba(0,0,0,0.6)`, texto branco 18 px com "último atalho: X (n)", "click-through: ligado/desligado" e um botão "clique aqui" com contador de cliques. `listen('spike-key')` e `listen('spike-clickthrough')` de `@tauri-apps/api/event`.
- [ ] **Step 6: Verificar que compila e abre.** Run: `cd spike && GDK_BACKEND=x11 pnpm tauri dev`. Expected: janela translúcida sem borda no canto superior direito; F9 muda o texto para "click-through: desligado". Run: `cd spike && SPIKE_SHORTCUTS=portal GDK_BACKEND=x11 pnpm tauri dev --features portal`. Expected: o KDE mostra o diálogo para aceitar os atalhos (ou um erro registrado no terminal, que vai para o resultado do spike).
- [ ] **Step 7: Commit.** `git add .gitignore spike && git commit -m "feat: spike de janela, click-through e atalhos globais"`

### Task 2: Checklist manual com o PoE2 e resultado do spike

Precisa do Bruno no computador, com o PoE2 aberto. O subagente prepara e registra; o Bruno executa e responde.

**Files:**
- Create: `docs/superpowers/spike-result.md`
- Modify (só no plano B): `spike/src-tauri/Cargo.toml`, `spike/src-tauri/src/lib.rs`

**Interfaces:**
- Produces: `docs/superpowers/spike-result.md` com as chaves abaixo; as Tasks 12–14 leem esse arquivo.

```
janela: xwayland | layer-shell
atalhos: plugin-x11 | portal
focusable_false_ok: sim | não     # slider e botão respondem ao mouse com focusable(false)
esc_global_ok: sim | não          # Esc registrado como atalho global só no modo edição
variaveis_ambiente: GDK_BACKEND=x11 [mais alguma]
regras_kwin: (regra usada, se precisou)
observações: …
```

- [ ] **Step 1: Checklist (variante plugin, `GDK_BACKEND=x11`).** PoE2 em Opções > Gráficos > modo de tela **Janela sem borda**, jogo em foco. Marcar cada item:
  1. O overlay fica visível por cima do jogo, inclusive depois de Alt+Tab para outra janela e de volta.
  2. Com click-through ligado, clicar sobre o overlay move o personagem (o clique chega ao jogo).
  3. Alt+↓, Alt+↑, Alt+→, F9 e F10 com o jogo em foco: o contador sobe uma vez por toque e o jogo não reage.
  4. Segurar Alt sozinho (ver loot) não dispara nada.
  5. F9: o botão "clique aqui" passa a contar cliques; F9 de novo volta a deixar o clique passar.
  6. F10 esconde e mostra sem tirar o foco do jogo (uma tecla de skill funciona logo depois).
  7. Registrar temporariamente Esc no handler do F9 (só com click-through desligado) e conferir que Esc sai do modo e, fora dele, abre o menu do jogo normalmente.
- [ ] **Step 2: Critério de sucesso (builder check 4).** "Com o PoE2 em janela sem borda no KDE Wayland, o guia fica visível por cima do jogo, deixa o clique passar e os atalhos funcionam com o jogo em foco." Itens 1, 2, 3, 5 e 6 passam → `janela: xwayland`, `atalhos: plugin-x11`; vá para o Step 5.
- [ ] **Step 3: Se só os atalhos falharem.** Repetir o item 3 com a variante portal (comando do Task 1 Step 6). Se passar, `atalhos: portal`. Se KDE tiver a opção "Aplicativos legados X11 > permitir ler teclas", testar também com ela e anotar.
- [ ] **Step 4: Plano B, só se os itens 1, 2 ou 6 falharem com XWayland.** Instalar `gtk-layer-shell` (`sudo pacman -S gtk-layer-shell`, não instalado hoje). `cargo add gtk-layer-shell --optional` e `layer-shell = ["dep:gtk-layer-shell"]` (conferir com `cargo tree -i gtk` que usa a mesma `gtk` 0.18 do Tauri). No `setup`, com a janela criada com `visible(false)`: `let gw = win.gtk_window()?; gw.init_layer_shell(); gw.set_layer(Layer::Overlay); gw.set_anchor(Edge::Top, true); gw.set_anchor(Edge::Right, true); gw.set_margin(Edge::Top, 24); gw.set_margin(Edge::Right, 24); gw.set_keyboard_mode(KeyboardMode::None);` e então `show()` (se avisar que a janela já foi realizada, chamar `gw.unrealize()` antes de `init_layer_shell`). Rodar **sem** `GDK_BACKEND` e com `--features layer-shell`, repetir o checklist inteiro, primeiro com o plugin (ele usa sua própria conexão X11 e pode funcionar mesmo assim) e depois com o portal. Se nada passar, parar e falar com o Bruno antes de considerar outra stack.
- [ ] **Step 5: Problemas conhecidos a anotar se aparecerem.** Fundo preto em vez de transparente: tentar `WEBKIT_DISABLE_DMABUF_RENDERER=1`. Overlay some atrás do jogo: criar regra do KWin para a janela (manter acima, não aceitar foco) e anotar a regra em `regras_kwin`.
- [ ] **Step 6: Registrar.** Escrever `docs/superpowers/spike-result.md` com as chaves acima, a data, a versão do Tauri e do KDE e o resultado de cada item.
- [ ] **Step 7: Commit.** `git add docs/superpowers/spike-result.md spike && git commit -m "docs: resultado do spike de janela e atalhos"`

---

## Fase 2: Núcleo local

Todas as tarefas desta fase rodam testes Rust com `cargo test --manifest-path app/src-tauri/Cargo.toml` e testes da UI com `pnpm --dir app vitest run`.

### Task 3: Projeto `app/`, formato da rota e rota de exemplo do Ato 1

**Files:**
- Create: `app/` (scaffold), `app/src-tauri/src/route.rs`, `data/route.json`, `data/areas.json`
- Modify: `.gitattributes` (adicionar `app/src-tauri/tests/fixtures/** -text`, para o CRLF das fixtures não ser normalizado)

**Interfaces:**
- Produces (`route.rs`, serde `rename_all = "camelCase"`, campos desconhecidos ignorados):
  - `Route { game_version: String, generated_at: String, sources: Vec<Source>, acts: Vec<Act> }`
  - `Source { id: String, name: String, url: String, license: String }`
  - `Act { act: u8, zones: Vec<Visit> }`; `Visit { area_id: String, skippable: bool, steps: Vec<Step>, #[serde(default)] tips: Vec<Tip> }`
  - `Step { text: String, kind: String, optional: bool, sources: Vec<String> }`; `Tip { text: String, kind: String, sources: Vec<String> }`
  - `AreaInfo { id: String, name: String, act: u8, level: u32, is_town: bool, has_waypoint: bool }`; `Areas` (mapa por id) com `fn get(&self, id: &str) -> Option<&AreaInfo>` e `fn is_town_or_hideout(&self, id: &str) -> bool` (verdadeiro se `is_town`, ou id termina em `_town`, ou começa com `Hideout`)
  - `impl Route { fn visits(&self) -> Vec<(u8, &Visit)> }` (todas as visitas em ordem, com o ato)
  - `fn parse_route(json: &str) -> Result<Route, serde_json::Error>`, `fn parse_areas(json: &str) -> Result<Areas, serde_json::Error>` (o arquivo é um array de `AreaInfo`)
  - `fn load_embedded() -> (Route, Areas)` (via `include_str!("../../../data/route.json")` e `areas.json`)

- [ ] **Step 1: Scaffold.** `pnpm create tauri-app@latest app --template vanilla-ts --manager pnpm --identifier io.github.gi2k15.poe2overlay -y`; `cd app && pnpm install && pnpm tauri add global-shortcut && pnpm add -D vitest jsdom`; script `"test": "vitest run"`; em `app/src-tauri`: `cargo add serde --features derive && cargo add serde_json toml regex`. Tirar o exemplo `greet` do template.
- [ ] **Step 2: Dados de exemplo.** `data/areas.json`: `G1_1` The Riverbank, `G1_town` Clearfell Encampment (`isTown: true`), `G1_2` Clearfell, `G1_3` Mud Burrow, `G1_4` The Grelwood, todos `act: 1`, níveis 1, 15, 2, 3, 4 (nível da cidade igual ao do log real; os outros são aproximados e marcados pela fonte de exemplo). `data/route.json`: `gameVersion "1.0.x"`, `generatedAt "exemplo-manual"`, uma fonte `{"id":"exemplo","name":"exemplo manual (substituir pelo pipeline)","url":"","license":"n/a"}`, Ato 1 com as visitas `G1_1`, `G1_2`, `G1_3`, `G1_2`, `G1_4`. Cada visita com 2 a 4 passos curtos em português, escritos com palavras próprias, cada um com pelo menos uma marcação (`{area:…}`, `{boss:…}`, `{quest:…}`, `{dica:…}`), um passo `optional: true` em `G1_2`, uma `tip` em `G1_1`; o primeiro passo de cada visita começa com "(exemplo)". Só fatos simples (nome da zona, "pegue o waypoint", "siga para {area:…}"); nada copiado de guias.
- [ ] **Step 3: Teste que falha.** Em `route.rs`, `#[cfg(test)]`:

```rust
#[test] fn embedded_data_parses() { let (r, a) = load_embedded(); assert_eq!(r.visits().len(), 5); assert!(a.get("G1_2").is_some()); }
#[test] fn every_route_area_exists_in_areas() { let (r, a) = load_embedded(); for (_, v) in r.visits() { assert!(a.get(&v.area_id).is_some(), "{}", v.area_id); } }
#[test] fn repeated_area_is_allowed() { let (r, _) = load_embedded(); assert_eq!(r.visits().iter().filter(|(_, v)| v.area_id == "G1_2").count(), 2); }
#[test] fn towns_and_hideouts() { let (_, a) = load_embedded(); assert!(a.is_town_or_hideout("G1_town")); assert!(a.is_town_or_hideout("G2_town")); assert!(a.is_town_or_hideout("HideoutShoreline")); assert!(!a.is_town_or_hideout("G1_2")); assert!(!a.is_town_or_hideout("Abyss_Hub")); }
```

- [ ] **Step 4: Rodar e ver falhar.** Expected: erro de compilação (tipos ausentes).
- [ ] **Step 5: Implementar `route.rs`** conforme Interfaces.
- [ ] **Step 6: Rodar e ver passar.** Expected: 4 testes PASS.
- [ ] **Step 7: Commit.** `git add .gitattributes app data && git commit -m "feat: projeto app, formato da rota e rota de exemplo do Ato 1"`

### Task 4: Parser das linhas do log

**Files:**
- Create: `app/src-tauri/src/log/mod.rs`, `app/src-tauri/src/log/parser.rs`, `app/src-tauri/tests/fixtures/client-synthetic.txt`

**Interfaces:**
- Produces: `enum LogEvent { AreaGenerated { level: u32, area_id: String }, Entered { area_name: String }, LevelUp { character: String, class: String, level: u32 } }` (derive `Debug, Clone, PartialEq`); `fn parse_line(line: &str) -> Option<LogEvent>`.

- [ ] **Step 1: Fixture sintética** (CRLF), no formato real: `2026/12/11 18:27:37 4580049 2caa05ff [DEBUG Client 316] Generating level 1 area "G1_1" with seed 2189550375`, `… [INFO Client 316] : Fixture_Char (Sorceress) is now level 2`, `… [INFO Client 316] : You have entered Clearfell.`, mais ruído: `… [INFO Client 316] : Fixture_Char has been slain.`, uma linha de chat `… [INFO Client 316] #Someone: Foo (Bar) is now level 5`, uma de chat `… [INFO Client 316] #Someone: Generating level 9 area "G1_9" with seed 1`, linha com `Português`.
- [ ] **Step 2: Testes que falham.**

```rust
#[test] fn area_generated() { assert_eq!(parse_line(r#"2026/12/11 18:27:37 4580049 2caa05ff [DEBUG Client 316] Generating level 1 area "G1_1" with seed 2189550375"#), Some(LogEvent::AreaGenerated { level: 1, area_id: "G1_1".into() })); }
#[test] fn level_up() { assert_eq!(parse_line("2026/12/11 18:33:00 4903274 3ef23181 [INFO Client 316] : Fixture_Char (Sorceress) is now level 2"), Some(LogEvent::LevelUp { character: "Fixture_Char".into(), class: "Sorceress".into(), level: 2 })); }
#[test] fn entered() { assert_eq!(parse_line("… [INFO Client 316] : You have entered Clearfell."), Some(LogEvent::Entered { area_name: "Clearfell".into() })); }
#[test] fn chat_cannot_spoof_events() { assert_eq!(parse_line("… [INFO Client 316] #Someone: Foo (Bar) is now level 5"), None); assert_eq!(parse_line(r#"… [INFO Client 316] #Someone: Generating level 9 area "G1_9" with seed 1"#), None); }
#[test] fn trailing_cr_is_tolerated() { assert!(parse_line("…] Generating level 2 area \"G1_2\" with seed 7\r").is_some()); }
#[test] fn synthetic_fixture_counts() { /* lê a fixture, separa por '\n', conta */ assert_eq!((generated, level_ups, entered), (2, 1, 1)); }
```

  (Nos testes, `…` é o prefixo completo de data/hora; escreva-o por extenso.)
- [ ] **Step 3: Rodar e ver falhar.**
- [ ] **Step 4: Implementar `parse_line`** com três `regex` estáticos (`std::sync::LazyLock`), ancorados no `]` que fecha o cabeçalho, depois de `trim_end_matches('\r')`: `\] Generating level (\d+) area "([^"]+)" with seed \d+$`, `\] : (\S+) \(([^)]+)\) is now level (\d+)$`, `\] : You have entered (.+)\.$`. Comentário no código: `Entered` não aparece no log da 1.0 desta máquina; o estado não depende dele.
- [ ] **Step 5: Rodar e ver passar.**
- [ ] **Step 6: Commit.** `git add app/src-tauri && git commit -m "feat: parser das linhas de área, nível e entrada do Client.txt"`

### Task 5: Leitura contínua do log (tail)

**Files:**
- Create: `app/src-tauri/src/log/tail.rs`

**Interfaces:**
- Produces: `struct LogTail`; `fn open_at_end(path: PathBuf) -> std::io::Result<LogTail>`; `fn from_start(path: PathBuf) -> LogTail`; `fn poll(&mut self) -> std::io::Result<Vec<String>>` (linhas completas novas, sem `\r`/`\n`; parcial fica guardada até chegar o `\n`).

- [ ] **Step 1: Testes que falham** (arquivo em `std::env::temp_dir()` com nome único por teste):

```rust
#[test] fn open_at_end_skips_existing_lines()      // escreve "a\r\n", abre no fim, poll() == []; acrescenta "b\r\n" → ["b"]
#[test] fn poll_handles_crlf_and_partial_line()    // acrescenta "x\r\ny" → ["x"]; acrescenta "z\r\n" → ["yz"]; nada novo → []
#[test] fn truncation_restarts_from_zero()         // lê "a\r\nb\r\n"; trunca e escreve "c\r\n" → ["c"]
#[test] fn missing_file_is_an_error_not_a_panic()  // from_start(caminho inexistente).poll() é Err
#[test] fn invalid_utf8_is_lossy()                 // bytes [0x66, 0xFF, b'\n'] → uma linha contendo "f"
```

- [ ] **Step 2: Rodar e ver falhar.**
- [ ] **Step 3: Implementar.** A cada `poll`, reabrir o arquivo (sobrevive a recriação), ler o tamanho; se menor que a posição, zerar posição e parcial; ler de `pos` até o fim, juntar ao parcial em bytes, separar em `\n`, decodificar cada linha com `String::from_utf8_lossy` e tirar `\r` do fim. Sem crate de notificação: quem chama faz polling (Task 13, 250 ms).
- [ ] **Step 4: Rodar e ver passar.**
- [ ] **Step 5: Commit.** `git add app/src-tauri && git commit -m "feat: tail do Client.txt com truncamento e linhas parciais"`

### Task 6: Descoberta do `Client.txt`

**Files:**
- Create: `app/src-tauri/src/log/discover.rs`

**Interfaces:**
- Produces: `const POE2_LOG_RELATIVE: &str = "steamapps/common/Path of Exile 2/logs/Client.txt"`; `fn steam_library_paths(vdf: &str) -> Vec<PathBuf>` (valores das chaves `"path"`); `fn default_steam_roots(home: &Path) -> Vec<PathBuf>` (`~/.local/share/Steam`, `~/.steam/steam`); `fn find_client_txt(manual: Option<&Path>, steam_roots: &[PathBuf]) -> Option<PathBuf>`.

- [ ] **Step 1: Testes que falham.**

```rust
#[test] fn parses_library_paths() { let vdf = "\"libraryfolders\"\n{\n\t\"0\"\n\t{\n\t\t\"path\"\t\t\"/home/u/.local/share/Steam\"\n\t}\n\t\"1\"\n\t{\n\t\t\"path\"\t\t\"/home/u/Games/Steam\"\n\t}\n}"; assert_eq!(steam_library_paths(vdf), vec![PathBuf::from("/home/u/.local/share/Steam"), PathBuf::from("/home/u/Games/Steam")]); }
#[test] fn finds_log_in_second_library()   // temp: root/steamapps/libraryfolders.vdf aponta para lib2; lib2/POE2_LOG_RELATIVE existe → Some(esse caminho)
#[test] fn manual_path_wins()              // manual existe → Some(manual), mesmo com Steam válido
#[test] fn manual_path_missing_returns_none() // manual não existe → None (não cai para a Steam: o Bruno pediu aquele caminho)
#[test] fn nothing_found_returns_none()
```

- [ ] **Step 2: Rodar e ver falhar.**
- [ ] **Step 3: Implementar** com regex `"path"\s+"([^"]+)"`. Para cada raiz: ler `raiz/steamapps/libraryfolders.vdf` (ignorar erro), juntar a própria raiz às bibliotecas, remover duplicadas, devolver o primeiro `biblioteca/POE2_LOG_RELATIVE` que existe.
- [ ] **Step 4: Rodar e ver passar.**
- [ ] **Step 5: Commit.** `git add app/src-tauri && git commit -m "feat: descoberta do Client.txt pela Steam e caminho manual"`

### Task 7: Caminhos XDG e `config.toml`

**Files:**
- Create: `app/src-tauri/src/paths.rs`, `app/src-tauri/src/config.rs`

**Interfaces:**
- Produces (`paths.rs`): `fn xdg_base(var: Option<OsString>, home: &Path, default_rel: &str) -> PathBuf` (usa a variável só se absoluta); `fn config_path() -> PathBuf` (`$XDG_CONFIG_HOME|~/.config` + `poe2-overlay/config.toml`); `fn progress_path() -> PathBuf` (`$XDG_STATE_HOME|~/.local/state` + `poe2-overlay/progress.json`).
- Produces (`config.rs`, serde snake_case, `#[serde(default)]` em todas as structs):
  - `Config { log_path: Option<PathBuf>, font_family: String, font_size: u32, guide: WindowGeometry, map: WindowGeometry, hotkeys: HotkeysConfig }`
  - `WindowGeometry { x: Option<i32>, y: Option<i32>, width: u32, height: u32, opacity: f64 }`
  - `HotkeysConfig { step_next: String, step_prev: String, next_layout: String, edit_mode: String, toggle_visible: String }`
  - `fn load_config(path: &Path) -> (Config, Option<String>)` (aviso em português quando inválido); `fn save_config(path: &Path, cfg: &Config) -> std::io::Result<()>`; `impl Config { fn clamped(self) -> Config }`
  - Constantes: `FONT_SIZE_RANGE = 10..=24`, `OPACITY_RANGE = 0.3..=1.0`

- [ ] **Step 1: Testes que falham.**

```rust
#[test] fn defaults_match_spec() { let c = Config::default(); assert_eq!((c.guide.width, c.guide.opacity), (380, 0.82)); assert_eq!(c.guide.height, 520); assert_eq!((c.map.width, c.map.opacity), (300, 0.82)); assert_eq!(c.font_size, 14); assert_eq!(c.font_family, "Inter, Noto Sans, sans-serif"); assert_eq!(c.hotkeys.step_next, "Alt+ArrowDown"); assert_eq!(c.hotkeys.step_prev, "Alt+ArrowUp"); assert_eq!(c.hotkeys.next_layout, "Alt+ArrowRight"); assert_eq!(c.hotkeys.edit_mode, "F9"); assert_eq!(c.hotkeys.toggle_visible, "F10"); assert!(c.log_path.is_none()); assert!(c.guide.x.is_none()); }
#[test] fn partial_toml_fills_defaults() { /* "font_size = 16\n[guide]\nopacity = 0.5" → font_size 16, opacity 0.5, width 380, hotkeys padrão */ }
#[test] fn missing_file_writes_defaults()  // load_config em caminho inexistente → (default, None) e o arquivo passa a existir
#[test] fn invalid_toml_returns_defaults_and_warning() // "font_size = \"grande\"" → (default, Some(_)) e o conteúdo do arquivo não muda
#[test] fn values_are_clamped() { /* font_size 99 → 24; opacity 0.05 → 0.3 */ }
#[test] fn roundtrip() // save_config depois load_config devolve igual
#[test] fn xdg_relative_var_is_ignored() { assert_eq!(xdg_base(Some("rel".into()), Path::new("/h"), ".config"), PathBuf::from("/h/.config")); assert_eq!(xdg_base(Some("/x".into()), Path::new("/h"), ".config"), PathBuf::from("/x")); }
```

- [ ] **Step 2: Rodar e ver falhar.**
- [ ] **Step 3: Implementar** com `toml::from_str` / `toml::to_string`; `save_config` cria a pasta pai. A altura padrão de 520 px é decisão do plano (o spec só fixa a largura).
- [ ] **Step 4: Rodar e ver passar.**
- [ ] **Step 5: Commit.** `git add app/src-tauri && git commit -m "feat: config.toml com padrões do spec e caminhos XDG"`

### Task 8: Máquina de estado (cursor de visitas e personagens)

**Files:**
- Create: `app/src-tauri/src/state.rs`

**Interfaces:**
- Consumes: `Route`, `Areas`, `Visit` (Task 3); `LogEvent` (Task 4).
- Produces (serde `camelCase`):
  - `Cursor { visit: usize, step: usize }` (Default = 0,0)
  - `CharProgress { cursor: Cursor, level: Option<u32> }`
  - `Progress { version: u32 /* 1 */, last_character: Option<String>, characters: BTreeMap<String, CharProgress> }`
  - `StepView { text: String, optional: bool }`
  - `GuideView { zone_name: String, act: u8, step_index: usize, step_count: usize, area_level: Option<u32>, char_level: Option<u32>, character: Option<String>, characters: Vec<String>, off_route: Option<String>, steps: Vec<StepView>, tips: Vec<String>, sources_label: String, hotkey_hint: String, notice: Option<String> }`
  - `Tracker` com: `fn new(progress: Progress, route: &Route) -> Tracker`; `fn apply(&mut self, ev: &LogEvent, route: &Route, areas: &Areas) -> bool`; `fn step_next(&mut self, route: &Route) -> bool`; `fn step_prev(&mut self) -> bool`; `fn select_character(&mut self, name: &str) -> bool`; `fn cursor(&self) -> Cursor`; `fn progress(&self) -> &Progress`; `fn view(&self, route: &Route, areas: &Areas) -> GuideView` (`hotkey_hint` e `notice` saem vazios; o `AppCore` preenche). O `bool` diz se algo visível mudou.

Regras (builder checks 1 e 2):
- `AreaGenerated` de cidade/hideout (`Areas::is_town_or_hideout`): cursor e `area_level` não mudam; `off_route` volta a `None`.
- Outra área: procurar a primeira visita `i >= cursor.visit` com esse `area_id`. `i == cursor.visit` mantém o passo; `i > cursor.visit` vai para `{i, 0}`; nenhuma → cursor igual e `off_route = Some(nome da área, ou o id se não estiver em areas)`. `area_level` = nível da linha.
- `LevelUp` do personagem atual: atualiza `level`. Outro nome: se o atual é anônimo (`""`, primeiro uso), o progresso anônimo passa para esse nome; se o nome já existe, troca para ele e recupera o cursor; senão, personagem novo em `{0,0}`. `last_character` = nome.
- No início, o atual é `last_character` (ou `""`). Cursor fora da rota (rota encolheu) vira `{última visita, 0}`; passo fora da visita vira 0.
- `step_next`/`step_prev` ficam presos entre 0 e `steps.len() - 1` e não mudam de visita.
- `sources_label` = `"dados: "` + nomes das fontes da rota unidos por `" + "`.
- `Entered` é ignorado.

- [ ] **Step 1: Testes que falham.** Helper `fn fixture() -> (Route, Areas)` com visitas `G1_1`(3 passos), `G1_2`(2), `G1_3`(1), `G1_2`(2) e `G1_town` como cidade; helpers `gen(id)` e `lvl(nome, n)` que montam `LogEvent`.

```rust
#[test] fn entering_area_ahead_moves_cursor()        // {0,0} + gen("G1_2") → {1,0}
#[test] fn reentering_current_visit_keeps_step()     // {1,1} + gen("G1_2") → {1,1}
#[test] fn repeated_area_goes_to_next_visit_ahead()  // {2,0} + gen("G1_2") → {3,0}
#[test] fn town_and_hideout_do_not_move_cursor()     // {1,1} + gen("G1_town") e gen("HideoutShoreline") → {1,1}; view.zone_name == "Clearfell"; view.off_route == None
#[test] fn area_behind_is_off_route()                // {3,0} + gen("G1_1") → {3,0}; view.off_route == Some("The Riverbank")
#[test] fn unknown_area_is_off_route_by_id()         // gen("Abyss_Hub") → off_route == Some("Abyss_Hub")
#[test] fn back_on_route_clears_off_route()
#[test] fn steps_clamp()                             // step_prev em 0 → false; step_next até o fim → para em 2 de 3
#[test] fn area_level_ignores_towns()                // gen nível 2 "G1_2", depois cidade nível 15 → view.area_level == Some(2)
#[test] fn first_character_adopts_anonymous_progress() // sem last_character, cursor {1,0}; lvl("A",2) → characters["A"].cursor == {1,0} e não existe ""
#[test] fn new_character_starts_at_route_start()     // atual "A" em {2,0}; lvl("B",2) → {0,0}
#[test] fn returning_character_restores_cursor()     // A {2,0} → B → lvl("A",5) → {2,0}, char_level 5
#[test] fn select_character_switches()               // characters lista ["A","B"] em ordem; select_character("B") → true
#[test] fn cursor_is_clamped_when_route_shrinks()    // Progress com visit 99 → {3,0}
#[test] fn view_header()                             // {1,1} → act 1, step_index 1, step_count 2, sources_label "dados: Fonte X"
```

- [ ] **Step 2: Rodar e ver falhar.**
- [ ] **Step 3: Implementar `state.rs`.**
- [ ] **Step 4: Rodar e ver passar.**
- [ ] **Step 5: Commit.** `git add app/src-tauri && git commit -m "feat: estado com cursor global de visitas, fora da rota e personagens"`

### Task 9: Persistência do progresso

**Files:**
- Create: `app/src-tauri/src/storage.rs`

**Interfaces:**
- Consumes: `Progress` (Task 8).
- Produces: `fn load_progress(path: &Path) -> (Progress, Option<String>)`; `fn save_progress(path: &Path, p: &Progress) -> std::io::Result<()>`.

- [ ] **Step 1: Testes que falham.**

```rust
#[test] fn missing_file_is_empty_progress()   // (Progress::default(), None)
#[test] fn roundtrip()
#[test] fn corrupt_file_is_moved_aside()      // conteúdo "{" → (default, Some(aviso)); existe progress.json.corrupt com "{"; progress.json não existe mais
#[test] fn save_is_atomic()                   // depois de salvar, não sobra progress.json.tmp; pasta pai criada
```

- [ ] **Step 2: Rodar e ver falhar.**
- [ ] **Step 3: Implementar** com `serde_json::to_string_pretty`, gravando em `progress.json.tmp` e fazendo `rename`.
- [ ] **Step 4: Rodar e ver passar.**
- [ ] **Step 5: Commit.** `git add app/src-tauri && git commit -m "feat: progress.json com escrita atômica e recuperação de arquivo corrompido"`

### Task 10: Paleta, contraste e marcações

**Files:**
- Create: `app/src/palette.ts`, `app/src/markup.ts`, `app/src/palette.test.ts`, `app/src/markup.test.ts`, `app/src/styles.css` (só as variáveis de cor nesta tarefa)

**Interfaces:**
- Produces: `type TokenKind = 'buff'|'quest'|'area'|'boss'|'trial'|'opcional'|'dica'`; `const PALETTE: Record<'texto'|TokenKind|'feito'|'rodape', string>`; `function contrastRatio(fg: string, bg: string): number` (WCAG 2.x); `type Segment = { kind: TokenKind | null; text: string }`; `function parseMarkup(text: string): Segment[]`; `function renderMarkup(text: string, doc?: Document): DocumentFragment` (spans com `class` igual ao kind; só `textContent`, nunca `innerHTML`).

- [ ] **Step 1: Testes que falham.**

```ts
// palette.test.ts
test('cores exatas do spec', () => expect(PALETTE).toMatchObject({ texto: '#FFFFFF', buff: '#7CFC8A', quest: '#FFD75F', area: '#6FD3FF', boss: '#FF8A8A', trial: '#D7A8FF', opcional: '#B8B8B8', dica: '#FFB86B' }));
test.each(Object.entries(PALETTE))('%s tem contraste >= 7:1 sobre preto', (_, c) => expect(contrastRatio(c, '#000000')).toBeGreaterThanOrEqual(7));
test('contraste conhecido', () => { expect(contrastRatio('#FFFFFF', '#000000')).toBeCloseTo(21, 1); expect(contrastRatio('#777777', '#000000')).toBeLessThan(7); });
test('styles.css usa as mesmas cores', () => { /* lê src/styles.css com node:fs; para cada token, encontra `--<token>: <hex>` e compara sem caixa */ });
// markup.test.ts
test('texto simples', () => expect(parseMarkup('Siga em frente')).toEqual([{ kind: null, text: 'Siga em frente' }]));
test('várias marcações', () => expect(parseMarkup('Mate {boss:Beira} → {buff:+10% frio}')).toEqual([{ kind: null, text: 'Mate ' }, { kind: 'boss', text: 'Beira' }, { kind: null, text: ' → ' }, { kind: 'buff', text: '+10% frio' }]));
test('malformed_markup_is_literal', () => { expect(parseMarkup('{boss:Beira')).toEqual([{ kind: null, text: '{boss:Beira' }]); expect(parseMarkup('{xyz:a}')).toEqual([{ kind: null, text: '{xyz:a}' }]); });
test('html_is_never_interpreted', () => { /* @vitest-environment jsdom no topo do arquivo */ const f = renderMarkup('<img src=x onerror=alert(1)> {area:<b>A</b>}'); const d = document.createElement('div'); d.append(f); expect(d.querySelector('img,b')).toBeNull(); expect(d.querySelector('span.area')!.textContent).toBe('<b>A</b>'); });
```

- [ ] **Step 2: Rodar e ver falhar.** Run: `pnpm --dir app vitest run`. Expected: FAIL (módulos ausentes).
- [ ] **Step 3: Implementar.** `PALETTE.feito` e `PALETTE.rodape` = `#999999` (7,37:1). Decisão do plano: o mockup usa `#777` e `#888` para passos feitos e rodapé, que ficam abaixo de 7:1. Regex de marcação: `\{(buff|quest|area|boss|trial|opcional|dica):([^{}]+)\}`. Em `styles.css`, `:root` com `--texto`, `--buff`, … `--feito`, `--rodape` e as classes de cor de token (`.opcional` também em itálico).
- [ ] **Step 4: Rodar e ver passar.**
- [ ] **Step 5: Commit.** `git add app/src && git commit -m "feat: paleta com teste de contraste e renderização das marcações"`

### Task 11: Janela guia (renderização)

**Files:**
- Create: `app/src/types.ts`, `app/src/guide.ts`, `app/src/guide.test.ts`
- Modify: `app/src/styles.css`, `app/index.html`

**Interfaces:**
- Consumes: `renderMarkup` (Task 10); formato de `GuideView` (Task 8).
- Produces: `types.ts` com `GuideView` (mesmos campos de Task 8 em camelCase), `Appearance { opacity: number; fontSize: number; fontFamily: string }`, `Snapshot { view: GuideView; appearance: Appearance; editMode: boolean }`; `function renderGuide(root: HTMLElement, view: GuideView): void`.

Estrutura (classes do mockup): `.guia` > `.cab` (`.zona` + `.ato` "Ato N · passo i+1/M") > `.fora` "fora da rota: <nome>" quando `offRoute` > `.nivel` "Nível da área N · você M" (`.ok` em verde se `charLevel >= areaLevel`, `.baixo` em `--boss` se menor; trecho omitido se faltar um dos dois) > `ol` com `li.feito` (índice < stepIndex), `li.atual`, `li.opc` (optional e não feito/atual) > `.prox` com `Dica:` + primeira tip (omitido sem tips) > `.rodape` (`hotkeyHint` à esquerda, `sourcesLabel` à direita) > `.aviso` com `notice` quando houver. Fundo `rgba(0,0,0,var(--op))`, largura 100% da janela, `overflow-y: auto`, demais medidas do mockup.

- [ ] **Step 1: Testes que falham** (`@vitest-environment jsdom`, um `GuideView` de exemplo com 5 passos, `stepIndex: 2`, `act: 1`):

```ts
test('cabeçalho', () => { expect(q('.zona').textContent).toBe('Clearfell'); expect(q('.ato').textContent).toBe('Ato 1 · passo 3/5'); });
test('classes dos passos', () => expect(lis().map(l => l.className)).toEqual(['feito', 'feito', 'atual', 'opc', '']));
test('marcação dentro do passo', () => expect(lis()[2].querySelector('span.boss')).not.toBeNull());
test('nível ok e baixo', () => { /* areaLevel 3, charLevel 5 → .ok "5"; areaLevel 6 → .baixo */ });
test('fora da rota', () => /* offRoute "Abyss_Hub" → .fora contém "fora da rota: Abyss_Hub"; null → sem .fora */);
test('aviso', () => /* notice "Client.txt não encontrado…" aparece em .aviso */);
test('re-render substitui o conteúdo', () => { renderGuide(root, v); renderGuide(root, v); expect(root.querySelectorAll('.cab').length).toBe(1); });
```

- [ ] **Step 2: Rodar e ver falhar.**
- [ ] **Step 3: Implementar `renderGuide` e o CSS** (copiar as regras de `.guia`, `.cab`, `.nivel`, `li.*`, `.prox`, `.rodape` do mockup, trocando `#777`/`#888` por `var(--feito)`/`var(--rodape)`; `html, body { background: transparent }`).
- [ ] **Step 4: Rodar e ver passar.**
- [ ] **Step 5: Commit.** `git add app/src app/index.html && git commit -m "feat: janela guia conforme o mockup"`

### Task 12: `AppCore`, ações de atalho e efeitos

**Files:**
- Create: `app/src-tauri/src/hotkeys.rs`, `app/src-tauri/src/core.rs`

**Interfaces:**
- Consumes: `Config`, `HotkeysConfig`, `WindowGeometry` (Task 7); `Tracker`, `Progress`, `GuideView` (Task 8); `Route`, `Areas` (Task 3); `parse_line` (Task 4); `tauri_plugin_global_shortcut::Shortcut` (implementa `FromStr`).
- Produces (`hotkeys.rs`): `enum HotkeyAction { StepNext, StepPrev, NextLayout, ToggleEdit, ToggleVisible, ExitEdit }`; `const EXIT_EDIT_KEY: &str = "Escape"`; `fn bindings(cfg: &HotkeysConfig) -> (Vec<(Shortcut, HotkeyAction)>, Vec<String>)` (avisos em português); `fn hotkey_label(s: &str) -> String` (`"Alt+ArrowDown"` → `"Alt+↓"`, `ArrowUp` → `↑`, `ArrowRight` → `→`).
- Produces (`core.rs`): `enum Effect { EmitView, SaveProgress, SaveConfig, SetEditMode(bool), ToggleVisible, EmitAppearance }`; `enum LogStatus { Searching, NotFound { manual: Option<PathBuf> }, Watching(PathBuf) }`; `struct AppCore { pub route: Route, pub areas: Areas, pub tracker: Tracker, pub config: Config, pub config_writable: bool, pub edit_mode: bool, pub log_status: LogStatus, pub warnings: Vec<String> }` com:
  - `fn new(route: Route, areas: Areas, progress: Progress, config: Config, config_writable: bool) -> AppCore`
  - `fn on_log_line(&mut self, line: &str) -> Vec<Effect>` (`[EmitView, SaveProgress]` se o tracker mudou; senão `[]`)
  - `fn on_action(&mut self, a: HotkeyAction) -> Vec<Effect>` (StepNext/StepPrev → `[EmitView, SaveProgress]` se mudou; ToggleEdit → `[SetEditMode(!edit)]`; ExitEdit fora do modo → `[]`; ToggleVisible → `[ToggleVisible]`; NextLayout → `[]` até existir a janela mapa)
  - `fn set_appearance(&mut self, opacity: f64, font_size: u32) -> Vec<Effect>` (clamp; `[EmitAppearance, SaveConfig]`)
  - `fn set_guide_geometry(&mut self, x: i32, y: i32, width: u32, height: u32) -> Vec<Effect>` (`[SaveConfig]`)
  - `fn select_character(&mut self, name: &str) -> Vec<Effect>`
  - `fn set_log_status(&mut self, s: LogStatus) -> Vec<Effect>` (`[EmitView]` se mudou)
  - `fn view(&self) -> GuideView` (preenche `hotkey_hint` = `"<step_next> avança · <step_prev> volta · <edit_mode> edição"` com `hotkey_label`, e `notice` a partir de `log_status`, `config_writable` e `warnings`)
  - `fn appearance(&self) -> Appearance` (struct serde camelCase `Appearance { opacity: f64, font_size: u32, font_family: String }` da janela guia)
  - `fn snapshot(&self) -> Snapshot` (struct serde camelCase `Snapshot { view: GuideView, appearance: Appearance, edit_mode: bool }`)
  - Regra: com `config_writable == false`, nenhum método devolve `SaveConfig`.

Textos de aviso (exatos): `Searching` → `"Procurando o Client.txt do PoE2…"`; `NotFound { manual: None }` → `"Client.txt não encontrado. Defina log_path em ~/.config/poe2-overlay/config.toml."`; `NotFound { manual: Some(p) }` → `"Client.txt não encontrado em <p>."`; config inválido → `"config.toml inválido; usando padrões e sem salvar mudanças."`.

- [ ] **Step 1: Testes que falham.**

```rust
// hotkeys.rs
#[test] fn default_bindings_parse() { let (b, w) = bindings(&HotkeysConfig::default()); assert_eq!(b.len(), 5); assert!(w.is_empty()); assert!(EXIT_EDIT_KEY.parse::<Shortcut>().is_ok()); }
#[test] fn invalid_hotkey_falls_back_to_default() { let mut h = HotkeysConfig::default(); h.step_next = "Alt+???".into(); let (b, w) = bindings(&h); assert_eq!(b.len(), 5); assert_eq!(w.len(), 1); assert!(b.iter().any(|(s, a)| *a == HotkeyAction::StepNext && *s == "Alt+ArrowDown".parse().unwrap())); }
#[test] fn duplicate_hotkey_is_ignored() { /* step_prev = "Alt+ArrowDown" → 4 bindings, 1 aviso; StepNext mantém a tecla */ }
#[test] fn labels() { assert_eq!(hotkey_label("Alt+ArrowDown"), "Alt+↓"); assert_eq!(hotkey_label("F9"), "F9"); }
// core.rs (rota embutida)
#[test] fn log_line_moves_and_saves() { /* linha Generating "G1_2" → [EmitView, SaveProgress]; view().zone_name == "Clearfell" */ }
#[test] fn irrelevant_line_has_no_effect()
#[test] fn toggle_edit_and_exit() { /* ToggleEdit → [SetEditMode(true)]; ExitEdit → [SetEditMode(false)]; ExitEdit de novo → [] */ }
#[test] fn step_actions() { /* StepNext → [EmitView, SaveProgress]; cursor().step == 1 */ }
#[test] fn hotkey_hint_in_view() { assert_eq!(core.view().hotkey_hint, "Alt+↓ avança · Alt+↑ volta · F9 edição"); }
#[test] fn log_not_found_sets_notice() { /* set_log_status(NotFound{manual: None}) → [EmitView]; notice com o texto exato */ }
#[test] fn save_config_skipped_when_config_invalid() { /* config_writable false: set_appearance → só [EmitAppearance]; notice com o texto de config inválido */ }
#[test] fn appearance_is_clamped() { /* set_appearance(2.0, 99) → appearance() == {1.0, 24, …} */ }
```

- [ ] **Step 2: Rodar e ver falhar.**
- [ ] **Step 3: Implementar.** Se `spike-result.md` disser `atalhos: portal`, `bindings` continua igual (os testes e o rótulo usam as mesmas strings); a tradução para o portal fica em `lib.rs` (Task 13).
- [ ] **Step 4: Rodar e ver passar.**
- [ ] **Step 5: Commit.** `git add app/src-tauri && git commit -m "feat: núcleo do app com ações de atalho e efeitos testáveis"`

### Task 13: Ligação com o Tauri: janela guia, atalhos e watcher

Lê `docs/superpowers/spike-result.md` antes de começar.

**Files:**
- Modify: `app/src-tauri/src/main.rs`, `app/src-tauri/src/lib.rs`, `app/src-tauri/tauri.conf.json`, `app/src-tauri/capabilities/default.json`
- Create: `app/src-tauri/src/watcher.rs`

**Interfaces:**
- Consumes: tudo de Tasks 3–12.
- Produces: comandos `get_snapshot() -> Snapshot`, `set_appearance(opacity: f64, font_size: u32)`, `select_character(name: String)`; eventos para a janela `guide`: `guide-view` (`GuideView`), `edit-mode` (`bool`), `appearance` (`Appearance`). `fn run_effects(app: &AppHandle, effects: Vec<Effect>)`; `fn spawn_watcher(app: AppHandle)`. Estado gerenciado: `Mutex<AppCore>`.

- [ ] **Step 1: `main.rs`.** Com `janela: xwayland`: se `GDK_BACKEND` não estiver definida, defini-la como `x11` antes de `run()` (em `unsafe` se a edição for 2024), mais as outras de `variaveis_ambiente`.
- [ ] **Step 2: `setup` em `lib.rs`.** Carregar config (`load_config`; `config_writable = aviso.is_none()`), progresso (`load_progress`), rota (`load_embedded`), montar `AppCore`, `app.manage(Mutex::new(core))`. Criar a janela `guide` como no spike (transparente, sem decoração, always-on-top, skip_taskbar, sem sombra, `focusable` conforme `focusable_false_ok`, `visible(false)`), tamanho de `config.guide`, posição do config ou canto superior direito do monitor atual com margem 24 px; com `janela: layer-shell`, repetir o código do plano B do spike. Aplicar `set_ignore_cursor_events(true)` e `show()`. `app.windows` fica vazio no `tauri.conf.json`; capability com `"windows": ["guide"]`, `core:default`, `core:event:default`, `core:window:allow-start-dragging`, `core:window:allow-start-resize-dragging`.
- [ ] **Step 3: Atalhos.** Com `atalhos: plugin-x11`: registrar o plugin e, para cada par de `bindings`, `app.global_shortcut().on_shortcut(shortcut, …)` que, em `Pressed`, chama `core.on_action` e `run_effects`. Falha ao registrar um atalho vira aviso em `core.warnings`, sem abortar. Com `atalhos: portal`: usar o código do spike, mapeando ids para `HotkeyAction` e passando as strings do config como `preferred_trigger`.
- [ ] **Step 4: `run_effects`.** `EmitView` → `emit_to("guide", "guide-view", core.view())`; `SaveProgress` → `save_progress(progress_path(), …)`; `SaveConfig` → `save_config(config_path(), …)`; `EmitAppearance` → `appearance`; `ToggleVisible` → `is_visible()` ? `hide()` : `show()`; `SetEditMode(on)` → `set_ignore_cursor_events(!on)`, emitir `edit-mode`, registrar `EXIT_EDIT_KEY` como `ExitEdit` se `on` (desregistrar ao sair; só se `esc_global_ok: sim`) e, ao sair, ler `outer_position()`/`inner_size()` (físicos) e chamar `core.set_guide_geometry`. Erros de IO viram `eprintln!`, nunca panic. Soltar o lock do `Mutex` antes de emitir.
- [ ] **Step 5: `watcher.rs`.** Thread com laço: sem tail, `find_client_txt(config.log_path, default_steam_roots(home))` a cada 5 s, atualizando `LogStatus`; com arquivo, `LogTail::open_at_end` e `poll` a cada 250 ms, cada linha em `core.on_log_line`. Erro no `poll` volta para a busca.
- [ ] **Step 6: Verificar.** Run: `cargo test --manifest-path app/src-tauri/Cargo.toml`. Expected: todos PASS. Smoke manual: em `config.toml`, `log_path = "/tmp/poe2-fake/Client.txt"`; `mkdir -p /tmp/poe2-fake && : > /tmp/poe2-fake/Client.txt`; `cd app && pnpm tauri dev`; depois `printf '2026/12/16 10:00:00 1 a [DEBUG Client 1] Generating level 2 area "G1_2" with seed 1\r\n' >> /tmp/poe2-fake/Client.txt`. Expected: o guia mostra Clearfell; Alt+↓ marca o passo; F9 permite arrastar; F10 esconde; `~/.local/state/poe2-overlay/progress.json` existe.
- [ ] **Step 7: Commit.** `git add app/src-tauri && git commit -m "feat: janela guia, atalhos globais e watcher do log ligados ao Tauri"`

### Task 14: Modo edição e ligação da UI

**Files:**
- Create: `app/src/edit.ts`, `app/src/edit.test.ts`
- Modify: `app/src/main.ts`, `app/src/styles.css`

**Interfaces:**
- Consumes: `renderGuide`, tipos de `types.ts` (Task 11); comandos e eventos de Task 13.
- Produces: `interface EditCallbacks { onAppearance(a: { opacity: number; fontSize: number }): void; onSelectCharacter(name: string): void; onStartMove(): void; onStartResize(): void }`; `function applyAppearance(root: HTMLElement, a: Appearance): void` (CSS `--op`, `font-size`, `font-family`); `function setEditMode(root: HTMLElement, on: boolean, s: { appearance: Appearance; characters: string[]; current: string | null }, cb: EditCallbacks): void`.

Modo edição (mockup, seção 2): `.guia` ganha a classe `edicao` (contorno tracejado `--quest`); `.barra` acima do conteúdo com "Guia · opacidade" + `input[type=range]` 30–100 + "%", tamanho da fonte `input[type=number]` 10–24, `select` de personagem e "Esc sai"; `.alca` no canto inferior direito. `mousedown` na `.barra` (fora dos controles) → `onStartMove`; na `.alca` → `onStartResize`. Fora do modo, `.barra` e `.alca` não existem no DOM.

- [ ] **Step 1: Testes que falham** (`@vitest-environment jsdom`, callbacks com `vi.fn()`):

```ts
test('entra e sai do modo', () => { setEditMode(root, true, s, cb); expect(root.querySelector('.barra')).not.toBeNull(); expect(root.classList.contains('edicao')).toBe(true); setEditMode(root, false, s, cb); expect(root.querySelector('.barra, .alca')).toBeNull(); });
test('opacidade chama o callback', () => { /* range = 50, evento input → onAppearance({ opacity: 0.5, fontSize: 14 }) */ });
test('fonte chama o callback', () => { /* number = 16 → onAppearance({ opacity: 0.82, fontSize: 16 }) */ });
test('seletor de personagem', () => { /* options == ['A','B'], selecionado 'A'; troca para 'B' → onSelectCharacter('B') */ });
test('alça e barra', () => { /* mousedown em .alca → onStartResize; em .barra → onStartMove; em input → nenhum */ });
test('applyAppearance', () => { applyAppearance(root, { opacity: 0.5, fontSize: 16, fontFamily: 'Inter' }); expect(root.style.getPropertyValue('--op')).toBe('0.5'); expect(root.style.fontSize).toBe('16px'); });
```

- [ ] **Step 2: Rodar e ver falhar.**
- [ ] **Step 3: Implementar `edit.ts` e `main.ts`.** `main.ts`: `invoke<Snapshot>('get_snapshot')`, depois `renderGuide`, `applyAppearance` e `setEditMode`; `listen` de `guide-view`, `edit-mode` e `appearance`; callbacks com `invoke('set_appearance', { opacity, fontSize })`, `invoke('select_character', { name })`, `getCurrentWindow().startDragging()` e `getCurrentWindow().startResizeDragging('SouthEast')`.
- [ ] **Step 4: Rodar e ver passar.** Run: `pnpm --dir app vitest run && pnpm --dir app exec tsc --noEmit`. Expected: PASS e sem erros de tipo.
- [ ] **Step 5: Verificação manual** com o smoke da Task 13: F9 → barra aparece, slider muda a opacidade na hora, arrastar e redimensionar funcionam, Esc sai; reabrir o app mantém posição, tamanho, opacidade e fonte (`config.toml` atualizado).
- [ ] **Step 6: Commit.** `git add app/src && git commit -m "feat: modo edição com opacidade, fonte, personagem, mover e redimensionar"`

### Task 15: Validar o parser com o `Client.txt` real da 1.0 (builder check 5)

**Autorizado pelo Bruno em 2026-12-16**: usar o `Client.txt` já existente (11 a 16/12, 1.0, em `~/Games/Steam/steamapps/common/Path of Exile 2/logs/`). O repositório é público: a fixture leva só as linhas relevantes, sem linhas de chat e com nomes de personagem trocados.

**Files:**
- Create: `app/src-tauri/tests/fixtures/client-1.0-real.txt`, `app/src-tauri/tests/real_log.rs`

**Interfaces:**
- Consumes: `parse_line` (Task 4), `AppCore` (Task 12). Se `tests/` não enxergar os módulos, expor no `lib.rs` o necessário com `pub mod`.

- [ ] **Step 1: Extrair a fixture** com as linhas `Generating level`, `is now level` e umas 20 de ruído sem chat (`has been slain`, `Items identified`), mantendo o CRLF, com cada nome de personagem trocado por `Char1`, `Char2`… (conferir com `grep` que nenhum nome real sobrou e que não há linhas de chat `#`, `$`, `@`, `%`).
- [ ] **Step 2: Testes que falham.**

```rust
#[test] fn every_generating_line_parses()   // toda linha com "Generating level" vira AreaGenerated
#[test] fn every_level_line_parses()        // toda linha com "] : " e "is now level" vira LevelUp
#[test] fn replay_through_core_does_not_panic() // todas as linhas por AppCore::on_log_line com a rota embutida; cursor final dentro da rota
#[test] fn towns_seen_in_real_log()         // todo area_id terminado em "_town" ou iniciado em "Hideout" é cidade/hideout para Areas
```

- [ ] **Step 3: Rodar.** Expected: PASS direto se o parser estiver certo; se falhar, corrigir `parser.rs` (é o objetivo desta tarefa) e registrar a diferença no spec, seção Riscos.
- [ ] **Step 4: Anotar no spec** (seção "Decisões do builder check", item 5): `You have entered` não aparece no log da 1.0 e o `Generating level` é a única fonte da zona; não há linha de seleção de personagem (o item 2 continua valendo).
- [ ] **Step 5: Commit.** `git add app/src-tauri docs/superpowers/specs && git commit -m "test: fixture anonimizada do Client.txt real da 1.0"`

### Task 16: Teste manual com o jogo e HANDOFF

**Files:**
- Modify: `HANDOFF.md`

- [ ] **Step 1: Teste manual (Bruno).** `cd app && pnpm tauri dev` com o PoE2 aberto em janela sem borda e um personagem no Ato 1: o guia segue a zona sozinho; cidade não muda o passo; atalhos funcionam com o jogo em foco; F9/Esc/F10 se comportam como na Task 14. Anotar problemas como itens de "Próximos passos".
- [ ] **Step 2: Reescrever o `HANDOFF.md`** (no máximo uma tela, substituindo o conteúdo antigo): objetivo; feito (spike com o resultado de `spike-result.md`, núcleo local com rota de exemplo); decisões novas deste plano (as da seção "Decisões do plano" abaixo que o Bruno aprovou); estado atual; próximos passos (enviar o pedido de permissão do Apêndice A depois de aprovado; plano das Fases 3–6); "Como rodar" com comandos: `pnpm --dir app install`, `cd app && pnpm tauri dev`, `cargo test --manifest-path app/src-tauri/Cargo.toml`, `pnpm --dir app vitest run`, e onde ficam `config.toml` e `progress.json`.
- [ ] **Step 3: Commit.** `git add HANDOFF.md && git commit -m "docs: HANDOFF com o núcleo local e como rodar"`

---

## Decisões do plano (o Bruno pode corrigir)

Aprovadas pelo Bruno em 2026-12-16: Esc só no modo edição, `#999999` no lugar das cores do mockup, Alt+↓/↑ presos à visita atual, uso do `Client.txt` real como fixture e licença MIT para o projeto.

- Polling de 250 ms em vez de crate de notificação de arquivo; reabrir o arquivo a cada leitura.
- Caminhos XDG calculados à mão (sem crate `dirs`).
- Esc é atalho global **só** durante o modo edição; fora dele, o jogo recebe o Esc normalmente.
- Passos feitos e rodapé em `#999999` (7,37:1) em vez de `#777`/`#888` do mockup (4,69 e 5,92:1).
- Altura padrão da janela guia: 520 px. Fonte padrão: `Inter, Noto Sans, sans-serif` (do mockup), 14 px. Faixas: opacidade 30–100%, fonte 10–24 px.
- Alt+↓/Alt+↑ ficam presos dentro da visita atual; só a mudança de zona troca de visita.
- Cidade: `isTown` no `areas.json`, ou id terminado em `_town`; hideout: id começando com `Hideout`.
- Área fora da rota (inclui `Abyss_Hub`, `Sanctum_*`) mostra "fora da rota: <nome ou id>" e mantém os passos da visita atual.
- Personagem anônimo do primeiro uso passa a ser o primeiro nome que aparecer numa linha `is now level`.
- `config.toml` inválido não é sobrescrito; mudanças do modo edição deixam de ser salvas até ele ser corrigido.
- Alt+→ já é registrado, mas não faz nada até a janela mapa existir.

## Fora de escopo / próximos planos

- **Fase 3, pipeline** (`pipeline/`, Python, Action semanal com PR, validador). Observação para esse plano: o log real tem áreas `Conquerors_*`, `Abyss_*` e `Sanctum_*`; conferir se alguma é de campanha antes de fixar a regra `G[1-6]_*`.
- **Fase 4, data loader** (download do raw com ETag, cache em `~/.cache/poe2-overlay/`, fallback embutido). Ao trocar de rota, o clamp do cursor (Task 8) evita índice inválido, mas não remapeia o progresso.
- **Fase 5, janela mapa** (galeria, manifest, Alt+→, importação do Path of Levelling 2 depois da permissão).
- **Fase 6, empacotamento** (AppImage ou PKGBUILD).

## Apêndice A: rascunho do pedido de permissão (não enviar sem aprovação do Bruno)

Antes de enviar, trocar os campos entre `<>`. O projeto usa licença MIT (arquivo `LICENSE`).

> **Subject:** Permission to use your PoE2 campaign layout images in a free Linux overlay
>
> Hi <name>,
>
> I'm building poe2-overlay (https://github.com/gi2k15/poe2-overlay), a free, open-source (MIT) campaign overlay for Path of Exile 2 that runs on Linux, where the existing Windows overlays don't work. It reads the game log and shows a short guide for the current zone.
>
> I'd like to ask permission to include the Act 1–4 zone layout images from Path of Levelling 2 <, which are credited to you,> in the overlay. Each image would be shown next to the zone guide with visible credit in the overlay itself (for example "Layout: Lolcohol, via Path of Levelling 2"), plus a link in the README.
>
> The project is non-commercial: no ads, no paid features, no donations tied to the images. If you prefer different credit wording or want the images removed at any point, I'll do it right away.
>
> Thanks for the work you've put into these, they're a big help for new players.
>
> <Bruno / GitHub: gi2k15>

A mesma mensagem vai separada ao autor do Path of Levelling 2 e ao Lolcohol, trocando a frase entre `< >` no segundo parágrafo conforme o destinatário.
