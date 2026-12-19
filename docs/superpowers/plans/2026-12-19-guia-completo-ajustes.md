# Ajustes do guia completo: plano de implementação

> **Para agentes:** SUB-SKILL OBRIGATÓRIA: use superpowers:subagent-driven-development (recomendado) ou superpowers:executing-plans para executar este plano tarefa a tarefa. Os passos usam checkbox (`- [ ]`).

**Goal:** F8 só abre com o jogo em foco, atos colapsáveis, recompensa como campo `reward` do passo da luta, conclusão por passo (clique/Shift+clique) e legendas de atalho fixas na base das duas janelas.

**Architecture:** As regras ficam no núcleo sem Tauri (`state.rs`, `core.rs`, `full_guide.rs`, `full_window::decide_toggle`); a camada Tauri só executa `Effect`s e expõe o comando `toggle_step`. O progresso ganha `done` (conjunto de `StepKey` por zona+ocorrência+passo) e o cursor salvo passa a ser a posição no jogo, que só avança; o passo atual é sempre o primeiro pendente a partir de `(cursor.visit, 0)`. A rota migra os passos `kind: "buff"` para `reward` do passo anterior com um script Python reproduzível no `pipeline/`.

**Tech Stack:** Rust (Tauri 2, serde), TypeScript sem framework (Vitest + jsdom), Python 3 (uv, jsonschema, pytest).

**Spec:** `docs/superpowers/specs/2026-12-19-guia-completo-ajustes-design.md` (aprovada). Base: `docs/superpowers/specs/2026-12-18-guia-completo-design.md`.

## Global Constraints

- Nunca bloquear dentro de um handler de atalho: o handler só enfileira (`dispatch`); decisões no núcleo, janela na thread de ações.
- Núcleo sem Tauri: `state.rs`, `core.rs`, `full_guide.rs`, `route.rs` não importam `tauri`.
- Front renderiza só com `textContent`/`renderMarkup` (nunca `innerHTML`), inclusive o `reward`.
- Fechar com F8 vale de qualquer foco; abrir exige o jogo ativo, salvo com `only_when_game_focused = false` (sem gating).
- O `cursor.visit` nunca recua por marcação/desmarcação; `apply` continua buscando só para frente.
- `reward` é uma string com a mesma marcação do texto; dois `buff` no mesmo hospedeiro são unidos com `"; "`.
- `kind: "buff"` sai do enum de passo; `{buff:…}` continua válido como marcação, mas só em `reward` e em dicas, nunca em `text` de passo.
- Cor das legendas: cinza `#999999` (`var(--rodape)`).
- Comandos de verificação (todos precisam passar antes de cada commit):
  - `cargo test --manifest-path app/src-tauri/Cargo.toml`
  - `pnpm --dir app vitest run` e `pnpm --dir app build` (o `tsc` roda no build)
  - `uv run --project pipeline --frozen pytest pipeline/tests -q`
  - `uv run --project pipeline --frozen poe2route validate --offline`
- Não rodar `cargo fmt` (rustfmt não instalado; o `generate_handler!` é irregular de propósito).
- Commits em português, no padrão do projeto (`feat:`, `fix:`, `test:`, `docs:`). Subagentes commitam quando a tarefa manda, nunca fazem fetch/pull/push.

## Review Focus

1. **Progresso antigo:** `progress.json` sem `done` e com cursor `(3,1)` deve abrir no mesmo passo, com tudo antes dele concluído; um `done: []` já salvo (tudo desmarcado de propósito) NÃO pode ser re-migrado. Teste: Tarefa 4 (`old_progress_migrates_done_before_cursor`, `saved_empty_done_is_not_remigrated`).
2. **Cursor nunca recua por marcação:** desmarcar (simples ou Shift) passos antes ou na visita atual não pode levar o overlay a uma zona anterior, e o log continua achando a zona à frente. Teste: Tarefa 4 (`range_unmark_keeps_visit`, `log_still_searches_forward_after_unmark`).
3. **Shift+clique entre atos:** o intervalo usa a ordem global (índice global da visita), atravessando atos; o front precisa mandar o índice global e `range: true`. Testes: Tarefa 4 (`range_crosses_acts`) e Tarefa 5 (`shift+clique no ato 2 manda range`).
4. **Recompensa perdida na migração:** todo `{buff:…}` antigo tem de aparecer num `reward` da mesma zona/ato, e nenhum `text` de passo pode ter `{buff:`. Testes: Tarefa 3 (`test_every_old_buff_is_in_a_reward`, `test_buff_markup_in_step_text_is_error`).
5. **F8 com o guia visível fora do jogo:** tem de fechar; F8 com o guia oculto fora do jogo não faz nada; com `only_when_game_focused = false` sempre abre. Testes: Tarefa 1 (`toggle_decision`, `full_guide_toggle_carries_can_show`).

Extra (sem teste automatizável além do indicado): o estado aberto/fechado do ato não pode ser sobrescrito pelo `open` programático (o evento `toggle` dispara também para mudanças por código; por isso a escolha é gravada no `click` do `summary`). Teste: Tarefa 5 (`ato recolhido pelo leitor continua recolhido após re-render`).

---

## Estrutura de arquivos

| Arquivo | Responsabilidade | Tarefas |
|---|---|---|
| `app/src-tauri/src/full_window.rs` | `decide_toggle` com `can_show`; `toggle_full_guide(app, can_show)` | 1 |
| `app/src-tauri/src/core.rs` | `Effect::ToggleFullGuide { can_show }`; `toggle_step`; dicas de atalho | 1, 4, 6 |
| `app/src-tauri/src/lib.rs` | executa o efeito; comando `toggle_step` no lugar de `goto_step` | 1, 4 |
| `contract/route.schema.json`, `contract/examples/route-full.json` | `step.reward`; sem `buff` no enum | 2, 3 |
| `app/src-tauri/src/route.rs` | `Step.reward` | 2 |
| `app/src-tauri/src/state.rs` | `StepView.reward/done`, `StepKey`, `done`, migração, regras de conclusão | 2, 4 |
| `app/src-tauri/src/full_guide.rs` | `reward`, `done` por passo, `hotkey_hint` | 2, 4, 6 |
| `pipeline/src/poe2route/validate.py` | `reward` nas regras 5, 6, 8, 9; `{buff:` proibido no texto | 2, 3 |
| `pipeline/src/poe2route/reward_migration.py` (novo) | migração reproduzível `buff` → `reward` | 3 |
| `data/route.json`, `pipeline/tests/fixtures/route_valid.json` | dados migrados | 3 |
| `app/src/types.ts`, `guide.ts`, `full-guide.ts`, `full.ts`, `styles.css`, `full.css` | recompensa, conclusão, atos, legendas | 2, 4, 5, 6 |
| `HANDOFF.md` | estado atual | 6 |

