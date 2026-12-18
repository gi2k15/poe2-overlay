# Guia completo: plano de implementação

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Uma janela normal "Guia completo" (F8) que mostra a rota inteira, destaca a posição atual e deixa o Bruno clicar num passo para mover a posição do personagem.

**Architecture:** O núcleo (`core.rs`/`state.rs`, sem Tauri) ganha `Tracker::set_cursor`, `AppCore::goto_step` e a montagem do payload `FullGuide` (módulo novo `full_guide.rs`). A camada Tauri (`lib.rs` + módulo novo `full_window.rs`) cria a segunda janela oculta, expõe `get_full_guide`/`goto_step`, emite `full-guide` junto com `guide-view` em `Effect::EmitView` e trata `Effect::ToggleFullGuide` na thread de ações. O front ganha uma segunda página Vite (`full.html` + `full.ts`) que renderiza com `renderMarkup` e as mesmas classes do overlay.

**Tech Stack:** Tauri 2.13.1 (tauri-runtime-wry 2.14, tao 0.38), tauri-plugin-global-shortcut 2.4.1 (global-hotkey 0.8), Rust edition 2024, TypeScript ~6.0, Vite 8.4 (rolldown), Vitest 5.1 + jsdom, @tauri-apps/api 2.13.

**Spec:** `docs/superpowers/specs/2026-12-18-guia-completo-design.md`

## Global Constraints

- Handlers de atalho só enfileiram (`dispatch`); nada de chamada de janela, lock longo ou `register` dentro deles.
- Efeitos rodam fora do lock do núcleo, como em `run_effects` (pegar o lock, copiar, soltar, depois emitir/chamar janela).
- `route.json` e `areas.json` continuam sendo as fontes; nada novo no formato.
- Não mexer no click-through do overlay nem no modo edição (F9/Esc).
- Rótulo da janela: `full-guide`. Evento: `full-guide`. Comandos: `get_full_guide`, `goto_step(visit, step)`.
- Atalho padrão `F8`, campo `full_guide` em `[hotkeys]` do `config.toml`.
- Janela nova: com decorações, redimensionável, focável, sem "sempre por cima", criada oculta; fechar só oculta; tamanho padrão fixo, sem guardar geometria.
- Título do overlay fica exatamente `poe2-overlay`; título da janela nova é `Guia completo — poe2-overlay` (a regra do KWin depende disso, Tarefa 7).
- Texto de passos e dicas só por `renderMarkup`/`textContent`; nunca `innerHTML`.
- Só os atos presentes em `route.json` aparecem.
- Sem seletor de personagem, aparência ou edição nessa tela; vale o personagem atual do `Tracker`.
- Textos de interface em português do Brasil. Commits em português com prefixos `feat:`/`fix:`/`docs:`.

## Review Focus

1. **Voltar a posição e depois entrar numa zona à frente:** depois de um clique que leva o cursor para trás, o log deve avançar a partir da nova posição (primeira visita à frente que casa), não da antiga. Teste em Tarefa 1 (`log_moves_forward_from_cursor_set_back`).
2. **Clique com índices velhos ou inválidos** (payload desatualizado, chamada manual): `goto_step` devolve erro, não muda o cursor e não grava nada. Teste em Tarefa 2 (`goto_step_invalid_is_error_without_effects`).
3. **`config.toml` antigo sem `full_guide`, ou com F8 já usado por outra ação:** o antigo recebe F8; no conflito, o guia completo é que fica sem atalho (com aviso) e as outras ações continuam. Testes em Tarefa 3.
4. **Clique em texto colorido dentro do passo** (span de marcação) precisa mover a posição do mesmo passo, e re-renderizar não pode duplicar o handler. Testes em Tarefa 4.
5. **Rota vazia ou área ausente do `areas.json`:** o payload usa o `areaId` como nome e nível nulo; a página mostra um aviso em vez de quebrar. Testes em Tarefas 2 e 4.

---

## File Structure

Rust (`app/src-tauri/src/`):
- `state.rs` (modificar): `Tracker::set_cursor`, `Tracker::character`.
- `route.rs` (modificar): `Areas::name_or_id` (nome da área ou o próprio id), usado por `Tracker::view` e pelo payload.
- `full_guide.rs` (criar): structs serde do payload e `build_full_guide`. Sem Tauri.
- `core.rs` (modificar): `AppCore::full_guide`, `AppCore::goto_step`, `Effect::ToggleFullGuide`, ação `ToggleFullGuide`.
- `config.rs` / `hotkeys.rs` (modificar): campo `full_guide` e ação `ToggleFullGuide`.
- `full_window.rs` (criar): constantes da janela, criação, fechar-oculta e alternância. Depende de Tauri.
- `lib.rs` (modificar): `GUIDE_TITLE`, comandos, emissão do evento, criação da janela no `setup`.
- `capabilities/full-guide.json` (criar).

Front (`app/`):
- `src/types.ts` (modificar): tipos do payload.
- `src/full-guide.ts` (criar): `renderFullGuide` e `scrollToCurrent` (puros sobre o DOM, testados).
- `src/full-guide.test.ts` (criar).
- `src/full.ts` (criar): entrada da página (listen + invoke), sem lógica testável.
- `src/full.css` (criar): fundo opaco e estilos de ato/visita; o resto vem de `styles.css`.
- `full.html` (criar), `vite.config.ts` (modificar): segunda entrada.

