# Data loader (Fase 4) — Plano de implementação

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** o app passa a usar `route.json`/`areas.json` baixados do GitHub (cache em `~/.cache/poe2-overlay/data/`), com a rota nova valendo só na próxima abertura e o progresso remapeado por zona.

**Architecture:** três camadas. (1) Núcleo puro: `state.rs` ganha `Anchor` e reancora o progresso em `Tracker::new`; `data.rs` (novo, sem rede e sem Tauri) escolhe cache ou embutida, valida o par e lê/grava o cache e o `meta.json`. (2) `data_loader.rs` (novo, sem Tauri): download bloqueante com `ureq`, ETag, limite e validação antes de gravar. (3) `lib.rs`: `setup` chama `load_data` no lugar de `load_embedded` e dispara uma thread de fundo que baixa e, se houver rota nova, empurra o aviso para o `notice`.

**Tech Stack:** Rust (edition 2024), Tauri 2, serde/serde_json, toml, `ureq` 3 (features padrão: `rustls` + `gzip`); Python 3 + pytest (via `uv`) para `scripts/update_guides.py`.

**Spec:** `docs/superpowers/specs/2026-12-19-data-loader-design.md` (aprovada pelo Bruno).

## Global Constraints

- Nunca bloquear dentro de handler de atalho nem segurar o lock do núcleo (`lock_core`) durante rede ou disco; o download roda numa `std::thread` própria, depois do `setup`.
- Núcleo sem Tauri: `state.rs`, `data.rs` e `data_loader.rs` não importam `tauri`.
- URL padrão: `https://raw.githubusercontent.com/gi2k15/poe2-overlay/main/data` + `/route.json` e `/areas.json`.
- Timeout de 10 s por arquivo; limite de 5 MB (`5 * 1024 * 1024` bytes) por arquivo; download só na abertura (não periódico).
- Cache em `$XDG_CACHE_HOME|~/.cache` + `poe2-overlay/data/`: `route.json`, `areas.json`, `meta.json`; escrita atômica (`storage::write_atomic`) na ordem areas, route, meta.
- `auto_update_data = false` ignora também o cache (só a embutida) e não baixa nada.
- `meta.embeddedHash` diferente do atual: cache ignorado ao abrir e **sem** `If-None-Match` no download.
- Desempate no remapeamento: ocorrência anterior.
- Aviso exato: `Rota atualizada (versão do jogo X); reinicie para aplicar` (X = `gameVersion` da rota baixada).
- Textos para o usuário em português do Brasil; dados exibidos sempre por `textContent` (sem mudança no front).
- Comandos de teste (como no CI): `cargo test --manifest-path app/src-tauri/Cargo.toml`, `pnpm --dir app vitest run`, `uv run --project pipeline --frozen pytest pipeline/tests -q`.
- `rustfmt` não está instalado: não rodar `cargo fmt`; seguir o estilo do arquivo.
- Commits em português no padrão do projeto (`feat:`, `fix:`, `docs:`); subagentes commitam, mas não fazem fetch, pull nem push.

## Review Focus

1. **Rede lenta ou servidor mudo na abertura:** o guia abre na hora com cache/embutida e o download desiste em 10 s sem travar nada. Teste: `silent_server_times_out` (Tarefa 3).
2. **Resposta 200 que não é a rota** (JSON truncado, página HTML de portal cativo, corpo > 5 MB, 500): rejeitada, cache anterior intacto byte a byte. Testes: `truncated_body_keeps_cache`, `oversized_body_is_rejected`, `server_error_is_rejected` (Tarefa 3).
3. **Rota nova sem a zona do cursor** (todas as ocorrências removidas) ou vazia: sem panic, cursor válido pelo `clamp`. Testes: `zone_removed_falls_back_to_clamp`, `empty_route_with_anchor_does_not_panic` (Tarefa 1).
4. **Cache de outra build** (binário atualizado) com servidor que responderia `304`: cache ignorado ao abrir, download sem `If-None-Match`, cache regravado com o hash novo. Testes: `load_data_ignores_cache_from_other_build` (Tarefa 2), `other_build_cache_sends_no_etag` (Tarefa 3).
5. **Config antigo sem os campos novos** e `auto_update_data = false` com cache válido: padrões `true`/URL padrão; com `false`, embutida e nenhuma thread. Testes: `old_config_without_data_fields_gets_defaults` (Tarefa 4), `load_data_ignores_cache_when_auto_update_off` (Tarefa 2).

---

## Estrutura de arquivos