---

### Tarefa 1: F8 só abre com o jogo em foco

**Files:**
- Modify: `app/src-tauri/src/full_window.rs:15-24` (`ToggleAction`, `decide_toggle`), `:93-115` (`toggle_full_guide`), testes `:121-126`
- Modify: `app/src-tauri/src/core.rs:13-21` (`Effect`), `:120` (`on_action`), teste `:255-259`
- Modify: `app/src-tauri/src/lib.rs:111`

**Interfaces:**
- Produces: `Effect::ToggleFullGuide { can_show: bool }` (o `Effect` continua `Copy`); `can_show = self.game_active || !self.config.only_when_game_focused`.
- Produces: `fn decide_toggle(shown: bool, minimized: bool, can_show: bool) -> ToggleAction` com `enum ToggleAction { Hide, Show, Ignore }`; `pub fn toggle_full_guide(app: &AppHandle, can_show: bool)`.

- [ ] **Passo 1: Testes que falham**

Em `full_window.rs`, substituir `toggle_decision`:
```rust
#[test] fn toggle_decision() {
    // visível e não minimizada: oculta com qualquer foco
    assert_eq!(decide_toggle(true, false, true), ToggleAction::Hide);
    assert_eq!(decide_toggle(true, false, false), ToggleAction::Hide);
    // oculta ou minimizada: mostra só com o jogo ativo
    assert_eq!(decide_toggle(false, false, true), ToggleAction::Show);
    assert_eq!(decide_toggle(true, true, true), ToggleAction::Show);
    assert_eq!(decide_toggle(false, false, false), ToggleAction::Ignore);
    assert_eq!(decide_toggle(true, true, false), ToggleAction::Ignore);
}
```
Em `core.rs`, substituir `toggle_full_guide_action` por:
```rust
#[test] fn full_guide_toggle_carries_can_show() {
    let mut c = core();
    assert_eq!(c.on_action(HotkeyAction::ToggleFullGuide), vec![Effect::ToggleFullGuide { can_show: true }]);
    leave_game(&mut c);
    assert_eq!(c.on_action(HotkeyAction::ToggleFullGuide), vec![Effect::ToggleFullGuide { can_show: false }]);
    c.config.only_when_game_focused = false;
    assert_eq!(c.on_action(HotkeyAction::ToggleFullGuide), vec![Effect::ToggleFullGuide { can_show: true }]);
    assert!(c.visible); assert!(!c.edit_mode);
}
```

- [ ] **Passo 2: Rodar e ver falhar**

Run: `cargo test --manifest-path app/src-tauri/Cargo.toml toggle`
Expected: erro de compilação (`decide_toggle` com 3 argumentos, variante sem campo).

- [ ] **Passo 3: Implementar**

`decide_toggle` conforme a tabela; `on_action` monta o `can_show`; `run_effects` passa `can_show` a `toggle_full_guide`, que em `Ignore` só retorna (sem log de erro, sem tocar na janela). O handler do atalho não muda.

- [ ] **Passo 4: Rodar a suíte Rust**

Run: `cargo test --manifest-path app/src-tauri/Cargo.toml`
Expected: tudo PASS.

- [ ] **Passo 5: Commit**

```bash
git add app/src-tauri/src/full_window.rs app/src-tauri/src/core.rs app/src-tauri/src/lib.rs
git commit -m "fix: F8 só abre o guia completo com o jogo em foco (fechar vale de qualquer janela)"
```

---

### Tarefa 2: campo `reward` no contrato, validador, Rust e front (sem mexer nos dados)

O enum continua aceitando `buff` nesta tarefa (os dados ainda não migraram).

**Files:**
- Modify: `contract/route.schema.json` (`$defs.step.properties`), `contract/examples/route-full.json` (um passo ganha `reward`)
- Modify: `pipeline/src/poe2route/validate.py:117-160` e `:186-199`
- Test: `pipeline/tests/test_validate.py`
- Modify: `app/src-tauri/src/route.rs:48-55` + teste; `app/src-tauri/src/state.rs:46-51`, `:239`; `app/src-tauri/src/full_guide.rs:48` + teste
- Modify: `app/src/types.ts` (`Step`), `app/src/guide.ts`, `app/src/full-guide.ts`, `app/src/styles.css`
- Test: `app/src/guide.test.ts`, `app/src/full-guide.test.ts`

**Interfaces:**
- Produces (schema): `step.reward`: `{ "type": "string", "minLength": 1 }`, opcional.
- Produces (Rust): `Step.reward: Option<String>` com `#[serde(default)]`; `StepView { text, optional, reward: Option<String> }` (serializa `reward: null` quando ausente). Um único ponto de construção: `impl From<&Step> for StepView` em `state.rs`, usado por `Tracker::view` e `build_full_guide`.
- Produces (TS): `interface Step { text: string; optional: boolean; reward: string | null }`; função `appendReward(li: HTMLElement, reward: string | null): void` exportada de `guide.ts` e usada por `full-guide.ts`: anexa `<div class="recompensa">` com o texto `Recompensa: ` seguido de `renderMarkup(reward)`; não faz nada com `null`.
- Produces (validador): passo com `reward` → o `reward` passa pelas regras de marcação (5) e entra no detector de cópia (9); a regra 8 considera `{buff:` em `reward`; passo com `reward` nunca é tratado como `move`/`waypoint` nem como autoritativo (exige URL e ≥2 domínios).

- [ ] **Passo 1: Testes Python que falham** (em `test_validate.py`; o fixture ainda tem os passos `buff`)

```python
def test_reward_satisfies_reward_rule():
    r = set_step(valid, 0, 1, 0, text="Mate o chefe.", kind="boss",
                 reward="{buff:+10% resistência a frio}")
    assert not has_errors(run(r))

def test_invalid_markup_in_reward():
    r = set_step(valid, 0, 1, 0, reward="{xyz:a}")
    assert errors_with(run(r), "marcação inválida")

def test_unknown_area_in_reward():
    r = set_step(valid, 0, 1, 0, reward="{area:Lugar Nenhum}")
    assert errors_with(run(r), "Lugar Nenhum")

def test_reward_on_move_requires_url_and_two_domains():
    r = set_step(valid, 0, 0, 0, reward="{buff:x}")  # passo move só com repoe
    assert errors_with(run(r), "ao menos uma fonte com URL")

def test_empty_reward_is_schema_error():
    assert any("schema" in i.message for i in run(set_step(valid, 0, 1, 0, reward="")))
```
E em `test_contract.py` nada muda (o exemplo com `reward` precisa validar).