Fora do repositório: `~/.config/kwinrulesrc` (Tarefa 7, manual). `HANDOFF.md` (Tarefa 7).

---

### Task 1: `Tracker::set_cursor`

**Files:**
- Modify: `app/src-tauri/src/state.rs` (impl `Tracker`, após `step_prev`)
- Test: `app/src-tauri/src/state.rs` (módulo `tests`, usa `fixture()`, `at()`, `c()`, `area_ev*`, `lvl` existentes; visitas da fixture: 0 G1_1 com 3 passos, 1 G1_2 com 2, 2 G1_3 com 1, 3 G1_2 com 2)

**Interfaces:**
- Produces:
  - `pub fn set_cursor(&mut self, cursor: Cursor, route: &Route) -> Result<bool, String>`: `Ok(true)` se mudou, `Ok(false)` se já estava lá, `Err` se `cursor.visit >= route.visits().len()` ou `cursor.step >= steps.len()` daquela visita (sem mudar nada). Mensagem: `format!("posição fora da rota: visita {}, passo {}", cursor.visit, cursor.step)`.
  - `pub fn character(&self) -> Option<String>`: `None` para o anônimo (`""`).
  - Regra: se a visita muda, `off_route` e `area_level` viram `None` (o Bruno declarou onde está; o nível da área antiga não vale mais). Se só o passo muda, ambos ficam.

- [ ] **Step 1: Escrever os testes que falham**

```rust
#[test] fn set_cursor_moves_to_valid_position() {
    let (r, _) = fixture(); let mut t = at(0, 0, &r);
    assert_eq!(t.set_cursor(c(2, 0), &r), Ok(true)); assert_eq!(t.cursor(), c(2, 0));
    assert_eq!(t.set_cursor(c(2, 0), &r), Ok(false));
}
#[test] fn set_cursor_rejects_out_of_range() {
    let (r, _) = fixture(); let mut t = at(1, 1, &r);
    assert_eq!(t.set_cursor(c(4, 0), &r), Err("posição fora da rota: visita 4, passo 0".into()));
    assert!(t.set_cursor(c(2, 1), &r).is_err());
    assert_eq!(t.cursor(), c(1, 1));
}
#[test] fn set_cursor_on_empty_route_is_error() {
    let r = parse_route(&json!({"gameVersion": "0", "generatedAt": "0", "sources": [], "acts": []}).to_string()).unwrap();
    let mut t = at(0, 0, &r);
    assert!(t.set_cursor(c(0, 0), &r).is_err());
}
#[test] fn set_cursor_to_other_visit_clears_off_route_and_area_level() {
    let (r, a) = fixture(); let mut t = at(3, 0, &r);
    t.apply(&area_ev_lvl(7, "G1_1"), &r, &a);
    assert_eq!(t.view(&r, &a).off_route, Some("The Riverbank".into()));
    assert_eq!(t.set_cursor(c(1, 0), &r), Ok(true));
    let v = t.view(&r, &a);
    assert_eq!((v.off_route, v.area_level), (None, None));
}
#[test] fn set_cursor_same_visit_keeps_area_level() {
    let (r, a) = fixture(); let mut t = at(0, 0, &r);
    t.apply(&area_ev_lvl(3, "G1_1"), &r, &a);
    assert_eq!(t.set_cursor(c(0, 2), &r), Ok(true));
    assert_eq!(t.view(&r, &a).area_level, Some(3));
}
#[test] fn log_moves_forward_from_cursor_set_back() {
    let (r, a) = fixture(); let mut t = at(3, 0, &r);
    t.set_cursor(c(0, 1), &r).unwrap();
    t.apply(&area_ev("G1_2"), &r, &a);
    assert_eq!(t.cursor(), c(1, 0));
}
#[test] fn set_cursor_is_saved_for_current_character() {
    let (r, a) = fixture(); let mut t = at(0, 0, &r);
    t.apply(&lvl("A", 2), &r, &a);
    t.set_cursor(c(2, 0), &r).unwrap();
    assert_eq!(t.progress().characters["A"].cursor, c(2, 0));
    assert_eq!(t.character(), Some("A".into()));
}
#[test] fn anonymous_character_is_none() {
    let (r, _) = fixture(); assert_eq!(at(0, 0, &r).character(), None);
}
```

- [ ] **Step 2: Rodar e ver falhar**

Run: `cargo test --manifest-path app/src-tauri/Cargo.toml set_cursor`
Expected: erro de compilação, `no method named set_cursor`.

- [ ] **Step 3: Implementar `set_cursor` e `character` em `state.rs`**

Validar com `route.visits()`; gravar com `cur_mut().cursor = cursor`. `Tracker::view` pode passar a usar `character()` no campo `character`.

- [ ] **Step 4: Rodar e ver passar**

Run: `cargo test --manifest-path app/src-tauri/Cargo.toml`
Expected: todos passam (73 + 8).

- [ ] **Step 5: Commit**

```bash
git add app/src-tauri/src/state.rs
git commit -m "feat: Tracker::set_cursor com validação de índices"
```

---

### Task 2: Payload `FullGuide` e `AppCore::goto_step`