- `app/src-tauri/src/state.rs` (modificar): `Anchor`, `CharProgress.anchor`, reancoragem em `Tracker::new`, âncora gravada a cada mudança de cursor.
- `app/src-tauri/src/route.rs` (modificar): constantes `EMBEDDED_ROUTE_JSON`/`EMBEDDED_AREAS_JSON`; `load_embedded` passa a usá-las.
- `app/src-tauri/src/data.rs` (criar): hash, validação do par, `Meta`, leitura/gravação do cache, `load_data`.
- `app/src-tauri/src/data_loader.rs` (criar): `fetch_update`, `UpdateOutcome`, `update_notice`, servidor falso nos testes.
- `app/src-tauri/src/config.rs`, `paths.rs`, `core.rs`, `lib.rs` (modificar): campos novos, `data_cache_dir`, `AppCore::add_warning`, integração no `setup`.
- `app/src-tauri/Cargo.toml` (modificar): `ureq = "3"`.
- `scripts/update_guides.py`, `pipeline/tests/test_update_guides.py` (modificar): `stamp_generated_at`.
- `HANDOFF.md` (modificar).

Ajuste em relação às tarefas sugeridas: config e paths entram na Tarefa 4 (integração), que é quem os consome; `data.rs` recebe a pasta e o booleano por parâmetro e não precisa deles.

---

### Task 1: Âncora por zona e remapeamento do progresso (núcleo)

**Files:**
- Modify: `app/src-tauri/src/state.rs` (structs nas linhas 6-19, `Tracker::new` 70-79, `apply` 104-108, `step_next`/`step_prev` 140-160, `set_cursor` 164-180, testes)
- Modify: `app/src-tauri/src/core.rs:107` (chamada de `step_prev`)

**Interfaces:**
- Consumes: `Route::visits() -> Vec<(u8, &Visit)>`, `clamp_cursor` (existente).
- Produces:
  - `#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)] #[serde(rename_all = "camelCase")] pub struct Anchor { pub area_id: String, pub occurrence: usize }` — `occurrence` é 0-based e conta visitas anteriores com o mesmo `area_id` (só o principal, não `altAreaIds`).
  - `CharProgress.anchor: Option<Anchor>` com `#[serde(skip_serializing_if = "Option::is_none")]` (o `#[serde(default)]` da struct já cobre arquivos antigos).
  - `pub fn anchor_at(visits: &[(u8, &Visit)], index: usize) -> Option<Anchor>` (None se `index` fora da rota).
  - `fn reanchor(saved: Cursor, anchor: &Anchor, visits: &[(u8, &Visit)]) -> Cursor` (privada).
  - `Tracker::step_prev(&mut self, route: &Route) -> bool` (assinatura muda: passa a receber a rota).

Regra de `reanchor` (a da spec, abordagem A):
1. Se `anchor_at(visits, saved.visit) == Some(anchor)`: visita = `saved.visit`.
2. Senão, se existe a visita com o mesmo `area_id` e a mesma `occurrence`: essa.
3. Senão, entre as visitas com o mesmo `area_id`, a de menor `|i - saved.visit|`; empate → a de menor índice (ocorrência anterior).
4. Senão: `clamp_cursor(saved, visits)` (comportamento atual).
Nos casos 1-3, `step = min(saved.step, steps.len() - 1)` (0 se a visita não tem passos). Rota vazia → `Cursor::default()`.

Em `Tracker::new`: para cada personagem **com** âncora, `cursor = reanchor(...)` e `anchor = anchor_at(visits, cursor.visit)`; **sem** âncora, só `clamp_cursor` como hoje e `anchor` continua `None`. Toda mudança de cursor (avanço em `apply`, `step_next`, `step_prev`, `set_cursor`) passa por um helper privado `fn move_cursor(&mut self, cursor: Cursor, visits: &[(u8, &Visit)])` que grava cursor e `anchor_at(visits, cursor.visit)` no personagem atual.

- [ ] **Step 1: Ajustar os testes existentes e escrever os novos (falhando)**

No módulo de testes de `state.rs`: o helper `at()` passa a usar `CharProgress { cursor: Cursor { visit, step }, ..Default::default() }`; `steps_clamp` chama `t.step_prev(&r)`. Novos helpers: `fn route_of(zones: &[(&str, usize)]) -> Route` (usa `visit()`, ato 1) e `fn anchored(visit: usize, step: usize, area: &str, occ: usize, route: &Route) -> Tracker` (personagem anônimo com âncora). Testes (fixture: `G1_1(3), G1_2(2), G1_3(1), G1_2(2)`):

```rust
#[test] fn moving_records_anchor() { // apply de G1_2 a partir de (2,0) vai para (3,0)
    let (r, a) = fixture(); let mut t = at(2, 0, &r);
    t.apply(&area_ev("G1_2"), &r, &a);
    assert_eq!(t.progress().characters[""].anchor, Some(Anchor { area_id: "G1_2".into(), occurrence: 1 }));
}
#[test] fn step_and_set_cursor_record_anchor_for_old_progress() {
    // at(1,0) sem âncora; step_next(&r) → anchor G1_2#0; set_cursor(c(2,0)) → G1_3#0;
    // step_prev(&r) em (2,0) devolve false e não muda nada
}
#[test] fn old_progress_without_anchor_keeps_index() {
    // progresso sem âncora em (3,0); Tracker::new com route_of(&[("G1_1",3),("G1_4",1),("G1_2",2),("G1_3",1),("G1_2",2)])
    // → t.cursor() == c(3,0) e anchor == None (comportamento antigo preservado)
}
```