- [ ] **Passo 2: Rodar e ver falhar**

Run: `uv run --project pipeline --frozen pytest pipeline/tests/test_validate.py -q`
Expected: FAIL (schema rejeita `reward`: `additionalProperties`).

- [ ] **Passo 3: Implementar schema + validador**

Schema: adicionar `reward`. Em `route-full.json`, o passo de `G2_3` ganha `"reward": "{buff:+2 pontos de passiva do conjunto de armas}"`. Validador: para cada passo, montar a lista de textos a checar como `[text]` + `[reward]` se houver (mesmo `where`); `has_buff` passa a olhar `reward` (o texto ainda conta nesta tarefa); `is_move` e `authoritative` ficam falsos quando há `reward`. Mensagem da regra 8: `recompensa de {area} sem passo com {buff:...} ({reward})` (inalterada).

- [ ] **Passo 4: Rodar pytest e o validate**

Run: `uv run --project pipeline --frozen pytest pipeline/tests -q` → PASS
Run: `uv run --project pipeline --frozen poe2route validate --offline` → sem erros.

- [ ] **Passo 5: Testes Rust que falham**

`route.rs`:
```rust
#[test] fn step_reward_is_optional() {
    let full = parse_route(include_str!("../../../contract/examples/route-full.json")).unwrap();
    let v = full.visits().into_iter().find(|(_, v)| v.area_id == "G2_3").unwrap().1;
    assert_eq!(v.steps[0].reward.as_deref(), Some("{buff:+2 pontos de passiva do conjunto de armas}"));
    let min = parse_route(include_str!("../../../contract/examples/route-min.json")).unwrap();
    assert_eq!(min.visits()[0].1.steps[0].reward, None);
}
```
`full_guide.rs`: no `visit()` do teste, o passo 0 ganha `"reward": "{buff:+1}"`; em `json_shape_matches_front` acrescentar
`assert_eq!(v["steps"][0]["reward"], json!("{buff:+1}")); assert!(v["steps"][1]["reward"].is_null());`.
`state.rs`: `view_carries_reward` (mesmo ajuste no `visit()` do teste; `at(0,0).view(..).steps[0].reward == Some("{buff:+1}")`).

- [ ] **Passo 6: Rodar e ver falhar; implementar `Step.reward`, `StepView.reward` e `From<&Step>`; rodar `cargo test` até PASS**

Run: `cargo test --manifest-path app/src-tauri/Cargo.toml`

- [ ] **Passo 7: Testes do front que falham**

`guide.test.ts` (o `base.steps` ganha `reward: null` em todos; o passo 2 vira `{ text: 'Mate {boss:Beira}', optional: false, reward: '{buff:+10% frio} <b>x</b>' }`):
```ts
test('recompensa abaixo do texto, com marcação e sem HTML', () => {
  render();
  const r = lis()[2].querySelector('.recompensa')!;
  expect(r.textContent).toBe('Recompensa: +10% frio <b>x</b>');
  expect(r.querySelector('span.buff')!.textContent).toBe('+10% frio');
  expect(r.querySelector('b')).toBeNull();
  expect(lis()[0].querySelector('.recompensa')).toBeNull();
});
```
`full-guide.test.ts`: o passo `Mate {boss:Beira}` ganha `reward: '{buff:+30 de Spirit}'` (os outros `reward: null`); teste `recompensa no guia completo` espera `li[data-visit="1"][data-step="1"] .recompensa` com `Recompensa: +30 de Spirit`.

- [ ] **Passo 8: Implementar `appendReward` e o CSS**

`styles.css`: `.recompensa { font-size: 12px; color: var(--opcional); }` (o `span.buff` mantém a cor própria).

- [ ] **Passo 9: Rodar o front**

Run: `pnpm --dir app vitest run` e `pnpm --dir app build` → PASS.

- [ ] **Passo 10: Commit**

```bash
git add contract pipeline/src/poe2route/validate.py pipeline/tests/test_validate.py app/src-tauri/src app/src
git commit -m "feat: campo reward no passo (contrato, validador, núcleo e front)"
```

---

### Tarefa 3: migração dos dados `buff` → `reward`

**Files:**
- Create: `pipeline/src/poe2route/reward_migration.py`
- Create: `pipeline/tests/test_reward_migration.py`, `pipeline/tests/fixtures/buffs_before_reward.json` (gerado no passo 1)
- Modify: `data/route.json`, `pipeline/tests/fixtures/route_valid.json`, `pipeline/tests/test_validate.py` (`test_missing_reward_buff`, `test_ids_only_sources_without_url_is_error`)
- Modify: `contract/route.schema.json` (tira `buff` do enum), `pipeline/src/poe2route/validate.py` (nova regra)

**Interfaces:**
- Consumes: schema/validador com `reward` (Tarefa 2); `areas.dump_json` (formato atual do `route.json`); `markup.tagged`.
- Produces (`reward_migration.py`):
  - `def reward_text(buff_text: str) -> str` — tira o `.` final; prefixo `"Ganhe "` → `""`; prefixo `"Escolha uma recompensa permanente: "` → `"à escolha, permanente: "`; o resto fica igual.
  - `OWN_STEP: dict[str, tuple[str, str]]` — área → (texto do passo próprio, reward), para buff cujo hospedeiro é `move`/`waypoint`:
    - `"G3_16"`: `("No altar, sacrifique o Sacrificial Heart (obtido matando inimigos).", "{buff:+2 pontos de passiva de Weapon Set} (permanente)")`
    - `"G4_5_1"`: `("Na Chapel, reze à Goddess of Justice.", "à escolha: {buff:+30% de recuperação de vida por flasks ou +30% de recuperação de mana por flasks} (permanente, dá para trocar)")`
  - `def migrate(route: dict) -> dict` — cópia profunda; em cada visita, cada passo `kind == "buff"` é fundido no último passo mantido antes dele (o hospedeiro): `reward = reward_text(texto)` (com `"; "` se já houver reward), `sources` = união em ordem (hospedeiro primeiro, sem repetir), `optional` do hospedeiro inalterado; chave `reward` inserida logo depois de `text`. Buff como primeiro passo → funde no próximo passo não-buff. Hospedeiro `move`/`waypoint` → o próprio passo buff vira `kind: "quest"` com texto e reward de `OWN_STEP[areaId]`; área ausente de `OWN_STEP` → `ValueError` com a área (decisão explícita obrigatória).
  - `def buff_markups(route: dict) -> list[dict]` — `[{ "act": n, "areaId": id, "buff": "{buff:...}" }]` de todo `{buff:…}` em `text` **ou** `reward` de passos.
  - `python -m poe2route.reward_migration (--dump-buffs | --write) <route.json>`: `--dump-buffs` imprime `buff_markups` em JSON; `--write` grava `migrate(...)` com `dump_json` e imprime `passos: A -> B (fundidos: F, próprios: P)`.