**Files:**
- Create: `app/src-tauri/src/full_guide.rs`
- Modify: `app/src-tauri/src/route.rs` (impl `Areas`), `app/src-tauri/src/state.rs` (`Tracker::view` usa `name_or_id`), `app/src-tauri/src/core.rs`, `app/src-tauri/src/lib.rs` (só `pub mod full_guide;`)
- Test: `app/src-tauri/src/full_guide.rs` (módulo `tests`), `app/src-tauri/src/core.rs` (módulo `tests`)

**Interfaces:**
- Consumes: `Tracker::set_cursor`, `Tracker::character` (Tarefa 1); `Cursor`, `StepView` de `state.rs`.
- Produces:
  - `Areas::name_or_id(&self, id: &str) -> String`
  - Em `full_guide.rs`, todos com `#[derive(Debug, Clone, PartialEq, Serialize)]` e `#[serde(rename_all = "camelCase")]`:
    ```rust
    pub struct FullGuide { pub acts: Vec<FullAct>, pub cursor: Cursor, pub character: Option<String> }
    pub struct FullAct { pub act: u8, pub visits: Vec<FullVisit> }
    pub struct FullVisit {
        pub index: usize,            // índice global da visita (o mesmo de Cursor.visit)
        pub zone_name: String,       // Areas::name_or_id
        pub area_level: Option<u32>, // nível do areas.json; None se a área não existir
        pub steps: Vec<StepView>,
        pub tips: Vec<String>,       // todas as dicas da visita
    }
    pub fn build_full_guide(route: &Route, areas: &Areas, cursor: Cursor, character: Option<String>) -> FullGuide
    ```
  - `AppCore::full_guide(&self) -> FullGuide`
  - `AppCore::goto_step(&mut self, visit: usize, step: usize) -> Result<Vec<Effect>, String>`: `Ok(Self::changed(..))` (ou seja, `[EmitView, SaveProgress]` ou `[]`); repassa o `Err` de `set_cursor`.

- [ ] **Step 1: Escrever os testes que falham em `full_guide.rs`**

Fixture local via `parse_route`/`parse_areas` (mesmo formato de `state.rs`): ato 1 com `G1_1` (3 passos, passo 1 opcional, dicas `"dica A"` e `"dica B"`) e `G1_2` (1 passo); ato 2 com `G2_9` (1 passo) ausente das áreas. Áreas: `G1_1` "The Riverbank" nível 1, `G1_2` "Clearfell" nível 2.

```rust
#[test] fn groups_visits_by_act_with_global_index() {
    let (r, a) = fixture(); let g = build_full_guide(&r, &a, Cursor { visit: 1, step: 0 }, Some("A".into()));
    assert_eq!(g.acts.iter().map(|x| x.act).collect::<Vec<_>>(), vec![1, 2]);
    assert_eq!(g.acts[0].visits.iter().map(|v| v.index).collect::<Vec<_>>(), vec![0, 1]);
    assert_eq!(g.acts[1].visits[0].index, 2);
    assert_eq!((g.cursor, g.character.as_deref()), (Cursor { visit: 1, step: 0 }, Some("A")));
}
#[test] fn visit_has_name_level_steps_and_all_tips() {
    let (r, a) = fixture(); let v = &build_full_guide(&r, &a, Cursor::default(), None).acts[0].visits[0];
    assert_eq!((v.zone_name.as_str(), v.area_level), ("The Riverbank", Some(1)));
    assert_eq!(v.steps.len(), 3); assert!(v.steps[1].optional); assert!(!v.steps[0].optional);
    assert_eq!(v.tips, vec!["dica A".to_string(), "dica B".to_string()]);
}
#[test] fn missing_area_uses_id_and_no_level() {
    let (r, a) = fixture(); let v = &build_full_guide(&r, &a, Cursor::default(), None).acts[1].visits[0];
    assert_eq!((v.zone_name.as_str(), v.area_level), ("G2_9", None));
}
#[test] fn empty_route_has_no_acts() { /* acts: [] → g.acts.is_empty() */ }
#[test] fn json_shape_matches_front() {
    let (r, a) = fixture(); let j = serde_json::to_value(build_full_guide(&r, &a, Cursor::default(), None)).unwrap();
    let v = &j["acts"][0]["visits"][0];
    assert!(v["zoneName"].is_string() && v["areaLevel"].is_number() && v["steps"][0]["optional"].is_boolean());
    assert_eq!(j["cursor"], serde_json::json!({"visit": 0, "step": 0}));
    assert!(j["character"].is_null());
}
```

- [ ] **Step 2: Escrever os testes que falham em `core.rs`** (usa `core()` com `load_sample`: visita 2 é Mud Burrow com 2 passos)

```rust
#[test] fn goto_step_moves_and_saves() {
    let mut c = core();
    assert_eq!(c.goto_step(2, 1), Ok(vec![Effect::EmitView, Effect::SaveProgress]));
    assert_eq!(c.view().zone_name, "Mud Burrow");
    assert_eq!(c.full_guide().cursor, Cursor { visit: 2, step: 1 });
}
#[test] fn goto_step_same_position_has_no_effect() { assert_eq!(core().goto_step(0, 0), Ok(vec![])); }
#[test] fn goto_step_invalid_is_error_without_effects() {
    let mut c = core(); c.goto_step(2, 0).unwrap();
    assert!(c.goto_step(5, 0).is_err()); assert!(c.goto_step(0, 9).is_err());
    assert_eq!(c.tracker.cursor(), Cursor { visit: 2, step: 0 });
}
#[test] fn full_guide_has_whole_route() { assert_eq!(core().full_guide().acts[0].visits.len(), 5); }
```