Demais testes (todos com `anchored(...)` sobre uma rota nova e `assert_eq!(t.cursor(), c(..))`):

| teste | salvo (cursor, âncora) | rota nova | esperado |
|---|---|---|---|
| `anchor_matching_saved_index_keeps_cursor` | (3,1), G1_2#1 | fixture | (3,1) |
| `route_grows_before_cursor_follows_zone` | (2,0), G1_3#0 | G1_1:3, G1_4:1, G1_2:2, G1_3:1, G1_2:2 | (3,0) |
| `route_shrinks_before_cursor_follows_zone` | (3,1), G1_2#1 | G1_2:2, G1_3:1, G1_2:2 | (2,1) |
| `reordered_route_follows_zone` | (2,0), G1_3#0 | G1_3:1, G1_1:3, G1_2:2 | (0,0) |
| `repeated_zone_keeps_occurrence` | (3,1), G1_2#1 | G1_1:3, G1_2:2, G1_3:1, G1_5:1, G1_2:2 | (4,1) |
| `missing_occurrence_falls_back_to_nearest_same_zone` | (3,0), G1_2#1 | G1_1:3, G1_2:2, G1_3:1 | (1,0) |
| `nearest_tie_prefers_earlier` | (2,0), G1_2#5 | G1_1:3, G1_2:2, G1_3:1, G1_2:2 | (1,0) |
| `step_is_limited_to_found_visit` | (0,2), G1_1#0 | G1_4:1, G1_1:2 | (1,1) |
| `zone_removed_falls_back_to_clamp` | (2,0), G1_3#0 | G1_1:3, G1_2:2 | (1,0) e âncora `G1_2#0` |
| `empty_route_with_anchor_does_not_panic` | (2,0), G1_3#0 | rota com `acts: []` | (0,0) |

Mais dois de formato:

```rust
#[test] fn anchor_is_optional_in_json() {
    let p: CharProgress = serde_json::from_str(r#"{"cursor":{"visit":1,"step":0}}"#).unwrap();
    assert_eq!(p.anchor, None);
    assert!(!serde_json::to_string(&p).unwrap().contains("anchor"));
    let p = CharProgress { anchor: Some(Anchor { area_id: "G1_2".into(), occurrence: 1 }), ..Default::default() };
    assert!(serde_json::to_string(&p).unwrap().contains(r#""anchor":{"areaId":"G1_2","occurrence":1}"#));
}
#[test] fn anchor_at_counts_previous_occurrences() {
    let (r, _) = fixture(); let v = r.visits();
    assert_eq!(anchor_at(&v, 3), Some(Anchor { area_id: "G1_2".into(), occurrence: 1 }));
    assert_eq!(anchor_at(&v, 4), None);
}
```

- [ ] **Step 2: Rodar e ver falhar**

Run: `cargo test --manifest-path app/src-tauri/Cargo.toml state::`
Expected: erro de compilação (`Anchor`/`anchor_at` não existem, `step_prev` com 1 argumento).

- [ ] **Step 3: Implementar** `Anchor`, `CharProgress.anchor`, `anchor_at`, `reanchor`, `move_cursor`, a nova `Tracker::new` e `step_prev(&mut self, route: &Route)` em `state.rs`; trocar `self.tracker.step_prev()` por `self.tracker.step_prev(&self.route)` em `core.rs:107`. O `LevelUp` não mexe em âncora (o anônimo adotado leva a sua; personagem novo começa sem).

- [ ] **Step 4: Rodar tudo**

Run: `cargo test --manifest-path app/src-tauri/Cargo.toml`
Expected: PASS (inclui `storage::tests::missing_fields_use_defaults` e `real_log`).

- [ ] **Step 5: Commit**

```bash
git add app/src-tauri/src/state.rs app/src-tauri/src/core.rs
git commit -m "feat: âncora por zona no progresso e remapeamento ao trocar de rota"
```

---

### Task 2: Escolha e validação dos dados (`data.rs`, sem rede)

**Files:**
- Create: `app/src-tauri/src/data.rs`
- Modify: `app/src-tauri/src/route.rs:113-117` (constantes embutidas)
- Modify: `app/src-tauri/src/lib.rs:1-13` (`pub mod data;`)