- Produces (validador): passo com `{buff:` em `text` → erro `"marcação {buff:} no texto do passo; use o campo reward"`; a regra 8 passa a olhar só `reward`.

- [ ] **Passo 1: Gerar a referência ANTES de migrar** (escrever primeiro só `buff_markups` e o `__main__`)

Run: `uv run --project pipeline --frozen python -m poe2route.reward_migration --dump-buffs data/route.json > pipeline/tests/fixtures/buffs_before_reward.json`
Expected: lista com 20 entradas (uma por passo `buff`; bate com `grep -o '{buff:' data/route.json | wc -l` = 20, já que nenhuma dica tem `{buff:` hoje).

- [ ] **Passo 2: Testes que falham** (`test_reward_migration.py`, com rotas mínimas inline)

```python
def test_reward_text():
    assert reward_text("Ganhe {buff:+30 de Spirit} (permanente).") == "{buff:+30 de Spirit} (permanente)"
    assert reward_text("Escolha uma recompensa permanente: {buff:a ou b}.") == "à escolha, permanente: {buff:a ou b}"

def test_buff_merges_into_previous_with_sources_union():
    # visita: boss(srcs [u1]) + buff(srcs [u1,u2]) + move
    out = migrate(route_with([boss, buff, move]))
    steps = out["acts"][0]["zones"][0]["steps"]
    assert [s["kind"] for s in steps] == ["boss", "move"]
    assert steps[0]["reward"] == "{buff:x} (permanente)" and steps[0]["sources"] == ["u1", "u2"]
    assert list(steps[0]).index("reward") == 1

def test_two_buffs_join_with_semicolon():  # caso G4_4_2
    steps = migrate(route_with([boss, buff_a, buff_b]))["acts"][0]["zones"][0]["steps"]
    assert steps[0]["reward"] == "{buff:a}; {buff:b}"

def test_first_step_buff_merges_into_next(): ...
def test_waypoint_host_becomes_own_quest_step():  # area G3_16
    steps = migrate(route_with([waypoint, buff], area="G3_16"))["acts"][0]["zones"][0]["steps"]
    assert [s["kind"] for s in steps] == ["waypoint", "quest"]
    assert (steps[1]["text"], steps[1]["reward"]) == OWN_STEP["G3_16"]

def test_waypoint_host_without_decision_raises():
    with pytest.raises(ValueError, match="G9_9"):
        migrate(route_with([waypoint, buff], area="G9_9"))

def test_migrate_is_idempotent_and_pure():
    r = route_with([boss, buff]); before = copy.deepcopy(r)
    assert migrate(migrate(r)) == migrate(r) and r == before
```
Testes sobre o `data/route.json` real (falham até migrar):
```python
def test_every_old_buff_is_in_a_reward():
    route = json.loads((paths.repo_root() / "data/route.json").read_text(encoding="utf-8"))
    rewards = {(a["act"], v["areaId"], m) for a in route["acts"] for v in a["zones"]
               for s in v["steps"] for m in ("{buff:" + x + "}" for x in tagged(s.get("reward", ""), "buff"))}
    for b in load("buffs_before_reward.json"):
        assert (b["act"], b["areaId"], b["buff"]) in rewards, b

def test_no_buff_kind_or_buff_in_step_text():
    # nenhum passo kind "buff"; nenhum text de passo com "{buff:"
```
E em `test_validate.py`:
```python
def test_buff_markup_in_step_text_is_error():
    assert errors_with(run(set_text(valid, 0, 1, 1, "Pegue {buff:x}.")), "use o campo reward")

def test_buff_kind_is_schema_error():
    assert any("schema" in i.message for i in run(set_step(valid, 0, 1, 0, kind="buff")))
```

- [ ] **Passo 3: Rodar e ver falhar**

Run: `uv run --project pipeline --frozen pytest pipeline/tests -q`
Expected: FAIL nos testes novos.

- [ ] **Passo 4: Implementar `reward_text`, `OWN_STEP`, `migrate`; rodar `test_reward_migration.py` (só os inline) até PASS**

- [ ] **Passo 5: Migrar os dados**

Run: `uv run --project pipeline --frozen python -m poe2route.reward_migration --write data/route.json`
Expected: `passos: 282 -> 264 (fundidos: 18, próprios: 2)`. Conferir no diff: G4_4_2 (`Mate {boss:Yama The White}.` com dois rewards unidos por `"; "`), G3_16 e G4_5_1 com passo `quest` próprio, nenhum outro passo mudou de texto.

- [ ] **Passo 6: Fixture do validador e regra nova**

`route_valid.json` (editar à mão, mesma semântica):
- G1_1 passo 2 → `{"text": "Fale com o NPC em {area:The Riverbank}.", "reward": "{buff:recompensa inventada}", "kind": "quest", ...mesmas sources}`
- G1_2 passo 1 → `{"text": "Mate o chefe.", "reward": "{buff:+10% resistência a frio}", "kind": "boss", ...}`
- G2_3 passo 2 → `{"text": "Abra o portão em {area:The Halani Gates}.", "reward": "{buff:+2 pontos de passiva do conjunto de armas}", "kind": "quest", ...}`

`test_missing_reward_buff` passa a usar `drop(valid, "acts.0.zones.1.steps.0.reward")`; `test_ids_only_sources_without_url_is_error` usa `kind="boss"`. Schema: tirar `"buff"` do enum. Validador: erro de `{buff:` em `text` de passo; `has_buff` só por `reward`.

- [ ] **Passo 7: Rodar tudo**