- [ ] **Step 3: Rodar e ver falhar**

Run: `cargo test --manifest-path app/src-tauri/Cargo.toml full_guide goto_step`
Expected: erro de compilação (módulo e métodos inexistentes). Se o filtro duplo não for aceito, rodar sem filtro.

- [ ] **Step 4: Implementar** `Areas::name_or_id`, `full_guide.rs`, `AppCore::full_guide` e `AppCore::goto_step`; trocar o `map_or` de `Tracker::view` por `name_or_id`.

- [ ] **Step 5: Rodar tudo e ver passar**

Run: `cargo test --manifest-path app/src-tauri/Cargo.toml`
Expected: todos passam.

- [ ] **Step 6: Commit**

```bash
git add app/src-tauri/src/full_guide.rs app/src-tauri/src/route.rs app/src-tauri/src/state.rs app/src-tauri/src/core.rs app/src-tauri/src/lib.rs
git commit -m "feat: payload do guia completo e goto_step no núcleo"
```

---

### Task 3: Atalho `ToggleFullGuide` (F8)

**Files:**
- Modify: `app/src-tauri/src/config.rs` (`HotkeysConfig` + `Default`), `app/src-tauri/src/hotkeys.rs` (`HotkeyAction`, `bindings`), `app/src-tauri/src/core.rs` (`Effect`, `on_action`), `app/src-tauri/src/lib.rs` (braço provisório em `run_effects`)
- Test: os módulos `tests` de `config.rs`, `hotkeys.rs` e `core.rs`

**Interfaces:**
- Produces:
  - `HotkeysConfig.full_guide: String`, padrão `"F8"`.
  - `HotkeyAction::ToggleFullGuide`; em `bindings`, o item `(HotkeyAction::ToggleFullGuide, "full_guide", &cfg.full_guide, &def.full_guide)` vai **por último** (num conflito, quem perde é o guia completo).
  - `Effect::ToggleFullGuide`; `on_action(ToggleFullGuide)` devolve `vec![Effect::ToggleFullGuide]` sem mexer em `visible`/`edit_mode`.
  - Em `run_effects`, `Effect::ToggleFullGuide => {}` até a Tarefa 6 (o `match` precisa compilar).

- [ ] **Step 1: Escrever/ajustar os testes que falham**

```rust
// config.rs: em defaults_match_spec
assert_eq!(c.hotkeys.full_guide, "F8");
// config.rs: novo
#[test] fn old_config_without_full_guide_gets_f8() {
    let c: Config = toml::from_str("[hotkeys]\nstep_next = \"Alt+J\"\n").unwrap();
    assert_eq!((c.hotkeys.step_next.as_str(), c.hotkeys.full_guide.as_str()), ("Alt+J", "F8"));
}
// hotkeys.rs: default_bindings_parse passa a esperar 6; invalid_hotkey_falls_back_to_default 6; duplicate_hotkey_is_ignored 5
#[test] fn full_guide_default_is_f8() {
    let (b, _) = bindings(&HotkeysConfig::default());
    assert!(b.iter().any(|(s, a)| *a == HotkeyAction::ToggleFullGuide && *s == "F8".parse().unwrap()));
}
#[test] fn full_guide_conflict_drops_full_guide() {
    let mut h = HotkeysConfig::default(); h.edit_mode = "F8".into();
    let (b, w) = bindings(&h);
    assert_eq!((b.len(), w.len()), (5, 1));
    assert!(b.iter().any(|(s, a)| *a == HotkeyAction::ToggleEdit && *s == "F8".parse().unwrap()));
    assert!(!b.iter().any(|(_, a)| *a == HotkeyAction::ToggleFullGuide));
}
// core.rs
#[test] fn toggle_full_guide_action() {
    let mut c = core();
    assert_eq!(c.on_action(HotkeyAction::ToggleFullGuide), vec![Effect::ToggleFullGuide]);
    assert!(c.visible); assert!(!c.edit_mode);
}
```

Se `toml::from_str` direto não for o padrão do arquivo, usar o mesmo caminho de `partial_toml_fills_defaults` (arquivo temporário + `load_config`).

- [ ] **Step 2: Rodar e ver falhar**

Run: `cargo test --manifest-path app/src-tauri/Cargo.toml`
Expected: erro de compilação (`full_guide`, `ToggleFullGuide` inexistentes).

- [ ] **Step 3: Implementar** os campos, a ação, o efeito e o braço vazio em `run_effects`.

- [ ] **Step 4: Rodar e ver passar**

Run: `cargo test --manifest-path app/src-tauri/Cargo.toml`
Expected: todos passam.

- [ ] **Step 5: Commit**

```bash
git add app/src-tauri/src/config.rs app/src-tauri/src/hotkeys.rs app/src-tauri/src/core.rs app/src-tauri/src/lib.rs
git commit -m "feat: atalho F8 (full_guide) para o guia completo"
```

---

### Task 4: Renderização do guia completo (TS)