**Interfaces:**
- Consumes: `parse_route`, `parse_areas`, `Areas::get`, `storage::write_atomic`.
- Produces (todas em `crate::data`):
  - em `route.rs`: `pub const EMBEDDED_ROUTE_JSON: &str = include_str!("../../../data/route.json");` e `EMBEDDED_AREAS_JSON` idem; `load_embedded` passa a usá-las.
  - `pub const MAX_DATA_BYTES: usize = 5 * 1024 * 1024;`
  - `pub fn fnv1a64(bytes: &[u8]) -> u64` — FNV-1a 64 (offset `0xcbf29ce484222325`, primo `0x100000001b3`); sem crate nova.
  - `pub fn content_hash(route_json: &str, areas_json: &str) -> String` — `format!("{:016x}", fnv1a64(route ++ [0u8] ++ areas))`.
  - `pub fn embedded_hash() -> String` — `content_hash(EMBEDDED_ROUTE_JSON, EMBEDDED_AREAS_JSON)`.
  - `pub fn validate_pair(route_json: &str, areas_json: &str) -> Result<(Route, Areas), String>` — falha se algum texto > `MAX_DATA_BYTES`, se algum parse falhar, se `acts` vazio, ou se algum `areaId`/`altAreaIds` da rota não existe no `areas` do par. Mensagens em pt-BR com o id faltante.
  - `#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)] #[serde(rename_all = "camelCase")] pub struct Meta { pub embedded_hash: String, pub route_etag: Option<String>, pub areas_etag: Option<String>, pub fetched_at: u64 /* segundos Unix */, pub game_version: String }`
  - `pub struct CachedPair { pub route_json: String, pub areas_json: String, pub meta: Meta }`
  - `pub fn read_cache(dir: &Path) -> Option<CachedPair>` — None se faltar arquivo, se algum passar de `MAX_DATA_BYTES` (checar `metadata().len()` antes de ler) ou se o `meta.json` não parsear.
  - `pub fn write_cache(dir: &Path, route_json: &str, areas_json: &str, meta: &Meta) -> std::io::Result<()>` — `write_atomic` em `areas.json`, `route.json`, `meta.json` (pretty), nessa ordem.
  - `pub struct LoadedData { pub route: Route, pub areas: Areas, pub from_cache: bool, pub content_hash: String }`
  - `pub fn load_data(dir: &Path, auto_update: bool) -> LoadedData` — cache só se `auto_update`, `read_cache` Some, `meta.embedded_hash == embedded_hash()` e `validate_pair` Ok; senão a embutida (`expect` permitido só nela, garantida por teste). Cache inválido: `eprintln!` e nada é apagado.

- [ ] **Step 1: Testes (falhando)** em `data.rs`, com pasta temporária por teste (padrão de `storage.rs`: `std::env::temp_dir().join(format!("poe2-data-{name}-{}", std::process::id()))`) e o par de amostra `tests/fixtures/route-sample.json` + `areas-sample.json` via `include_str!`:

```rust
#[test] fn fnv_known_vectors() { assert_eq!(fnv1a64(b""), 0xcbf29ce484222325); assert_eq!(fnv1a64(b"a"), 0xaf63dc4c8601ec8c); }
#[test] fn content_hash_separates_files() { assert_ne!(content_hash("ab", "c"), content_hash("a", "bc")); assert_eq!(content_hash("a", "b").len(), 16); }
#[test] fn embedded_pair_is_valid() { assert!(validate_pair(EMBEDDED_ROUTE_JSON, EMBEDDED_AREAS_JSON).is_ok()); }
#[test] fn sample_pair_is_valid() { assert_eq!(validate_pair(ROUTE, AREAS).unwrap().0.visits().len(), 5); }
```

Mais: `validate_rejects_truncated_route` (`&ROUTE[..ROUTE.len() / 2]`), `validate_rejects_invalid_areas` (`"{}"`), `validate_rejects_empty_acts`, `validate_rejects_unknown_area` (troque um `areaId` por `"G9_9"`; `err.contains("G9_9")`), `validate_rejects_unknown_alt_area` (acrescente `altAreaIds: ["G9_8"]` numa visita), `validate_rejects_oversize` (`" ".repeat(MAX_DATA_BYTES + 1)` como rota), `cache_roundtrip` (`write_cache` → `read_cache` devolve os mesmos textos e `Meta`; sem `*.tmp` sobrando), e os de escolha:

```rust
#[test] fn load_data_without_cache_uses_embedded() { let d = tmp("none"); let l = load_data(&d, true); assert!(!l.from_cache); assert_eq!(l.content_hash, embedded_hash()); }
#[test] fn load_data_uses_valid_cache() { /* write_cache(sample, meta com embedded_hash()) → from_cache, 5 visitas, content_hash == content_hash(ROUTE, AREAS) */ }
#[test] fn load_data_ignores_cache_from_other_build() { /* meta.embedded_hash = "outra-build" → !from_cache */ }
#[test] fn load_data_ignores_cache_when_auto_update_off() { /* cache válido, load_data(&d, false) → !from_cache */ }
#[test] fn load_data_ignores_invalid_cache() { /* três casos: route.json truncado; areas.json ausente; meta.json = "{" → !from_cache e o route.json truncado continua no disco */ }
```

- [ ] **Step 2: Rodar e ver falhar**

Run: `cargo test --manifest-path app/src-tauri/Cargo.toml data::`
Expected: erro de compilação (módulo `data` não existe).