Run: `uv run --project pipeline --frozen pytest pipeline/tests -q` → PASS
Run: `uv run --project pipeline --frozen poe2route validate --offline` → sem erros
Run (com rede): `uv run --project pipeline --frozen poe2route validate` → sem erros; únicos avisos esperados: Atos 5 e 6 sem tabela de recompensas na wiki. Sem rede, registrar no relatório que só o offline rodou.
Run: `cargo test --manifest-path app/src-tauri/Cargo.toml` → PASS (`embedded_data_is_consistent` lê o `route.json` novo).

- [ ] **Passo 8: Commit**

```bash
git add pipeline/src/poe2route pipeline/tests contract data/route.json
git commit -m "feat: recompensas viram campo reward do passo da luta (migração dos 6 atos)"
```

---

### Tarefa 4: núcleo da conclusão por passo

**Files:**
- Modify: `app/src-tauri/src/state.rs` (tipos, `Tracker::new`, `apply`, `step_next`, `step_prev`, remove `set_cursor`, `view`, testes)
- Modify: `app/src-tauri/src/full_guide.rs` (`build_full_guide` + testes)
- Modify: `app/src-tauri/src/core.rs:186-194` + testes `:261-272`
- Modify: `app/src-tauri/src/lib.rs:231-236`, `:326-329` (`toggle_step` no lugar de `goto_step`)
- Modify: `app/src/full.ts:28-31` (só troca o `invoke`: `invoke('toggle_step', { visit, step, range: false })`)

**Interfaces:**
- Consumes: `StepView` com `reward` e `From<&Step>` (Tarefa 2).
- Produces (`state.rs`):
  - `#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)] pub struct StepKey { pub area_id: String, pub occurrence: usize, pub step: usize }` com `pub fn encode(&self) -> String` (`"G1_2#1:0"` = `{area_id}#{occurrence}:{step}`) e `pub fn decode(s: &str) -> Option<StepKey>` (`rsplit_once('#')`, depois `split_once(':')`, ambos `usize`).
  - `CharProgress.done: Option<BTreeSet<StepKey>>` serializado como lista de strings (`null` quando `None`), via módulo `serde(with = ...)`; na leitura, string inválida é descartada (não corrompe o arquivo). `None` = progresso antigo, a migrar.
  - `pub fn step_keys(visits: &[(u8, &Visit)]) -> Vec<Vec<StepKey>>` (índice `[visita][passo]`, ocorrência como em `anchor_at`).
  - `StepView.done: bool`.
  - `Tracker::done(&self) -> &BTreeSet<StepKey>` (vazio quando `None`).
  - `Tracker::toggle_step(&mut self, visit: usize, step: usize, range: bool, route: &Route) -> Result<bool, String>`; erro `"passo fora da rota: visita {visit}, passo {step}"`.
  - Invariante após toda mutação e no `new`: `cursor` = primeiro passo pendente a partir de `(cursor.visit, 0)` em ordem global; sem pendente dali até o fim → último passo da rota. Nunca diminui `cursor.visit`. Âncora atualizada pelo `move_cursor` existente.
- Produces (`full_guide.rs`): `pub fn build_full_guide(route: &Route, areas: &Areas, cursor: Cursor, character: Option<String>, done: &BTreeSet<StepKey>) -> FullGuide`; `FullGuide.cursor` = cursor normalizado (o passo atual).
- Produces (`core.rs`): `pub fn toggle_step(&mut self, visit: usize, step: usize, range: bool) -> Result<Vec<Effect>, String>` (`Ok(changed(true))` ao alternar). `goto_step` e `Tracker::set_cursor` são removidos.
- Produces (`lib.rs`): `#[tauri::command] fn toggle_step(app: AppHandle, visit: usize, step: usize, range: bool) -> Result<(), String>`; JS: `invoke('toggle_step', { visit, step, range })`.

Regras (da spec, §4):
- Migração no `Tracker::new` (depois de `reanchor`/`clamp`), por personagem com `done == None`: todos os passos antes de `cursor` em ordem global entram em `done`. Não emite `SaveProgress`.
- `apply` com visita `i > cursor.visit`: marca concluídos todos os passos das visitas `cursor.visit..i`, move para `(i, 0)` e normaliza. Desmarcações antes de `cursor.visit` ficam como estão.
- `step_next`: se o passo atual está pendente, conclui-o e normaliza (no último passo da visita, o overlay vai para a próxima visita com pendência — é o "Alt+↓ avança" da spec); com a rota toda concluída, `false`.
- `step_prev`: se o passo atual está concluído (rota toda concluída), desmarca-o; senão, com `cursor.step > 0`, desmarca `(cursor.visit, cursor.step - 1)`; no passo 0, `false`.
- `toggle_step` sem `range`: inverte só o passo. Com `range`: `novo = !done(visit, step)` aplicado ao passo e a todos os anteriores em ordem global. Depois normaliza; se `cursor.visit` mudou, limpa `off_route` e `area_level` (como o `set_cursor` fazia).

- [ ] **Passo 1: Testes que falham** (`state.rs`, fixture atual: G1_1(3), G1_2(2), G1_3(1), G1_2(2); helper `k(area, occ, step) -> StepKey` e `done_of(&t) -> Vec<String>` com `encode`)