**Files:**
- Modify: `app/src/types.ts`
- Create: `app/src/full-guide.ts`
- Test: `app/src/full-guide.test.ts` (`// @vitest-environment jsdom`, como `guide.test.ts`)

**Interfaces:**
- Consumes: o JSON de `FullGuide` (Tarefa 2), `renderMarkup` de `./markup`.
- Produces (em `types.ts`, espelhando o serde):
  ```ts
  export interface Cursor { visit: number; step: number }
  export interface FullVisit { index: number; zoneName: string; areaLevel: number | null; steps: Step[]; tips: string[] }
  export interface FullAct { act: number; visits: FullVisit[] }
  export interface FullGuide { acts: FullAct[]; cursor: Cursor; character: string | null }
  ```
- Produces (em `full-guide.ts`):
  - `export function renderFullGuide(root: HTMLElement, guide: FullGuide, onGoto: (visit: number, step: number) => void): void`: substitui os filhos de `root` (não troca o próprio `root`, para manter o `scrollTop` entre renders).
  - `export function scrollToCurrent(root: HTMLElement): void`: `scrollIntoView({ block: 'center' })` em `li.atual`, senão em `details.visita.atual`; sem nada, não faz nada.
- Estrutura do DOM (os testes dependem dela):
  - `div.cab` com `span.zona` = `Guia completo` e `span.ato` = personagem ou `sem personagem`.
  - `div.dica-clique` = `Clique num passo para marcar “estou aqui”.`
  - Sem atos: `div.aviso` = `A rota ainda não tem atos.` (e nada mais além do cabeçalho).
  - Por ato: `section.ato-sec` com `h2` = `Ato N`.
  - Por visita: `details.visita` com `data-visit` = índice global; classe extra `feita` (índice < `cursor.visit`) ou `atual` (igual); atributo `open` se índice ≥ `cursor.visit` (feitas vêm recolhidas, atual e futuras abertas; o usuário pode abrir/fechar, e um novo render volta ao padrão).
  - `summary` com `span.zona` (nome) e, se `areaLevel !== null`, `span.nivel-area` = `nível N`.
  - `ol` com um `li` por passo, `data-visit`/`data-step`, classe `feito` (visita feita, ou mesma visita e passo < `cursor.step`), `atual` (posição exata), `opc` (opcional e não feito/atual); conteúdo via `renderMarkup`. Um listener de `click` por `li` (nós novos a cada render, então nada acumula) chama `onGoto(visit, step)`.
  - Para cada dica: `div.prox` com `span.dica` = `Dica:`, espaço, `renderMarkup(tip)`.

- [ ] **Step 1: Escrever os testes que falham**

Fixture `base: FullGuide` com ato 1 = visitas 0 (`The Riverbank`, nível 1, 2 passos) e 1 (`Clearfell`, nível 2, passos `'Pegue o {area:waypoint}'`, `'Mate {boss:Beira}'`, `'<b>opcional</b>'` com `optional: true`, dica `'venda {quest:itens}'`); ato 2 = visita 2 (`G2_9`, `areaLevel: null`, 1 passo); `cursor: { visit: 1, step: 1 }`, `character: 'Bruno'`.

```ts
test('marca feito, atual e opcional pela posição', () => {
  render();
  const cls = (v: number) => [...root.querySelectorAll(`li[data-visit="${v}"]`)].map((l) => l.className);
  expect(cls(0)).toEqual(['feito', 'feito']);
  expect(cls(1)).toEqual(['feito', 'atual', 'opc']);
  expect(cls(2)).toEqual(['']);
});
test('visitas feitas recolhidas, atual e futuras abertas', () => {
  render();
  const d = (v: number) => root.querySelector<HTMLDetailsElement>(`details[data-visit="${v}"]`)!;
  expect([d(0).open, d(1).open, d(2).open]).toEqual([false, true, true]);
  expect(d(0).classList.contains('feita')).toBe(true);
  expect(d(1).classList.contains('atual')).toBe(true);
});
test('atos, nome e nível', () => {
  render();
  expect([...root.querySelectorAll('section.ato-sec h2')].map((h) => h.textContent)).toEqual(['Ato 1', 'Ato 2']);
  expect(root.querySelector('details[data-visit="1"] .nivel-area')!.textContent).toBe('nível 2');
  expect(root.querySelector('details[data-visit="2"] .nivel-area')).toBeNull();
  expect(root.querySelector('details[data-visit="2"] summary .zona')!.textContent).toBe('G2_9');
});
test('clique no texto colorido move para aquele passo', () => {
  const onGoto = vi.fn(); render({}, onGoto);
  root.querySelector<HTMLElement>('li[data-visit="1"][data-step="1"] .boss')!.click();
  expect(onGoto).toHaveBeenCalledExactlyOnceWith(1, 1);
});
test('re-render não duplica o clique', () => {
  const onGoto = vi.fn(); render({}, onGoto); render({}, onGoto);
  root.querySelector<HTMLElement>('li[data-visit="0"][data-step="0"]')!.click();
  expect(onGoto).toHaveBeenCalledTimes(1);
});
test('marcação e HTML literal', () => {
  render();
  const li = root.querySelector('li[data-visit="1"][data-step="2"]')!;
  expect(li.querySelector('b')).toBeNull();
  expect(li.textContent).toBe('<b>opcional</b>');
  expect(root.querySelector('details[data-visit="1"] .prox')!.textContent).toBe('Dica: venda itens');
});
test('cabeçalho e aviso de clique', () => {
  render({ character: null });
  expect(root.querySelector('.cab .ato')!.textContent).toBe('sem personagem');
  expect(root.querySelector('.dica-clique')!.textContent).toBe('Clique num passo para marcar “estou aqui”.');
});
test('rota sem atos mostra aviso', () => {
  render({ acts: [] });
  expect(root.querySelector('.aviso')!.textContent).toBe('A rota ainda não tem atos.');
  expect(root.querySelector('li')).toBeNull();
});
test('scrollToCurrent centraliza o passo atual', () => {
  const spy = vi.fn(); Element.prototype.scrollIntoView = spy; // jsdom não implementa
  render(); scrollToCurrent(root);
  expect(spy).toHaveBeenCalledWith({ block: 'center' });
  expect(spy.mock.contexts[0]).toBe(root.querySelector('li.atual'));
});
```