- [ ] **Step 3: Implementar** as constantes em `route.rs`, `data.rs` com as assinaturas acima e `pub mod data;` em `lib.rs`.

- [ ] **Step 4: Rodar tudo**

Run: `cargo test --manifest-path app/src-tauri/Cargo.toml`
Expected: PASS.

- [ ] **Step 5: Commit**

```bash
git add app/src-tauri/src/data.rs app/src-tauri/src/route.rs app/src-tauri/src/lib.rs
git commit -m "feat: escolha entre cache e dados embutidos, com validação do par e hash da build"
```

---

### Task 3: Download com ETag (`data_loader.rs`)

**Files:**
- Modify: `app/src-tauri/Cargo.toml` (`[dependencies]`: `ureq = "3"`)
- Create: `app/src-tauri/src/data_loader.rs`
- Modify: `app/src-tauri/src/lib.rs` (`pub mod data_loader;`)

**Interfaces:**
- Consumes (Tarefa 2): `read_cache`, `write_cache`, `validate_pair`, `content_hash`, `embedded_hash`, `Meta`, `MAX_DATA_BYTES`.
- Produces:
  - `pub const FETCH_TIMEOUT: Duration = Duration::from_secs(10);`
  - `#[derive(Debug, PartialEq)] pub enum UpdateOutcome { NotModified, SameAsLoaded, NewRoute { game_version: String } }`
  - `pub fn fetch_update(dir: &Path, base_url: &str, loaded_hash: &str, timeout: Duration) -> Result<UpdateOutcome, String>`
  - `pub fn update_notice(game_version: &str) -> String` → `format!("Rota atualizada (versão do jogo {game_version}); reinicie para aplicar")`
  - `fn file_url(base_url: &str, name: &str) -> String` (privada; tira `/` do fim da base).

**Antes de codar:** confirme na documentação atual do `ureq` 3 (Context7 `/algesten/ureq`) a API abaixo; o planejamento consultou em 19/12: `Agent::config_builder().timeout_global(Some(d)).http_status_as_error(false).build().new_agent()`, `agent.get(url).header("If-None-Match", etag).call()`, `resp.status().as_u16()`, `resp.headers().get("etag")`, `resp.body_mut().with_config().limit(MAX_DATA_BYTES as u64).read_to_string()` (estourar o limite dá `Error::BodyExceedsLimit`). Features padrão (`rustls` com `aws-lc-rs`, `gzip`) bastam; o limite vale depois de descomprimir. Se o `aws-lc-sys` não compilar, pare e relate (não troque de provedor TLS por conta própria).

Algoritmo de `fetch_update` (o que a assinatura não determina):
1. `cached = read_cache(dir)` aceito só se `meta.embedded_hash == embedded_hash()` **e** `validate_pair` do par em cache passar; só então envia `If-None-Match` com os ETags guardados (cada arquivo com o seu).
2. Baixa `route.json` e depois `areas.json` com um agente de `timeout_global = timeout`. Status 200 → corpo (com limite); 304 sem cache aceito ou qualquer outro status → `Err`.
3. Os dois 304 → `Ok(NotModified)`, nada é gravado.
4. Senão monta o par (304 usa o texto do cache aceito), `validate_pair`; falha → `Err` sem tocar no disco.
5. `write_cache` com `Meta { embedded_hash: embedded_hash(), route_etag/areas_etag: o novo ETag ou, no 304, o antigo, fetched_at: SystemTime agora, game_version: route.game_version }`.
6. `content_hash(par) == loaded_hash` → `Ok(SameAsLoaded)`; senão `Ok(NewRoute { game_version })`.

- [ ] **Step 1: Testes (falhando)** em `data_loader.rs`. Helper de teste: `fn fake_server(responses: HashMap<&'static str, Reply>) -> (String, Arc<Mutex<Vec<String>>>)` com `struct Reply { status: u16, etag: Option<&'static str>, body: String, not_modified_if_etag: bool }`; escuta em `127.0.0.1:0`, atende conexões em loop numa thread, lê o pedido até `\r\n\r\n`, guarda o texto do pedido, responde pelo caminho (`/data/route.json`, `/data/areas.json`) com `Content-Length` e `Connection: close`; se `not_modified_if_etag` e o pedido tiver `if-none-match` (sem diferenciar maiúsculas), responde 304. Devolve a base `http://127.0.0.1:{port}/data`. Par válido: as amostras de `tests/fixtures`. Todos com `timeout = Duration::from_secs(5)` salvo dito.