```rust
#[test] fn step_key_roundtrip() {
    let key = StepKey { area_id: "G1_2".into(), occurrence: 1, step: 0 };
    assert_eq!(key.encode(), "G1_2#1:0");
    assert_eq!(StepKey::decode("G1_2#1:0"), Some(key));
    assert_eq!(StepKey::decode("lixo"), None); assert_eq!(StepKey::decode("A#x:1"), None);
}
#[test] fn old_progress_migrates_done_before_cursor() {
    let (r, _) = fixture(); let t = at(1, 1, &r);
    assert_eq!(t.cursor(), c(1, 1));
    assert_eq!(done_of(&t), ["G1_1#0:0", "G1_1#0:1", "G1_1#0:2", "G1_2#0:0"]);
}
#[test] fn saved_empty_done_is_not_remigrated() {
    let (r, _) = fixture();
    let ch: CharProgress = serde_json::from_str(r#"{"cursor":{"visit":1,"step":1},"done":[]}"#).unwrap();
    let mut p = Progress::default(); p.characters.insert(String::new(), ch);
    let t = Tracker::new(p, &r);
    assert!(t.done().is_empty()); assert_eq!(t.cursor(), c(1, 0));
}
#[test] fn done_json_is_string_list_and_skips_invalid() {
    let ch: CharProgress = serde_json::from_str(r#"{"done":["G1_1#0:0","lixo"]}"#).unwrap();
    assert_eq!(ch.done.as_ref().unwrap().len(), 1);
    assert!(serde_json::to_string(&ch).unwrap().contains(r#""done":["G1_1#0:0"]"#));
}
#[test] fn step_next_marks_current() { /* at(0,0) → true, cursor (0,1), done == ["G1_1#0:0"] */ }
#[test] fn step_next_on_last_step_goes_to_next_visit() { /* at(0,2) → true, cursor (1,0) */ }
#[test] fn step_prev_unmarks_previous_in_visit() { /* at(1,1) → true, cursor (1,0), !done G1_2#0:0; de novo → false */ }
#[test] fn apply_marks_skipped_steps_done() { /* at(0,1); apply G1_3 → cursor (2,0); done = 5 chaves de G1_1 e G1_2#0 */ }
#[test] fn apply_keeps_unmarks_before_old_cursor() { /* at(2,0); toggle(0,0,false); apply G1_2 → cursor (3,0); G1_1#0:0 continua pendente */ }
#[test] fn toggle_ahead_marks_without_moving_current() { /* at(0,0); toggle(2,0,false) → cursor (0,0); done contém G1_3#0:0; view.steps[0].done false */ }
#[test] fn completing_current_visit_by_click_advances() { /* at(1,0); toggle(1,1,true) → cursor (2,0) */ }
#[test] fn range_unmark_keeps_visit() {
    let (r, _) = fixture(); let mut t = at(3, 0, &r);
    assert_eq!(t.toggle_step(3, 0, true, &r), Ok(true)); assert_eq!(t.cursor(), c(3, 1));
    assert_eq!(t.toggle_step(3, 0, true, &r), Ok(true));   // estava concluído → desmarca tudo até ele
    assert_eq!(t.cursor(), c(3, 0)); assert!(t.done().is_empty());
}
#[test] fn unmark_before_cursor_is_visual_only() { /* at(2,0); toggle(0,1,false) → cursor (2,0) */ }
#[test] fn log_still_searches_forward_after_unmark() { /* at(3,0); toggle(1,0,true) (desmarca até G1_2#0:0); apply G1_2 → cursor.visit == 3 */ }
#[test] fn all_done_points_to_last_step() { /* at(0,0); toggle(3,1,true) → cursor (3,1); step_next false; step_prev true e (3,1) pendente */ }
#[test] fn toggle_out_of_range_is_error() { /* at(1,1): toggle(4,0) == Err("passo fora da rota: visita 4, passo 0"); toggle(2,1) Err; cursor (1,1) */ }
#[test] fn toggle_to_other_visit_clears_off_route_and_area_level() { /* at(0,0); apply area_ev_lvl(7,"Abyss_Hub") (fora da rota); toggle(0,2,true) → cursor (1,0); view: off_route None e area_level None */ }
#[test] fn toggle_same_visit_keeps_area_level() { /* at(0,0); apply area_ev_lvl(3,"G1_1"); toggle(0,0,false) → cursor (0,1); area_level Some(3) */ }
#[test] fn view_marks_done_steps() { /* at(1,0); toggle(1,1,false) → view.step_index 0; steps[1].done true; steps[0].done false */ }
#[test] fn first_character_adopts_anonymous_done() { /* at(1,0); lvl("A",2) → characters["A"].done contém G1_1#0:2 */ }
```
Ajustar os existentes: `steps_clamp` (terceiro `step_next` agora é `true` e vai a `(1,0)`); `step_and_set_cursor_record_anchor_for_old_progress` passa a usar `toggle_step(1,1,true)` (âncora `G1_2#0` → depois de concluir G1_2#0 inteira, âncora `G1_3#0`); remover os `set_cursor_*` e `log_moves_forward_from_cursor_set_back` (cobertos pelos novos); `empty_route_does_not_panic` também chama `toggle_step(0,0,false)` e espera `Err`.

`full_guide.rs`:
```rust
#[test] fn steps_carry_done_by_key() {
    let (r, a) = fixture();
    let done = [StepKey { area_id: "G1_1".into(), occurrence: 0, step: 1 }].into_iter().collect();
    let g = build_full_guide(&r, &a, Cursor::default(), None, &done);
    assert_eq!(g.acts[0].visits[0].steps.iter().map(|s| s.done).collect::<Vec<_>>(), [false, true, false]);
}
#[test] fn range_crosses_acts() {
    // Tracker::new com o fixture de 2 atos (G1_1(3), G1_2(1) | G2_9(1)), cursor (0,0); toggle_step(2,0,true) → todos os 5 passos done, cursor (2,0)
}
```
`json_shape_matches_front`: `v["steps"][0]["done"].is_boolean()`.

`core.rs` (substitui os `goto_step_*`):
```rust
#[test] fn toggle_step_marks_and_saves() {
    let mut c = core();
    assert_eq!(c.toggle_step(2, 0, true), Ok(vec![Effect::EmitView, Effect::SaveProgress]));
    assert_eq!(c.view().zone_name, "Mud Burrow");
    assert_eq!(c.full_guide().cursor, Cursor { visit: 2, step: 1 });
}
#[test] fn toggle_step_invalid_is_error_without_effects() {
    let mut c = core(); assert!(c.toggle_step(5, 0, false).is_err()); assert!(c.toggle_step(0, 9, true).is_err());
    assert_eq!(c.tracker.cursor(), Cursor { visit: 0, step: 0 });
}
```

- [ ] **Passo 2: Rodar e ver falhar**

Run: `cargo test --manifest-path app/src-tauri/Cargo.toml`
Expected: erro de compilação (`StepKey`, `toggle_step`, `done`).

- [ ] **Passo 3: Implementar `StepKey` + serde de `done` + `step_keys`; rodar os testes de chave/JSON**

- [ ] **Passo 4: Implementar a normalização, a migração no `new`, `apply`, `step_next`, `step_prev`, `toggle_step`, `view`; remover `set_cursor`**

Normalização como função livre sobre `&mut CharProgress` (o `new` a aplica a todos os personagens). Cada `step_keys` é calculado uma vez por chamada pública (não chamar `anchor_at` por passo).

- [ ] **Passo 5: `build_full_guide` com `done`, `AppCore::toggle_step`, comando `toggle_step` no `lib.rs`, `full.ts` invocando `toggle_step` com `range: false`**

- [ ] **Passo 6: Rodar tudo**

Run: `cargo test --manifest-path app/src-tauri/Cargo.toml` → PASS
Run: `pnpm --dir app vitest run` e `pnpm --dir app build` → PASS

- [ ] **Passo 7: Commit**

```bash
git add app/src-tauri/src app/src/full.ts
git commit -m "feat: conclusão por passo (done por zona/ocorrência/passo, toggle_step, migração do progresso)"
```

---

### Tarefa 5: front do guia completo (atos colapsáveis, clique/Shift+clique, `done` no overlay)

**Files:**
- Modify: `app/src/types.ts` (`Step.done`), `app/src/guide.ts`, `app/src/full-guide.ts`, `app/src/full.ts`, `app/src/full.css`
- Test: `app/src/guide.test.ts`, `app/src/full-guide.test.ts`

**Interfaces:**
- Consumes: `StepView.done`, `FullGuide.cursor` = passo atual, comando `toggle_step` (Tarefa 4).
- Produces:
  - `interface Step { text: string; optional: boolean; reward: string | null; done: boolean }`.
  - `export interface FullGuideHandlers { onToggle(visit: number, step: number, range: boolean): void }`
  - `export function renderFullGuide(root: HTMLElement, guide: FullGuide, handlers: FullGuideHandlers, openActs: Map<number, boolean>): void` — `openActs` vive em `full.ts` (`new Map()` uma vez) e só muda por ação do leitor.
- Classes do passo (overlay e guia completo): `step.done` → `feito`; senão, é o atual (`visit === cursor.visit && i === cursor.step`; no overlay `i === stepIndex`) → `atual`; senão opcional → `opc`. No caso "rota toda concluída" o atual também está `done` e fica `feito`.
- Visita: classe `feita` quando todos os passos estão `done`; `atual` quando `index === cursor.visit`; `open` padrão como hoje (`index >= cursor.visit`).
- Ato: `<details class="ato-sec" data-act="N"><summary>Ato N</summary>…</details>`; `open = openActs.get(N) ?? (ato contém a visita cursor.visit)`. Escolha do leitor gravada no `click` do `summary` (`openActs.set(N, !det.open)`), não no evento `toggle`.
- Clique no `li`: `handlers.onToggle(visit.index, i, e.shiftKey)`. `li[data-step] { user-select: none; }` para o Shift+clique não selecionar texto.
- Texto do aviso: `Clique alterna um passo; Shift+clique alterna este e os anteriores.`

- [ ] **Passo 1: Testes que falham**

`full-guide.test.ts` (o `base` ganha `done`; visita 0 com os dois passos `done: true`, visita 1 com o passo 0 `done: true`, o resto `false`; `cursor: { visit: 1, step: 1 }`; `render` passa `{ onToggle }` e um `openActs` novo por teste):
```ts
test('classes vêm de done e do passo atual', () => {
  render();
  expect(cls(0)).toEqual(['feito', 'feito']);
  expect(cls(1)).toEqual(['feito', 'atual', 'opc']);
  expect(cls(2)).toEqual(['']);
});
test('passo concluído à frente aparece feito sem virar atual', () => {
  // visita 2 passo 0 done: true → cls(2) == ['feito'] e cls(1)[1] == 'atual'
});
test('clique alterna só o passo; shift+clique manda range', () => {
  const onToggle = vi.fn(); render({}, onToggle);
  li(1, 1).dispatchEvent(new MouseEvent('click', { bubbles: true }));
  li(2, 0).dispatchEvent(new MouseEvent('click', { bubbles: true, shiftKey: true }));
  expect(onToggle.mock.calls).toEqual([[1, 1, false], [2, 0, true]]); // 2 = índice global, no ato 2
});
test('ato do passo atual aberto, os outros recolhidos', () => {
  render();
  expect(acts().map((d) => [d.dataset.act, d.open])).toEqual([['1', true], ['2', false]]);
  expect(acts()[0].querySelector(':scope > summary')!.textContent).toBe('Ato 1');
});
test('ato recolhido pelo leitor continua recolhido após re-render', () => {
  const openActs = new Map<number, boolean>();
  render({}, undefined, openActs);
  acts()[0].querySelector('summary')!.click();
  render({}, undefined, openActs);
  expect(acts()[0].open).toBe(false);
  render({ cursor: { visit: 2, step: 0 } }, undefined, openActs);  // atual mudou de ato
  expect(acts().map((d) => d.open)).toEqual([false, true]);
});
test('rota toda concluída: último ato aberto', () => { /* todos done, cursor no último passo → acts()[1].open */ });
test('aviso de clique', () => {
  render();
  expect(root.querySelector('.dica-clique')!.textContent).toBe('Clique alterna um passo; Shift+clique alterna este e os anteriores.');
});
```
Ajustar: `atos, nome e nível` (seletor `details.ato-sec > summary`), `re-render não duplica o clique`, `clique no texto colorido` (espera `(1, 1, false)`), os demais usam a assinatura nova.

`guide.test.ts` (o `base.steps` ganha `done`: passos 0 e 1 `true`, o resto `false`; `stepIndex: 2`):
```ts
test('classes dos passos vêm de done', () => {
  render(); expect(lis().map((l) => l.className)).toEqual(['feito', 'feito', 'atual', 'opc', '']);
  render({ steps: base.steps.map((s, i) => ({ ...s, done: i === 4 })), stepIndex: 0 });
  expect(lis().map((l) => l.className)).toEqual(['atual', '', '', 'opc', 'feito']);
});
```

- [ ] **Passo 2: Rodar e ver falhar**

Run: `pnpm --dir app vitest run`
Expected: FAIL nos testes novos/ajustados.

- [ ] **Passo 3: Implementar `types.ts`, `guide.ts`, `full-guide.ts`, `full.ts` (`openActs` e `onToggle` → `invoke('toggle_step', { visit, step, range })`), `full.css` (`details.ato-sec > summary` com o estilo do antigo `h2`; `user-select: none`)**

- [ ] **Passo 4: Rodar**

Run: `pnpm --dir app vitest run` e `pnpm --dir app build` → PASS.

- [ ] **Passo 5: Commit**

```bash
git add app/src
git commit -m "feat: guia completo com atos recolhíveis e clique/Shift+clique para concluir passos"
```

---

### Tarefa 6: legendas fixas na base + HANDOFF

**Files:**
- Modify: `app/src-tauri/src/core.rs:196-204` (`hotkey_hint` do overlay) e `:186-188` (`full_guide`), teste `hotkey_hint_in_view`
- Modify: `app/src-tauri/src/full_guide.rs` (`FullGuide.hotkey_hint`)
- Modify: `app/src/types.ts`, `app/src/guide.ts` (ordem: `aviso` antes de `rodape`), `app/src/full-guide.ts`, `app/src/styles.css`, `app/src/full.css`
- Create: `app/src/layout.test.ts`
- Test: `app/src/guide.test.ts`, `app/src/full-guide.test.ts`
- Modify: `HANDOFF.md`

**Interfaces:**
- Produces (Rust): `FullGuide.hotkey_hint: String` (`hotkeyHint` no JSON), preenchido em `AppCore::full_guide()` (o `build_full_guide` deixa `String::new()`, como o `Tracker::view` faz com o overlay): `format!("{} fecha · Clique conclui o passo · Shift+clique conclui até aqui", hotkey_label(&h.full_guide))`.
- Overlay: `"{step_next} avança · {step_prev} volta · {edit_mode} edição · {full_guide} guia completo"` → padrão `"Alt+↓ avança · Alt+↑ volta · F9 edição · F8 guia completo"`.
- Front: `renderGuide` termina com `.rodape` como último nó (o `.aviso` vem antes); `renderFullGuide` acrescenta `div.rodape` com `guide.hotkeyHint` como último filho, inclusive no caminho "A rota ainda não tem atos."
- CSS: `.guia { display: flex; flex-direction: column; }`; `.guia > .rodape { position: sticky; bottom: 0; margin-top: auto; background: rgba(0,0,0,var(--op)); flex-wrap: wrap; gap: 4px 12px; }`; em `full.css`, `.completo > .rodape { background: #141414; }`. O `root` continua sendo o contêiner rolável (re-render preserva o `scrollTop`); por isso sticky e não um wrapper novo.

- [ ] **Passo 1: Testes que falham**

Rust: `hotkey_hint_in_view` espera `"Alt+↓ avança · Alt+↑ volta · F9 edição · F8 guia completo"`; novo `full_guide_hint_uses_config_key` (padrão: `"F8 fecha · Clique conclui o passo · Shift+clique conclui até aqui"`; com `c.config.hotkeys.full_guide = "F7".into()` começa com `"F7 fecha"`).
TS:
```ts
// guide.test.ts
test('rodapé é o último nó, depois do aviso', () => {
  render({ notice: 'x' });
  expect(root.lastElementChild!.className).toBe('rodape');
  expect(root.querySelector('.aviso')!.nextElementSibling!.className).toBe('rodape');
});
// full-guide.test.ts (base ganha hotkeyHint: 'F8 fecha · Clique conclui o passo · Shift+clique conclui até aqui')
test('legenda fixa no fim, também sem atos', () => {
  render(); expect(root.lastElementChild!.className).toBe('rodape');
  expect(root.lastElementChild!.textContent).toBe('F8 fecha · Clique conclui o passo · Shift+clique conclui até aqui');
  render({ acts: [] }); expect(root.lastElementChild!.className).toBe('rodape');
});
// layout.test.ts (ambiente node; readFileSync(new URL('./styles.css', import.meta.url), 'utf8'))
test('rodapé preso à base nas duas janelas', () => {
  // styles.css contém a regra `.guia > .rodape` com `position: sticky`, `bottom: 0` e `margin-top: auto`, e `.guia` com `flex-direction: column`;
  // full.css contém `.completo > .rodape` com background `#141414`.
});
```

- [ ] **Passo 2: Rodar e ver falhar** — `cargo test --manifest-path app/src-tauri/Cargo.toml hint` e `pnpm --dir app vitest run` → FAIL.

- [ ] **Passo 3: Implementar Rust, front e CSS; rodar as quatro verificações das Global Constraints → PASS**

- [ ] **Passo 4: Atualizar `HANDOFF.md`** (no máximo uma tela; sobrescrever o que ficou velho): substituir o item "Guia completo" pelo estado novo em 3–4 linhas (F8 só abre com o jogo; atos recolhíveis; `reward`; conclusão por passo com `done` em `progress.json`, cursor só avança; legendas na base) e acrescentar aos próximos passos: "Bruno testa no jogo: F8 com outro app em foco, Shift+clique entre atos, progresso antigo abrindo no mesmo passo, legenda na base com poucos passos". Atualizar a contagem de testes.

- [ ] **Passo 5: Commit**

```bash
git add app/src-tauri/src app/src HANDOFF.md
git commit -m "feat: legendas de atalho fixas na base do overlay e do guia completo; HANDOFF"
```

---

## Autorrevisão

1. **Cobertura da spec:** §1 F8 → T1 (inclusive `only_when_game_focused = false`). §2 atos → T5. §3 schema/Rust/dados/pipeline → T2 (campo e regras) + T3 (migração, enum, `{buff:` fora do texto, G3_16/G4_5_1/G4_4_2, sources somadas, contagem 282→264). §4 modelo, passo atual, `apply`, `step_next/prev`, `toggle_step`, `StepView.done`, migração do progresso, visual → T4 + T5. §5 legendas → T6. Fatos do pipeline: conferido, não citam passos `buff` (nada a fazer). Leitura do `progress.json` novo por versão antiga: campo extra ignorado (sem `deny_unknown_fields`), sem tarefa.
2. **Passos:** cada passo de código tem assinatura e valores; corpos só onde a regra não é óbvia (tabela do F8, regras do §4 listadas na T4).
3. **Tipos:** `Effect::ToggleFullGuide { can_show }` (T1); `StepView { text, optional, reward, done }` (T2/T4); `StepKey`, `Tracker::toggle_step`, `Tracker::done`, `build_full_guide(.., done)` (T4) usados em T4–T6; `renderFullGuide(root, guide, handlers, openActs)` (T5) usado em T6; `FullGuide.hotkey_hint` (T6).
4. **Review Focus:** os 5 itens têm teste na tarefa dona (T4, T4, T4+T5, T3, T1) e o extra do `toggle` na T5.
5. **Proporção:** código só em testes e tabelas de decisão; implementação descrita por assinatura.

**Suposições minhas (fora da spec, para o Bruno conferir):**
- Alt+↓ no último passo da visita conclui-o e leva o overlay à próxima visita com pendência (a spec lista o Alt+↓ entre os que avançam `cursor.visit`; antes ele não fazia nada).
- Rota toda concluída: o "último passo" aparece como `feito` (não `atual`), e Alt+↑ o desmarca.
- Textos de `reward`: `Ganhe ` some; `Escolha uma recompensa permanente: ` vira `à escolha, permanente: `; textos dos passos próprios de G3_16 e G4_5_1 conforme `OWN_STEP`.