(`render(over = {}, onGoto = () => {})` chama `renderFullGuide(root, { ...base, ...over }, onGoto)`.)

- [ ] **Step 2: Rodar e ver falhar**

Run: `pnpm --dir app vitest run src/full-guide.test.ts`
Expected: FAIL, módulo `./full-guide` não encontrado.

- [ ] **Step 3: Implementar** os tipos e `full-guide.ts` (pode reaproveitar o padrão do helper `el` de `guide.ts`; copiar é aceitável, ou exportá-lo de `guide.ts`).

- [ ] **Step 4: Rodar e ver passar, e checar tipos**

Run: `pnpm --dir app vitest run`
Expected: todos passam (34 + 9).
Run: `pnpm --dir app exec tsc`
Expected: sem erros.

- [ ] **Step 5: Commit**

```bash
git add app/src/types.ts app/src/full-guide.ts app/src/full-guide.test.ts
git commit -m "feat: renderização do guia completo com posição clicável"
```

---

### Task 5: Página `full.html` e entrada no Vite

**Files:**
- Create: `app/full.html`, `app/src/full.ts`, `app/src/full.css`
- Modify: `app/vite.config.ts`

**Interfaces:**
- Consumes: `renderFullGuide`, `scrollToCurrent` (Tarefa 4); comandos `get_full_guide` → `FullGuide` e `goto_step({ visit, step })` → `Result<(), String>`; eventos `full-guide` (payload `FullGuide`) e `full-guide-shown` (sem payload), todos ligados na Tarefa 6.
- Produces: página `full.html` servida em dev (`http://localhost:1420/full.html`) e gerada em `dist/full.html` no build.

- [ ] **Step 1: `vite.config.ts`**: acrescentar `build.rolldownOptions.input = { main: resolve(import.meta.dirname, 'index.html'), full: resolve(import.meta.dirname, 'full.html') }` (`resolve` de `node:path`; Vite 8 usa `rolldownOptions`, `rollupOptions` está obsoleto).

- [ ] **Step 2: `full.html`**: igual ao `index.html`, com `<title>Guia completo — poe2-overlay</title>` (o mesmo título da janela, para o caso de o WebKit sincronizar o título), `styles.css` + `/src/full.css`, script `/src/full.ts`, corpo `<div id="completo" class="guia completo"></div>`.

- [ ] **Step 3: `full.css`**: `html, body { background: #141414; }` e `.completo { --op: 1; border-radius: 0; }` (janela opaca, mesmo tom do overlay); estilos de `section.ato-sec h2`, `details.visita`, `summary` (zona em `var(--area)`, `.nivel-area` em `var(--opcional)`, 12px), `details.visita.feita summary` em `var(--feito)`, `details.visita.atual` com borda esquerda `var(--quest)`, `.dica-clique` em `var(--opcional)` 12px, `li[data-step] { cursor: pointer }` e `li[data-step]:hover { background: #ffffff0d }`. Sem `installFullRepaint` (a janela não é transparente; ver Tarefa 7).

- [ ] **Step 4: `full.ts`**, no padrão de `main.ts`: `listen<FullGuide>('full-guide')` e `listen('full-guide-shown')` registrados **antes** do `invoke<FullGuide>('get_full_guide')`; se um evento chegar antes, o snapshot é descartado (`guide ??= snap`). Primeiro render chama `scrollToCurrent(root)`; `full-guide-shown` chama `scrollToCurrent(root)`; renders seguintes não rolam (não arrancar o Bruno do ponto onde está lendo). `onGoto` faz `invoke('goto_step', { visit, step }).catch((e) => console.error(e))`; quem re-renderiza é o evento `full-guide` que volta do Rust.

- [ ] **Step 5: Verificar build e tipos**

Run: `pnpm --dir app build`
Expected: sucesso; `app/dist/full.html` e `app/dist/index.html` existem.
Run: `pnpm --dir app vitest run`
Expected: todos passam.

- [ ] **Step 6: Commit**

```bash
git add app/full.html app/src/full.ts app/src/full.css app/vite.config.ts
git commit -m "feat: página do guia completo como segunda entrada do Vite"
```

---

### Task 6: Janela `full-guide`, comandos e eventos (Tauri)