| teste | cenário | esperado |
|---|---|---|
| `first_download_writes_cache` | pasta vazia; 200 nos dois com ETags `"r1"`/`"a1"`; `loaded_hash = "x"` | `Ok(NewRoute { game_version: <gameVersion da amostra> })`; `read_cache` devolve os corpos, ETags e `embedded_hash()` |
| `same_content_as_loaded_is_silent` | igual, `loaded_hash = content_hash(ROUTE, AREAS)` | `Ok(SameAsLoaded)` |
| `not_modified_sends_etags_and_keeps_cache` | cache semeado (`write_cache`, hash atual, ETags `"r1"`/`"a1"`); servidor 304 | `Ok(NotModified)`; pedidos contêm `if-none-match: "r1"` e `"a1"`; arquivos iguais aos semeados |
| `other_build_cache_sends_no_etag` | cache semeado com `embedded_hash = "outra-build"`; `not_modified_if_etag` nos dois | nenhum pedido com `if-none-match`; `Ok(NewRoute{..})`; `meta.embedded_hash == embedded_hash()` |
| `route_new_areas_not_modified_combines_with_cache` | cache semeado; route 200 com outra rota válida (amostra com um passo de texto trocado) e ETag `"r2"`; areas 304 | `Ok(NewRoute{..})`; `route.json` novo, `areas.json` igual; ETags `"r2"`/`"a1"` |
| `inconsistent_pair_keeps_cache` | cache semeado; route 200 com `areaId` `"G9_9"`; areas 304 | `Err`; os três arquivos iguais aos semeados |
| `truncated_body_keeps_cache` | cache semeado; route 200 com metade da amostra | `Err`; cache intacto |
| `oversized_body_is_rejected` | route 200 com `MAX_DATA_BYTES + 1` bytes | `Err`; pasta sem `route.json` |
| `server_error_is_rejected` | route 500 | `Err`; pasta sem `meta.json` |
| `connection_refused_is_error` | base com porta de um listener já fechado | `Err`; pasta vazia |
| `silent_server_times_out` | listener que aceita e nunca responde; `timeout = 300 ms` | `Err` em menos de 3 s (medir com `Instant`) |

Mais `update_notice_text` (`update_notice("1.0.0.5.3") == "Rota atualizada (versão do jogo 1.0.0.5.3); reinicie para aplicar"`) e `file_url_trims_slash` (`file_url("http://x/data/", "route.json") == "http://x/data/route.json"`).

- [ ] **Step 2: Rodar e ver falhar**

Run: `cargo test --manifest-path app/src-tauri/Cargo.toml data_loader::`
Expected: erro de compilação (módulo não existe).

- [ ] **Step 3: Implementar** `ureq = "3"` no `Cargo.toml` (anote no relatório a versão resolvida no `Cargo.lock`), `data_loader.rs` com o algoritmo acima e `pub mod data_loader;` em `lib.rs`. Sem `tauri` neste módulo.

- [ ] **Step 4: Rodar tudo**

Run: `cargo test --manifest-path app/src-tauri/Cargo.toml`
Expected: PASS, sem acesso à internet (todos os testes usam `127.0.0.1`).

- [ ] **Step 5: Commit**

```bash
git add app/src-tauri/Cargo.toml app/src-tauri/Cargo.lock app/src-tauri/src/data_loader.rs app/src-tauri/src/lib.rs
git commit -m "feat: download da rota e das áreas com ETag, limite e validação antes de gravar o cache"
```

---

### Task 4: Config, caminho do cache e integração no `setup`

**Files:**
- Modify: `app/src-tauri/src/config.rs` (struct `Config` 10-22, `Default` 45-58, testes)
- Modify: `app/src-tauri/src/paths.rs` (nova função e teste)
- Modify: `app/src-tauri/src/core.rs` (novo método e teste)
- Modify: `app/src-tauri/src/lib.rs:15-22` (imports), `:312-343` (`setup`), nova função `spawn_data_update`

**Interfaces:**
- Consumes: `data::load_data`, `LoadedData`; `data_loader::{fetch_update, update_notice, UpdateOutcome, FETCH_TIMEOUT}`; `run_effects`, `lock_core`.
- Produces:
  - `pub const DEFAULT_DATA_URL: &str = "https://raw.githubusercontent.com/gi2k15/poe2-overlay/main/data";` em `config.rs`
  - `Config.auto_update_data: bool` (padrão `true`) e `Config.data_url: String` (padrão `DEFAULT_DATA_URL`), chaves no topo do `config.toml`.
  - `pub fn data_cache_dir() -> PathBuf` em `paths.rs`: `xdg_base(XDG_CACHE_HOME, home, ".cache")` + `poe2-overlay/data`.
  - `AppCore::add_warning(&mut self, msg: String) -> Vec<Effect>`: empurra em `warnings` e devolve `vec![Effect::EmitView]`.
  - `fn spawn_data_update(app: AppHandle, base_url: String, loaded_hash: String)` em `lib.rs` (privada).

- [ ] **Step 1: Testes (falhando)**