**Files:**
- Create: `app/src-tauri/src/full_window.rs`, `app/src-tauri/capabilities/full-guide.json`
- Modify: `app/src-tauri/src/lib.rs` (`mod full_window;`, `GUIDE_TITLE`, `run_effects`, comandos, `generate_handler!`, `setup`)
- Test: `app/src-tauri/src/full_window.rs` (módulo `tests`)

**Interfaces:**
- Consumes: `AppCore::full_guide`, `AppCore::goto_step` (Tarefa 2); `Effect::ToggleFullGuide` (Tarefa 3); página `full.html` (Tarefa 5).
- Produces:
  - Em `lib.rs`: `pub(crate) const GUIDE_TITLE: &str = "poe2-overlay";` usado em `create_window` no lugar do literal.
  - Em `full_window.rs`:
    ```rust
    pub const FULL_GUIDE: &str = "full-guide";
    pub const FULL_GUIDE_TITLE: &str = "Guia completo — poe2-overlay";
    pub fn create_full_guide_window(app: &AppHandle) -> tauri::Result<()>
    pub fn toggle_full_guide(app: &AppHandle)
    ```
  - Comandos em `lib.rs`:
    ```rust
    #[tauri::command] fn get_full_guide(core: tauri::State<Mutex<AppCore>>) -> FullGuide
    #[tauri::command] fn goto_step(app: AppHandle, visit: usize, step: usize) -> Result<(), String>
    ```
    `goto_step`: `let effects = lock_core(&app).goto_step(visit, step)?;` (o guard morre no fim da instrução) e depois `run_effects(&app, effects)`, como `select_character`.
  - Eventos: `full-guide` (payload `FullGuide`) para o rótulo `full-guide`; `full-guide-shown` (payload `()`) depois de mostrar.

- [ ] **Step 1: Escrever o teste que falha** (prende o contrato com a regra do KWin)

```rust
#[test] fn kwin_rule_titles() {
    assert_eq!(crate::GUIDE_TITLE, "poe2-overlay");
    assert_ne!(FULL_GUIDE_TITLE, crate::GUIDE_TITLE);
    assert_eq!(FULL_GUIDE, "full-guide");
}
```

- [ ] **Step 2: Rodar e ver falhar**

Run: `cargo test --manifest-path app/src-tauri/Cargo.toml kwin_rule_titles`
Expected: erro de compilação (`full_window`/`GUIDE_TITLE` inexistentes).

- [ ] **Step 3: `create_full_guide_window`**: `WebviewWindowBuilder::new(app, FULL_GUIDE, WebviewUrl::App("full.html".into()))` com `.title(FULL_GUIDE_TITLE)`, `.inner_size(760.0, 860.0)`, `.min_inner_size(420.0, 320.0)`, `.resizable(true)`, `.decorations(true)`, `.always_on_top(false)`, `.visible(false)` e `.build()?`. Fechar só oculta: `window.on_window_event` com `WindowEvent::CloseRequested { api, .. }` → `api.prevent_close()` + `hide()` num clone da janela.

- [ ] **Step 4: `toggle_full_guide`**: roda na thread de ações (via `run_effects`), nunca no handler. Se `is_visible() && is_focused()`, `hide()`. Senão: `show()`, `unminimize()`, `set_focus()` e `app.emit_to(FULL_GUIDE, "full-guide-shown", ())`. Decisão: visível mas atrás do jogo → F8 traz para a frente em vez de ocultar. Erros de janela só vão para `eprintln!`.

- [ ] **Step 5: Ligar em `lib.rs`**:
  - `Effect::EmitView`: sob um único lock, copiar `view()` e `full_guide()`; soltar; emitir `guide-view` para `GUIDE` e `full-guide` para `FULL_GUIDE`.
  - `Effect::ToggleFullGuide => full_window::toggle_full_guide(app)`.
  - `generate_handler![get_snapshot, set_appearance, select_character, get_full_guide, goto_step]`.
  - No `setup`, `create_full_guide_window(&handle)?` depois de `create_window(&handle, &guide)?` (o estado já foi gerenciado antes, então a página pode chamar `get_full_guide` cedo).
  - `capabilities/full-guide.json`: `identifier: "full-guide"`, `windows: ["full-guide"]`, `permissions: ["core:default"]`. O `default.json` continua só com `guide`.

- [ ] **Step 6: Rodar os testes**

Run: `cargo test --manifest-path app/src-tauri/Cargo.toml`
Expected: todos passam.
Run: `pnpm --dir app vitest run`
Expected: todos passam.

- [ ] **Step 7: Fumaça sem o jogo** (antes da regra do KWin a janela nova ainda casa a regra; só conferir que abre e que nada travou)

Run: `cd app && pnpm tauri dev`
Expected: o overlay abre como antes; F8 mostra a janela "Guia completo — poe2-overlay" com o Ato 1 e a visita atual centralizada; o terminal não mostra erro de permissão de IPC.

- [ ] **Step 8: Commit**

```bash
git add app/src-tauri/src/full_window.rs app/src-tauri/src/lib.rs app/src-tauri/capabilities/full-guide.json
git commit -m "feat: janela do guia completo (F8) com goto_step e evento full-guide"
```

---

### Task 7: Regra do KWin, teste com o jogo e HANDOFF

Manual, com o Bruno (KWin real, Plasma 6, XWayland). Não há teste automatizado.

**Files:**
- Modify (fora do repositório): `~/.config/kwinrulesrc`, grupo `[poe2overlay-keep-above]`
- Modify: `HANDOFF.md`

**Decisão:** distinguir pelo título. As duas janelas têm o mesmo `WM_CLASS` (o GTK usa o nome do programa para o processo inteiro, e o Tauri/tao não expõe um `WM_CLASS` por janela). A regra mantém `wmclass=^(spike|poe2-overlay)\s` (regex, completa) e ganha `title=poe2-overlay` com `titlematch=1` (exato). As propriedades da regra se combinam com E, então só a janela com título exatamente `poe2-overlay` leva "acima/overlay/sem foco". A janela `Guia completo — poe2-overlay` fica normal. Efeito colateral: o binário do spike deixa de casar (ele já não é usado).

- [ ] **Step 1: Conferir classe e título reais** com o app rodando (`cd app && pnpm tauri dev`, F8 para mostrar a janela nova). Rodar `xprop WM_CLASS _NET_WM_NAME` e clicar em cada janela.
Expected: as duas com `WM_CLASS = "poe2-overlay", "Poe2-overlay"` (ou equivalente que case a regex); `_NET_WM_NAME` = `"poe2-overlay"` no overlay e `"Guia completo — poe2-overlay"` na janela nova. Se o título do overlay vier diferente, parar e rever a decisão.

- [ ] **Step 2: Backup**

```bash
cp ~/.config/kwinrulesrc ~/.config/kwinrulesrc.bak-guia-completo
```

- [ ] **Step 3: Acrescentar o título à regra**

```bash
kwriteconfig6 --file kwinrulesrc --group poe2overlay-keep-above --key title poe2-overlay
```

```bash
kwriteconfig6 --file kwinrulesrc --group poe2overlay-keep-above --key titlematch 1
```

```bash
qdbus6 org.kde.KWin /KWin reconfigure
```

- [ ] **Step 4: Testar com o jogo aberto** (reiniciar o app depois do reconfigure):
  - overlay continua acima do PoE2 em tela cheia, sem roubar foco, clique atravessando; F9/Esc/F10/Alt+↓/↑ como antes;
  - F8 com o jogo em foco: a janela nova aparece na frente, focada, com a visita atual centralizada; aparece na barra de tarefas e no Alt+Tab;
  - clicar num passo: ele fica em destaque, os anteriores riscados; o overlay troca de zona/passo;
  - Alt+↓ no jogo e entrar numa zona nova: a janela nova se atualiza sozinha;
  - F8 com a janela visível oculta; o botão de fechar oculta e F8 mostra de novo; o app continua rodando;
  - nenhum travamento ao apertar F8 repetidas vezes rápido;
  - passar o mouse e rolar na janela nova não apaga partes dela (se apagar, chamar `installFullRepaint(document, root)` em `full.ts` e anotar).
  Se o foco não vier (prevenção de roubo de foco do KWin), anotar no HANDOFF e levar ao Bruno antes de mexer em mais regras.

- [ ] **Step 5: Atualizar `HANDOFF.md`** (uma tela, sobrescrevendo o desatualizado): no "Feito", o guia completo (F8, clique move a posição, fechar oculta); nos atalhos, F8; no "Requisito do sistema", a regra agora casa classe `^(spike|poe2-overlay)\s` **e** título exato `poe2-overlay` (`title=poe2-overlay`, `titlematch=1`), com os três comandos acima para recriar em outra máquina e o backup `~/.config/kwinrulesrc.bak-guia-completo`; tirar o item 0 dos próximos passos e a menção a "falta o plano"; atualizar a contagem de testes (Rust e Vitest).

- [ ] **Step 6: Verificação final**

Run: `cargo test --manifest-path app/src-tauri/Cargo.toml`
Expected: todos passam.
Run: `pnpm --dir app build`
Expected: sucesso.
Run: `pnpm --dir app vitest run`
Expected: todos passam.

- [ ] **Step 7: Commit**

```bash
git add HANDOFF.md
git commit -m "docs: HANDOFF com o guia completo e a regra do KWin por título"
```

---

## Self-review

- **Cobertura do spec:** `get_full_guide` (T2, T6); evento `full-guide` nas mesmas `Effect`s (T6, `EmitView`); `goto_step` com validação, `set_cursor`, gravação e efeitos (T1, T2, T6); janela `full-guide` decorada/redimensionável/focável/oculta, fechar oculta (T6); `ToggleFullGuide` F8 em `[hotkeys]`, handler só enfileira (T3, T6); segunda página Vite (T5); mesmas marcações e visual, visita atual aberta e centralizada, outras recolhíveis, aviso de clique (T4, T5); só atos presentes (T2, T4); regra do KWin testada e documentada (T7). Atualização automática por zona/atalho: sai de `EmitView` (T6), conferida em T7.
- **Tipos:** `FullGuide`/`FullAct`/`FullVisit`/`Cursor` iguais em Rust (camelCase) e TS; `goto_step(visit, step)` igual no comando, no núcleo e no `invoke`; `FULL_GUIDE = "full-guide"` igual ao rótulo da capability.
- **Suposições minhas (o Bruno pode corrigir):** mudar de visita pelo clique zera `off_route` e o nível da área; visitas feitas vêm recolhidas; F8 com a janela visível mas sem foco traz para a frente; o rodapé do overlay não ganha "F8 guia".