```rust
// config.rs
#[test] fn old_config_without_data_fields_gets_defaults() {
    let c: Config = toml::from_str("font_size = 16").unwrap();
    assert!(c.auto_update_data); assert_eq!(c.data_url, DEFAULT_DATA_URL);
    let c: Config = toml::from_str("auto_update_data = false\ndata_url = \"http://127.0.0.1:8000/data\"").unwrap();
    assert!(!c.auto_update_data); assert_eq!(c.data_url, "http://127.0.0.1:8000/data");
}
// paths.rs
#[test] fn data_cache_dir_ends_in_app_folder() { assert!(data_cache_dir().ends_with("poe2-overlay/data")); }
// core.rs
#[test] fn add_warning_shows_in_notice() {
    let mut c = core(); c.set_log_status(LogStatus::Watching("/x".into()));
    assert_eq!(c.add_warning("Rota atualizada (versão do jogo 9); reinicie para aplicar".into()), vec![Effect::EmitView]);
    assert_eq!(c.view().notice.as_deref(), Some("Rota atualizada (versão do jogo 9); reinicie para aplicar"));
}
```

Acrescente em `defaults_match_spec`: `assert!(c.auto_update_data); assert_eq!(c.data_url, DEFAULT_DATA_URL);`. O `roundtrip` existente cobre a gravação com os campos novos.

- [ ] **Step 2: Rodar e ver falhar**

Run: `cargo test --manifest-path app/src-tauri/Cargo.toml`
Expected: erro de compilação (`DEFAULT_DATA_URL`, `data_cache_dir`, `add_warning` não existem).

- [ ] **Step 3: Implementar** campos e padrão no `Config`, `data_cache_dir`, `add_warning`; no `setup`, trocar `load_embedded()` por `load_data(&data_cache_dir(), config.auto_update_data)` (guardar `auto_update_data`, `data_url` e `content_hash` antes de mover `config`/dados para o `AppCore`), e no fim do `setup`, depois de `watcher::spawn_watcher` (passe a clonar o `handle`), `if auto_update { spawn_data_update(handle.clone(), data_url, content_hash) }`. `spawn_data_update` roda `fetch_update(&data_cache_dir(), &base_url, &loaded_hash, FETCH_TIMEOUT)` numa `std::thread::spawn`; em `Ok(NewRoute { game_version })` faz `let effects = lock_core(&app).add_warning(update_notice(&game_version)); run_effects(&app, effects);` (o lock é solto antes de `run_effects`); `Ok(_)` não faz nada; `Err(e)` vira `eprintln!("atualização dos dados: {e}")`. Remover o import de `load_embedded` de `lib.rs` (a função continua em `route.rs` para `tests/real_log.rs`).

- [ ] **Step 4: Rodar tudo**

Run: `cargo test --manifest-path app/src-tauri/Cargo.toml`
Expected: PASS.

Run: `pnpm --dir app vitest run`
Expected: PASS (nenhuma mudança no front).

- [ ] **Step 5: Verificação manual (Bruno, opcional nesta tarefa)** — com `data_url = "http://127.0.0.1:9/data"` no `config.toml`, `cd app && pnpm tauri dev` abre o guia na hora e o terminal mostra `atualização dos dados: ...`; com a URL padrão e rede, a primeira abertura cria `~/.cache/poe2-overlay/data/` e o rodapé mostra o aviso (o conteúdo baixado difere do embutido só se o `main` tiver rota diferente da local).

- [ ] **Step 6: Commit**

```bash
git add app/src-tauri/src/config.rs app/src-tauri/src/paths.rs app/src-tauri/src/core.rs app/src-tauri/src/lib.rs
git commit -m "feat: app carrega a rota do cache e atualiza em segundo plano ao abrir"
```

---

### Task 5: `generatedAt` no `update-guides` e HANDOFF

**Files:**
- Modify: `scripts/update_guides.py` (nova função; chamada em `main()` logo depois do `subprocess.run(cmd, ...)` do Claude, linha ~175)
- Test: `pipeline/tests/test_update_guides.py`
- Modify: `HANDOFF.md`

**Interfaces:**
- Produces: `def stamp_generated_at(path: Path, before: str, now: str | None = None) -> bool` — compara `before` com o texto atual de `path` ignorando o valor de `generatedAt`; se diferem, troca só o valor (regex `("generatedAt"\s*:\s*")[^"]*(")`, preservando o resto do arquivo byte a byte) por `now` ou, sem `now`, `datetime.now(timezone.utc).strftime("%Y-%m-%dT%H:%M:%SZ")`, grava e devolve `True`; sem mudança, não grava e devolve `False`.

- [ ] **Step 1: Testes (falhando)** em `pipeline/tests/test_update_guides.py`, com `tmp_path`:

```python
ROUTE = '{\n  "gameVersion": "1",\n  "generatedAt": "2026-12-18T00:00:00Z",\n  "acts": []\n}\n'

def test_stamp_generated_at_when_route_changed(tmp_path):
    p = tmp_path / "route.json"; p.write_text(ROUTE.replace('"acts": []', '"acts": [1]'), encoding="utf-8")
    assert ug.stamp_generated_at(p, ROUTE, now="2026-12-19T10:00:00Z")
    assert p.read_text(encoding="utf-8") == ROUTE.replace('"acts": []', '"acts": [1]').replace("2026-12-18T00:00:00Z", "2026-12-19T10:00:00Z")

def test_stamp_generated_at_unchanged_route_is_untouched(tmp_path):
    p = tmp_path / "route.json"; p.write_text(ROUTE, encoding="utf-8")
    assert not ug.stamp_generated_at(p, ROUTE, now="2026-12-19T10:00:00Z")
    assert p.read_text(encoding="utf-8") == ROUTE

def test_stamp_generated_at_ignores_only_date_change(tmp_path):
    p = tmp_path / "route.json"; p.write_text(ROUTE.replace("2026-12-18", "2026-12-17"), encoding="utf-8")
    assert not ug.stamp_generated_at(p, ROUTE, now="2026-12-19T10:00:00Z")
```

- [ ] **Step 2: Rodar e ver falhar**

Run: `uv run --project pipeline --frozen pytest pipeline/tests/test_update_guides.py -q`
Expected: FAIL (`AttributeError: ... stamp_generated_at`).

- [ ] **Step 3: Implementar** `stamp_generated_at` e, em `main()`, guardar `route_before = (DATA / "route.json").read_text(encoding="utf-8")` no início e chamar `if stamp_generated_at(DATA / "route.json", route_before): print("generatedAt atualizado em data/route.json.")` depois do `subprocess.run` do Claude. Tirar do prompt (`build_prompt`) o pedido de atualizar `generatedAt` (fica só `gameVersion`).

- [ ] **Step 4: Rodar**

Run: `uv run --project pipeline --frozen pytest pipeline/tests -q`
Expected: PASS.

- [ ] **Step 5: HANDOFF.md** — sobrescrever (não acumular) o item 4 dos próximos passos e acrescentar um parágrafo curto "Data loader (Fase 4)": o app lê `~/.cache/poe2-overlay/data/` (cache vale só com o mesmo hash dos dados embutidos), baixa do `main` ao abrir em segundo plano, a rota nova vale na próxima abertura (aviso no rodapé), progresso remapeado por âncora de zona, `auto_update_data`/`data_url` no `config.toml`; lembrar que o `raw.githubusercontent` pode levar ~5 min para refletir um push. Atualizar a contagem de testes em "Testes" com a saída real do `cargo test`. Manter a tela única.

- [ ] **Step 6: Commit**

```bash
git add scripts/update_guides.py pipeline/tests/test_update_guides.py HANDOFF.md
git commit -m "feat: update-guides atualiza generatedAt quando a rota muda; HANDOFF da Fase 4"
```

---

## Autorrevisão

1. **Cobertura da spec:** busca em segundo plano só na abertura, timeout 10 s, ETag (T3, T4); cache em `~/.cache/poe2-overlay/data/` com `meta.json` e escrita atômica, meta por último (T2); embutida como fallback e `load_data` que nunca falha (T2); rota nova só na próxima abertura e aviso no `notice` (T3 `update_notice`, T4); validação do par com limite de 5 MB e referências cruzadas, inclusive `altAreaIds` (T2, T3); `embeddedHash` invalida cache e suprime `If-None-Match` (T2, T3); `auto_update_data = false` ignora o cache e não baixa (T2, T4); `data_url` configurável e config antigo válido (T4); âncora opcional, gravada a cada mudança de cursor, reancoragem antes do clamp, passo limitado, desempate pela ocorrência anterior, progresso antigo sem mudança (T1); `generatedAt` no `update-guides` (T5). Não-objetivos (aplicar agora, mapas, assinatura, autoatualização do binário) ficam fora.
2. **Passos:** cada passo de código tem assinatura e valores; os corpos ficaram só onde a assinatura não decide (regra de `reanchor`, algoritmo de `fetch_update`).3. **Tipos:** `Anchor`, `anchor_at`, `step_prev(&Route)` (T1); `validate_pair`, `content_hash`, `embedded_hash`, `Meta`, `read_cache`/`write_cache`, `LoadedData.content_hash`, `MAX_DATA_BYTES` (T2) usados com os mesmos nomes em T3/T4; `UpdateOutcome::NewRoute { game_version }`, `FETCH_TIMEOUT`, `update_notice` (T3) usados em T4.
4. **Review Focus:** os cinco itens têm teste na tarefa dona (T1, T2, T3, T4).
5. **Proporção:** o plano é maior que a spec, mas é quase todo tabela de casos de teste e assinaturas; não há corpo de função transcrito.

**Suposições minhas (não decididas na spec):** `fetchedAt` em segundos Unix; hash FNV-1a 64 escrito à mão (sem crate); `occurrence` conta só o `areaId` principal; personagem sem âncora não ganha âncora em `Tracker::new` (só ao mexer o cursor, como diz a spec); o aviso só aparece se o par baixado difere do que está carregado (evita "Rota atualizada" quando o binário novo já traz a mesma rota).
