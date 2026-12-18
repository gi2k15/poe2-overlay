# Pipeline da rota (Fase 3): plano de implementação

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Um pipeline em Python (`pipeline/`) que gera `data/areas.json` (todas as áreas dos Atos 1–6 da 1.0) e `data/route.json` (rota dos Atos 1–6) no formato que o app já lê. Ele só chama o Claude para os atos cujas fontes mudaram, valida a saída e abre PR por uma GitHub Action diária ou manual.

**Architecture:** Fontes fixas (RePoE com os dados do jogo, páginas da poe2wiki e domistae/poe2-leveling) são baixadas a cada execução e reduzidas a um pacote normalizado por ato, com um hash por parte. Só os atos com hash novo passam pelas duas chamadas ao Claude: (1) **pesquisa**, com web search e a tool `record_facts`, que gera fatos curtos com ≥2 URLs reais; (2) **redação**, com saída estruturada, que escreve a rota do ato em pt-BR a partir dos fatos, dos dados do jogo e do texto já aprovado. O resultado é montado, validado (schema compartilhado, cobertura, recompensas, marcações, fontes, cópia literal) e gravado. A Action abre ou atualiza um PR numa branch fixa; sem mudança, não há PR. O `areas.json` é determinístico e não usa LLM.

**Tech Stack:** Python ≥3.12 gerenciado com `uv` (pacote `poe2route`), `anthropic` (SDK Python), `httpx`, `jsonschema`, `pyyaml`, `pytest`; GitHub Actions (`actions/checkout@v7`, `astral-sh/setup-uv@v10`, `peter-evans/create-pull-request@v8`, `dtolnay/rust-toolchain@stable`, `swatinem/rust-cache@v2`, `pnpm/action-setup`, `actions/setup-node@v6`); Rust (só testes e um campo novo em `route.rs`).

**Spec:** `docs/superpowers/specs/2026-12-16-overlay-campanha-design.md` (seções "Formato dos dados", "Pipeline", "Riscos" e "Decisões do builder check", item 3).

## Global Constraints

- Tudo do pipeline fica em `pipeline/`, em Python, com `uv` (`pipeline/pyproject.toml`, `pipeline/uv.lock` commitado). Comandos rodam da raiz do repositório com `uv run --project pipeline …`.
- O app não muda, exceto o que o contrato exige: o campo opcional `altAreaIds` na visita (Task 1). Os formatos de `route.json` e `areas.json` são os de `app/src-tauri/src/route.rs` (camelCase).
- **Segredos:** a chave da API vive só no secret `ANTHROPIC_API_KEY` do GitHub Actions, ou no ambiente local de quem roda. Nenhum arquivo do repositório contém chave nem a exige. O cliente é `anthropic.Anthropic()`, que lê a variável de ambiente.
- **Testes nunca chamam a API real nem a rede.** Use o `FakeClient` (Task 8) e o `httpx.MockTransport` (Task 2). Um teste que precisar de rede está errado.
- **Licenças:** nada de texto de terceiros no repositório. Fixtures que imitam wiki ou guias são **sintéticas** (mesma estrutura, conteúdo inventado). A fixture do RePoE usa só fatos do jogo (ids, nomes, níveis). Texto de guia serve só de apoio a fatos e nunca é reproduzido. O detector de cópia literal (Task 6) barra trechos de 8 palavras ou mais iguais aos de uma fonte. Layouts e imagens são da Fase 5 e estão fora deste plano.
- **Fatos:** cada passo e cada dica precisa de apoio em ≥2 fontes de domínios distintos. A exceção são os passos `move` e `waypoint`, que valem só com `repoe` (dados do jogo). As regras exatas estão na Task 7.
- **Modelo e custo (decisão do Bruno, 17/12):** `claude-sonnet-5-5` na pesquisa e na redação, com teto de **US$ 5 por execução**. Modelos, `max_tokens`, `effort`, preços e teto ficam em `pipeline/config.yaml`.
- **Execução:** a checagem roda todo dia e também pode ser disparada à mão (`workflow_dispatch`). O Claude só é chamado para os atos cujo hash de fonte mudou, quando a versão do prompt mudou, ou com `--force`/`--acts`. Não há repesquisa periódica. Execução sem mudança não abre PR.
- **Texto:** pt-BR com acentuação, frases curtas no imperativo. Nomes do jogo (áreas, chefes, quests, itens) ficam em inglês, como no jogo, dentro das marcações. As marcações válidas são exatamente as de `app/src/markup.ts`: `buff`, `quest`, `area`, `boss`, `trial`, `opcional`, `dica`.
- Idioma de docs, mensagens de commit, corpo de PR e mensagens do validador: pt-BR. Identificadores em inglês.
- Commits ao fim de cada tarefa, no padrão `feat:`/`test:`/`docs:`/`chore:`/`ci:`. Subagentes **não** fazem push.
- Antes de escrever código que use a API de uma biblioteca (SDK `anthropic`, `httpx`, `jsonschema`, Actions), consulte a documentação atual (Context7). As dependências entram com `uv add` sem versão fixa.

## Review Focus

1. **Uma fonte fora do ar, ou devolvendo HTML de erro** (wiki em manutenção, RePoE 404): a execução aborta antes de qualquer chamada ao Claude, sai com erro e não apaga nem reescreve `data/`. Teste na Task 12: `fetch_failure_aborts_before_llm`.
2. **O Claude devolve saída inútil para um ato** (`max_tokens`, `refusal`, JSON inválido ou rota que não passa no validador): só aquele ato falha. Ele mantém a versão anterior, o `state.json` não marca o ato como feito (a próxima execução tenta de novo) e o PR registra a falha. Teste na Task 12: `failed_act_keeps_previous_version`.
3. **Teto de gasto atingido no meio da execução:** os atos restantes ficam adiados, inteiros (nunca um ato pela metade), e o PR diz quais foram adiados. Testes na Task 8 (`budget_blocks_next_act`) e na Task 12 (`budget_defers_remaining_acts`).
4. **Seção da wiki ausente ou renomeada** (a tabela de recompensas só cobre os Atos 1–4; a página de um ato pode mudar de estrutura): a parte fica vazia, o hash continua estável, a checagem de recompensas daquele ato vira aviso e nada quebra. Testes na Task 4 (`rewards_section_missing_returns_none`) e na Task 7 (`missing_rewards_table_is_warning`).
5. **O modelo inventa** uma URL que não veio da busca, um nome de área em `{area:…}` ou um id de fato inexistente: a URL é descartada na pesquisa, e o nome de área ou o fato inexistente reprovam o ato no validador. Testes na Task 9 (`unseen_urls_are_dropped`), na Task 7 (`unknown_area_name_in_markup`) e na Task 10 (`unknown_fact_id_raises`).

**Fatos verificados em 17/12/2026 e usados no plano:**

- **poe2wiki** (MediaWiki 1.40, licença CC BY-NC-SA 3.0, segundo `meta=siteinfo&siprop=rightsinfo`):
  - A API `https://www.poe2wiki.net/api.php` responde sem chave. A tabela Cargo `areas` **ainda não tem as áreas da 1.0**: faltam os Atos 5–6 reais e os `Conquerors_*`, e o "act 6" dela são os Interlúdios (P1–P3). A tabela `quest_rewards` está vazia.
  - As páginas de texto já foram atualizadas para a 1.0:
    - `Act 1` … `Act 6`;
    - `Quest`, com marcadores `<section begin=act1 />` … `act6` e `epilogue`;
    - `List of quest rewards`, com as seções `===Act 1===` … `===Act 4===` e tabelas `{| class="wikitable"` com as colunas Area, Objective e Reward. Não há tabela para os Atos 5–6.
  - `action=parse&prop=wikitext&format=json` devolve o texto em `["parse"]["wikitext"]["*"]`.
- **RePoE** (`https://repoe-fork.github.io/poe2/world_areas.json`; o título da página `https://repoe-fork.github.io/poe2/` é `RePoE - PoE2 version 1.0.0.5.2`; código em `repoe-fork/repoe`, licença MIT; dados extraídos do jogo):
  - É um objeto `{id: {...}}` com 558 áreas e os campos `id`, `name`, `act`, `area_level`, `is_town`, `has_waypoint`, `parent_town`, `connections` e `bosses` (ids de monstro, não nomes).
  - Tem todas as áreas da 1.0. Com a regra da Task 3, entram **154** áreas no `areas.json` (por ato: 23/46/26/27/24/8), **126** na cobertura e **119** grupos.
  - Variantes de mesmo nome e nível: `G2_3/G2_3a/G2_3s`, `G2_8/G2_8a`, `G4_8a/G4_8b`, `G4_11_1a/G4_11_1b`, `Conquerors_Picts_Village/…2` e `Conquerors_Lighthouse2/Conquerors_Docks`.
- **domistae/poe2-leveling:** licença MIT. O README diz "Target patch: PoE2 patch 0.5.5", então ainda é pré-1.0 e cobre os Atos I–IV e os Interlúdios. Os arquivos ficam em `https://raw.githubusercontent.com/domistae/poe2-leveling/main/poe2_act{1..4}_guide.html`. O `robots.txt` do site (`domistae.github.io`) bloqueia `ClaudeBot` e `anthropic-ai`; por isso o pipeline lê o repositório pelo raw do GitHub e bloqueia esse domínio na busca web.
- **`Client.txt` real** (`app/src-tauri/tests/fixtures/client-1.0-real.txt`):
  - `Conquerors_*` aparecem no meio da campanha, com níveis da progressão (ex.: `Conquerors_ForestCamp` nível 5, entre `G1_5` e `G1_6`). Pela wiki (página `Quest`), são as missões "(Conquerors)" de cada ato.
  - `Sanctum_1_Foyer_1` (Trial of the Sekhemas, ascensão) e `Abyss_Intro`/`Abyss_Hub` têm `parent_town` `G2_town`.
  - `HideoutShoreline` é hideout. Cidades: `G1_town`, `G2_town` e `G3_town`.
- **API do Claude:**
  - Preços: Sonnet 5.5 a US$ 2 (entrada) e US$ 10 (saída) por MTok, com leitura de cache a US$ 0,10. Web search custa US$ 10 por 1.000 buscas.
  - `output_config={"format": {"type": "json_schema", "schema": …}, "effort": …}`. Structured outputs é **incompatível com citações** (400); por isso a pesquisa (com web search) e a redação (com schema) são chamadas separadas.
  - Limites de schema: todo objeto precisa de `additionalProperties: false`, e o SDK remove do schema enviado `minLength`, `minimum` e companhia.
  - O web search básico é `{"type": "web_search_20250305", "name": "web_search", "max_uses": N, "blocked_domains": [...]}`, e o resultado vem em blocos `web_search_tool_result` com `content` = lista de `{type: "web_search_result", url, title, …}`. Um erro chega como **objeto**, não como lista.
  - `stop_reason` pode ser `pause_turn` (reenviar a conversa como está), `tool_use`, `end_turn`, `max_tokens` ou `refusal`.
- **GitHub:** o repositório tem `can_approve_pull_request_reviews: false` hoje, e é preciso ligar essa opção para a Action criar PR (Task 15). Um PR criado com o `GITHUB_TOKEN` não dispara workflows; o `workflow_dispatch` é a exceção, e a Task 14 usa isso.

---

## Mapa de arquivos

```
contract/
  route.schema.json, areas.schema.json      contrato compartilhado (Task 1)
  examples/route-min.json, route-full.json  exemplos lidos pelo Rust e pelo pytest (Task 1)
app/src-tauri/src/route.rs                  Visit.alt_area_ids, Visit::matches, testes (Task 1)
app/src-tauri/src/state.rs                  usa Visit::matches (Task 1)
app/src-tauri/src/core.rs                   testes passam a usar load_sample (Task 1)
app/src-tauri/tests/fixtures/route-sample.json, areas-sample.json   rota de exemplo antiga (Task 1)
pipeline/
  pyproject.toml, uv.lock, config.yaml, sources.yaml
  state/state.json, state/facts/act-N.json  estado incremental e fatos (commitados, gerados)
  .cache/ (gitignored)                      cópias das fontes da última execução
  out/ (gitignored)                         pr-body.md, meta.json, report.md
  src/poe2route/
    paths.py, config.py, sources.py, fetch.py         (Task 2)
    areas.py                                          (Task 3)
    wiki.py, rewards.py, htmltext.py                  (Task 4)
    snapshot.py, state.py                             (Task 5)
    markup.py, copycheck.py                           (Task 6)
    validate.py                                       (Task 7)
    llm.py, cost.py                                   (Task 8)
    prompts.py, research.py                           (Task 9)
    writer.py, assemble.py                            (Task 10)
    diffreport.py                                     (Task 11)
    pipeline.py, cli.py                               (Task 12)
  tests/  test_*.py e tests/fixtures/
.github/workflows/ci.yml                    (Task 13)
.github/workflows/route-pipeline.yml        (Task 14)
```

Todos os testes Python rodam com `uv run --project pipeline pytest pipeline/tests -q`, e os Rust com `cargo test --manifest-path app/src-tauri/Cargo.toml`.

---

### Task 1: Contrato da rota e `altAreaIds` no app

**Files:**
- Create: `contract/route.schema.json`, `contract/areas.schema.json`, `contract/examples/route-min.json`, `contract/examples/route-full.json`, `app/src-tauri/tests/fixtures/route-sample.json`, `app/src-tauri/tests/fixtures/areas-sample.json` (cópias exatas dos `data/*.json` atuais)
- Modify: `app/src-tauri/src/route.rs`, `app/src-tauri/src/state.rs:97-103`, `app/src-tauri/src/core.rs:193-197`

**Interfaces:**
- Produces (JSON Schema draft 2020-12; todo objeto com `additionalProperties: false`):
  - `route.schema.json`:
    - **raiz:** `gameVersion`, `generatedAt` (strings), `sources[]` e `acts[]` obrigatórios; `excluded[]` opcional.
    - **`sources[]`:** `{id, name, url, license}`, todas strings.
    - **`acts[]`:** `minItems 1`; cada item é `{act: inteiro 1–6, zones: array com minItems 1}`.
    - **visita:** `{areaId: string, skippable: bool, steps: array com minItems 1}` obrigatórios; `tips[]` e `altAreaIds[]` (strings) opcionais.
    - **passo:** `{text: string minLength 1, kind: enum ["move","waypoint","quest","boss","buff","trial","info"], optional: bool, sources: array de strings com minItems 1}`.
    - **dica:** `{text, kind: enum ["vendor","crafting","info"], sources minItems 1}`.
    - **`excluded[]`:** `{act: inteiro 1–6, areaId: string, reason: string minLength 1}`.
  - `areas.schema.json`: array de `{id: string, name: string minLength 1, act: inteiro 1–6, level: inteiro ≥0, isTown: bool, hasWaypoint: bool}`.
  - `route-min.json`: só os campos obrigatórios (um ato, uma visita `G1_1`, um passo, sem `tips`, `altAreaIds` nem `excluded`). `route-full.json`: dois atos; uma visita `G2_3` com `"altAreaIds": ["G2_3a","G2_3s"]`; uma visita com `tips`; `excluded` com uma entrada.
  - `route.rs`:
    - `Visit` ganha `#[serde(default)] pub alt_area_ids: Vec<String>` (JSON `altAreaIds`) e `impl Visit { pub fn matches(&self, id: &str) -> bool }`, que é verdadeiro se `area_id == id` ou se algum alt for igual.
    - `#[cfg(test)] pub(crate) fn load_sample() -> (Route, Areas)` lê as fixtures `route-sample.json` e `areas-sample.json` com `include_str!("../tests/fixtures/…")`.
    - O campo `excluded` não entra nos tipos Rust (o serde ignora campos desconhecidos).

- [ ] **Step 1: Escrever os schemas, os exemplos e as fixtures** conforme Interfaces. Os exemplos usam ids reais (`G1_1`, `G2_3`) e textos curtos inventados.
- [ ] **Step 2: Testes que falham** em `route.rs` (os quatro testes atuais passam a usar `load_sample()` e ganham o prefixo `sample_`):

```rust
#[test] fn contract_min_example_parses() { let r = parse_route(include_str!("../../../contract/examples/route-min.json")).unwrap(); assert_eq!(r.visits().len(), 1); assert!(r.visits()[0].1.tips.is_empty()); }
#[test] fn contract_full_example_parses_alt_ids() { let r = parse_route(include_str!("../../../contract/examples/route-full.json")).unwrap(); let v = r.visits().into_iter().find(|(_, v)| v.area_id == "G2_3").unwrap().1; assert!(v.matches("G2_3s")); assert!(!v.matches("G2_4_1")); }
#[test] fn embedded_data_is_consistent() { let (r, a) = load_embedded(); assert!(!r.acts.is_empty()); for act in &r.acts { assert!(!act.zones.is_empty(), "ato {} vazio", act.act); } for (act, v) in r.visits() { let info = a.get(&v.area_id).unwrap_or_else(|| panic!("{} sem área", v.area_id)); assert_eq!(info.act, act, "{}", v.area_id); for alt in &v.alt_area_ids { assert!(a.get(alt).is_some(), "{alt}"); } } }
```

  Em `state.rs`, um teste novo com a mesma montagem JSON dos testes existentes, mas com uma visita `{"areaId":"G2_3","altAreaIds":["G2_3a"],…}`:

```rust
#[test] fn alt_area_id_moves_cursor_to_visit() { /* rota: G1_1, G2_3(alt G2_3a); áreas incluem G2_3a */ t.apply(&area_ev("G2_3a"), &r, &a); assert_eq!(t.cursor(), c(1, 0)); assert_eq!(t.view(&r, &a).off_route, None); }
```

  (Use os helpers `area_ev` e `c` e o acesso à view que os testes de `state.rs` já usam; o nome real do campo "fora da rota" na view é o que o `state.rs` já expõe.)
- [ ] **Step 3: Rodar e ver falhar.** `cargo test --manifest-path app/src-tauri/Cargo.toml`. Expected: erro de compilação (`alt_area_ids`, `matches` e `load_sample` não existem).
- [ ] **Step 4: Implementar.** Faça o que está em Interfaces. Em `state.rs:102`, troque `v.area_id == *area_id` por `v.matches(area_id)`. Em `core.rs`, os testes passam a usar `crate::route::load_sample()` no lugar de `load_embedded()`.
- [ ] **Step 5: Rodar e ver passar.** Expected: todos os testes Rust PASS (73 antigos + 4 novos = 77).
- [ ] **Step 6: Commit.** `git add contract app/src-tauri && git commit -m "feat: contrato da rota em JSON Schema e altAreaIds para variantes de área"`

### Task 2: Projeto `pipeline/`, configuração, fontes e HTTP

**Files:**
- Create: `pipeline/pyproject.toml` (via `uv init`), `pipeline/config.yaml`, `pipeline/sources.yaml`, `pipeline/src/poe2route/{__init__,paths,config,sources,fetch}.py`, `pipeline/tests/{conftest,test_config,test_fetch}.py`
- Modify: `.gitignore` (`pipeline/.venv/`, `pipeline/.cache/`, `pipeline/out/`, `__pycache__/`)

**Interfaces:**
- Produces:
  - `paths.repo_root() -> Path`: lida **a cada chamada**. Se a variável de ambiente `POE2ROUTE_ROOT` existir, usa ela (só nos testes); senão, sobe a partir de `__file__` até o diretório que contém `contract/` e `data/`.
  - Em `paths`, **funções** (não constantes de módulo) derivadas de uma raiz: `data_dir(root)`, `contract_dir(root)`, `pipeline_dir(root)`, `state_dir(root)` (`pipeline/state`), `cache_dir(root)` (`pipeline/.cache`) e `out_dir(root)` (`pipeline/out`), todas com `root: Path | None = None` (`None` = `repo_root()`). Nos textos abaixo, `PIPELINE_DIR`, `STATE_DIR`, `CACHE_DIR` e `OUT_DIR` são abreviações dessas funções.
  - `config.Config` (dataclass congelada), criado por `config.load_config(path: Path = PIPELINE_DIR / "config.yaml") -> Config`. Campos e valores de `config.yaml`:
    - `models: {research: "claude-sonnet-5-5", writer: "claude-sonnet-5-5"}`
    - `max_tokens: {research: 16000, writer: 32000}`
    - `effort: {research: "medium", writer: "medium"}`
    - `web_search: {tool_type: "web_search_20250305", max_uses: 15, blocked_domains: ["domistae.github.io"]}`
    - `max_research_turns: 8`
    - `budget_usd_per_run: 5.0`, `estimated_usd_per_act: 0.8`
    - `prices: {"claude-sonnet-5-5": {input: 2.0, output: 10.0, cache_read: 0.10}, "claude-opus-5-5": {input: 4.0, output: 20.0, cache_read: 0.20}, "claude-haiku-5-5": {input: 0.10, output: 0.50, cache_read: 0.01}}` (US$ por MTok; o `cache_read` do Haiku vale 0,01 = 10% da entrada, como no Opus; a confirmar na página de preços)
    - `web_search_usd_per_1000: 10.0`
    - `refusal_fallback: true`
    - `large_diff: {lines: 80, ratio: 0.3}`
    - `user_agent: "poe2-overlay-pipeline/0.1 (+https://github.com/gi2k15/poe2-overlay)"`
  - `sources.Source` (dataclass): `id, name, url, license, kind, acts: list[int], authoritative_for: list[str], game_version: str | None, domain: str`. É criado por `sources.load_sources(path=PIPELINE_DIR / "sources.yaml") -> dict[str, Source]`, que preserva a ordem do arquivo.
  - `fetch.Fetcher(cache_dir: Path, user_agent: str, transport: httpx.BaseTransport | None = None)`:
    - `get_text(url: str, params: dict | None = None) -> str`: GET novo, até 3 tentativas em timeout ou 5xx, `FetchError` em 4xx ou depois das tentativas. Grava a resposta em `cache_dir / sha256(url + params ordenados).txt`.
    - `get_json(url, params=None) -> Any`.
    - `cached_text(url, params=None) -> str | None`: só lê o cache.
  - `fetch.FetchError(Exception)`.
- `sources.yaml` (exato; licenças conforme verificado):

```yaml
- id: repoe
  name: RePoE (dados do jogo)
  url: https://repoe-fork.github.io/poe2/world_areas.json
  license: "MIT (repoe-fork/repoe); dados do jogo © Grinding Gear Games, usados só como fatos"
  kind: repoe_areas
  domain: repoe-fork.github.io
  authoritative_for: [move, waypoint]
- id: wiki
  name: poe2wiki
  url: https://www.poe2wiki.net
  license: CC BY-NC-SA 3.0
  kind: wiki_pages
  domain: poe2wiki.net
- id: domistae
  name: domistae/poe2-leveling
  url: https://github.com/domistae/poe2-leveling
  license: MIT
  kind: github_raw
  domain: github.com/domistae
  acts: [1, 2, 3, 4]
  game_version: "0.5.5"
- id: web
  name: guias públicos (links em cada passo)
  url: ""
  license: "só fatos, reescritos; links guardados"
  kind: web_search
  domain: ""
```

- [ ] **Step 1: Criar o projeto.** Da raiz: `uv init --package --name poe2route pipeline`, depois `uv add --project pipeline anthropic httpx jsonschema pyyaml` e `uv add --project pipeline --dev pytest`. Apagar o `main` de exemplo do template e declarar `[project.scripts] poe2route = "poe2route.cli:main"` (o `cli.py` vem na Task 12; até lá, um `main()` que só imprime a ajuda).
- [ ] **Step 2: Testes que falham** (`test_config.py`, `test_fetch.py`):

```python
def test_config_defaults():
    c = load_config()
    assert c.models["research"] == "claude-sonnet-5-5" and c.budget_usd_per_run == 5.0
    assert c.web_search["tool_type"] == "web_search_20250305"
    assert "domistae.github.io" in c.web_search["blocked_domains"]

def test_sources_have_license_and_domain():
    s = load_sources()
    assert list(s) == ["repoe", "wiki", "domistae", "web"]
    assert all(src.license for src in s.values())
    assert s["wiki"].license == "CC BY-NC-SA 3.0" and s["domistae"].acts == [1, 2, 3, 4]

def test_no_secret_in_repo_config():
    text = (PIPELINE_DIR / "config.yaml").read_text() + (PIPELINE_DIR / "sources.yaml").read_text()
    assert "sk-ant" not in text and "api_key" not in text.lower()

def test_get_text_caches_and_sends_user_agent(tmp_path):  # MockTransport conta chamadas e guarda o header User-Agent
    ...; assert f.get_text("https://x.test/a") == "ok"; assert seen_ua == ["poe2-overlay-pipeline/0.1 (+https://github.com/gi2k15/poe2-overlay)"]
    assert f.cached_text("https://x.test/a") == "ok"

def test_get_text_retries_5xx_then_succeeds(tmp_path): ...; assert calls == 3
def test_get_text_404_raises(tmp_path): with pytest.raises(FetchError): f.get_text("https://x.test/missing")
```

- [ ] **Step 3: Rodar e ver falhar.** `uv run --project pipeline pytest pipeline/tests -q`. Expected: ImportError.
- [ ] **Step 4: Implementar** `paths`, `config`, `sources` e `fetch` conforme Interfaces. Use `httpx.Client(transport=…, headers={"User-Agent": …}, timeout=30)` e consulte o Context7 para `httpx.MockTransport`. Entre as tentativas, espere 1 s; nos testes, injete `sleep=lambda s: None` como parâmetro opcional do `Fetcher`.
- [ ] **Step 5: Rodar e ver passar.**
- [ ] **Step 6: Commit.** `git add .gitignore pipeline && git commit -m "feat: projeto do pipeline com config, fontes e cliente HTTP"`

### Task 3: `areas.json` a partir do RePoE

**Files:**
- Create: `pipeline/src/poe2route/areas.py`, `pipeline/tests/test_areas.py`, `pipeline/tests/fixtures/world_areas.min.json`

**Interfaces:**
- Consumes: `Fetcher.get_json` (Task 2).
- Produces:
  - `REPOE_INDEX_URL = "https://repoe-fork.github.io/poe2/"`
  - `game_version(index_html: str) -> str`: extrai `X` de `<title>RePoE - PoE2 version X</title>`. Se não achar, `ValueError`.
  - `included(row: dict) -> bool`: verdadeiro quando todas as condições abaixo valem.
    - `1 <= row["act"] <= 6`.
    - `name` não é vazio e não começa com `[DNT`.
    - O id não termina em `_WorldMap` e não começa com `Hideout` nem com `MapHideout`.
    - O id casa `^G{act}_` ou o `parent_town` é exatamente `G{act}_town`.
  - `natural_key(id: str) -> list[tuple[int, int | str]]`: divide o id em trechos (`re.findall(r"\d+|\D+", id)`), com o dígito como `(0, int)` e o texto como `(1, str)`. Assim, `G1_1` < `G1_2` < `G1_10` < `G1_town` e `G2_3` < `G2_3a` < `G2_3s`.
  - `build_areas(world: dict[str, dict]) -> list[dict]`: linhas do `areas.json` (`{"id","name","act","level","isTown","hasWaypoint"}`, a partir de `area_level`, `is_town` e `has_waypoint`), só as `included`, ordenadas por `(act, natural_key(id))`.
  - `AreaGroup` (dataclass): `act: int, name: str, canonical: str, members: list[str]`.
  - `coverage_groups(world: dict) -> dict[int, list[AreaGroup]]`:
    - Entram as áreas `included`, que não são cidade e cujo id casa `^(G[1-6]_|Conquerors_)`.
    - As áreas são agrupadas por `(act, name, area_level)`.
    - O `canonical` é o membro com `has_waypoint`; se houver mais de um, ou nenhum, vale o id mais curto e, no empate, a ordem lexicográfica.
    - `members` traz todos os ids do grupo, com o `canonical` primeiro.
    - Depois do `canonical`, os outros membros saem ordenados por `natural_key`.
    - Os grupos de cada ato saem ordenados por `natural_key(canonical)`.
- Fixture: gere uma vez com o comando abaixo (fatos do jogo). Ela tem exatamente estes ids:
  - `G1_town`, `G1_1`, `G1_2`, `G1_WorldMap`;
  - `G2_3`, `G2_3a`, `G2_3s`, `G2_town`;
  - `Conquerors_ForestCamp`, `Conquerors_Village_Defence2`, `Conquerors_TownMapEzomyte`;
  - `Sanctum_1_Foyer_1`, `Abyss_Depths1`, `Abyss_Hub`;
  - `HideoutShoreline`, `MapHideoutShoreline_Claimable`;
  - `G4_6`, `ExpeditionSubArea_Kalguur_Act1`.

  Os campos são `id, name, act, area_level, is_town, has_waypoint, parent_town`.

  `mkdir -p /tmp/repoe && curl -sS -o /tmp/repoe/wa.json https://repoe-fork.github.io/poe2/world_areas.json`, e depois um `python3 -I -c` que filtre esses ids e campos e grave a fixture com `indent=1`.

- [ ] **Step 1: Gerar a fixture** como descrito acima.
- [ ] **Step 2: Testes que falham:**

```python
def test_build_areas_filters_and_maps_fields():
    rows = build_areas(load_fixture())
    assert [r["id"] for r in rows] == ["Conquerors_ForestCamp", "ExpeditionSubArea_Kalguur_Act1", "G1_1", "G1_2", "G1_town",
                                        "Abyss_Hub", "G2_3", "G2_3a", "G2_3s", "G2_town", "Sanctum_1_Foyer_1"]
    town = next(r for r in rows if r["id"] == "G1_town")
    assert town == {"id": "G1_town", "name": "Clearfell Encampment", "act": 1, "level": 15, "isTown": True, "hasWaypoint": True}

def test_excluded_kinds():
    ids = {r["id"] for r in build_areas(load_fixture())}
    for bad in ["G1_WorldMap", "Conquerors_Village_Defence2", "Conquerors_TownMapEzomyte", "Abyss_Depths1",
                "HideoutShoreline", "MapHideoutShoreline_Claimable", "G4_6"]:
        assert bad not in ids

def test_coverage_groups_merge_variants():
    g = coverage_groups(load_fixture())
    assert [(x.canonical, x.members) for x in g[1]] == [("Conquerors_ForestCamp", ["Conquerors_ForestCamp"]), ("G1_1", ["G1_1"]), ("G1_2", ["G1_2"])]
    assert [(x.canonical, x.members) for x in g[2]] == [("G2_3", ["G2_3", "G2_3a", "G2_3s"])]

def test_natural_key_order():
    assert sorted(["G1_town", "G1_10", "G1_2", "G1_1"], key=natural_key) == ["G1_1", "G1_2", "G1_10", "G1_town"]

def test_game_version():
    assert game_version("<html><title>RePoE - PoE2 version 1.0.0.5.2</title>") == "1.0.0.5.2"
```

- [ ] **Step 3: Rodar e ver falhar.**
- [ ] **Step 4: Implementar `areas.py`.**
- [ ] **Step 5: Rodar e ver passar.** Depois, uma conferência manual com os dados reais (sem teste): `uv run --project pipeline python -c "import json; from poe2route.areas import *; w=json.load(open('/tmp/repoe/wa.json')); print(len(build_areas(w)), sum(len(v) for v in coverage_groups(w).values()))"`. Expected: `154 119` (se o RePoE tiver mudado desde 17/12, anote os números novos no commit).
- [ ] **Step 6: Commit.** `git add pipeline && git commit -m "feat: areas.json e grupos de cobertura a partir do RePoE"`

### Task 4: Wiki, recompensas permanentes e texto do domistae

**Files:**
- Create: `pipeline/src/poe2route/wiki.py`, `pipeline/src/poe2route/rewards.py`, `pipeline/src/poe2route/htmltext.py`, `pipeline/tests/test_wiki.py`, `pipeline/tests/fixtures/wiki_quest.txt`, `wiki_rewards.txt`, `domistae_act.html` (todas **sintéticas**: mesma estrutura do original, conteúdo inventado, com nomes de área reais)

**Interfaces:**
- Consumes: `Fetcher` (Task 2).
- Produces:
  - `WIKI_API = "https://www.poe2wiki.net/api.php"`.
  - `fetch_wikitext(fetcher, page: str) -> str`: parâmetros `action=parse, page, prop=wikitext, format=json`; devolve `["parse"]["wikitext"]["*"]`. Se a resposta tiver `error`, `FetchError`.
  - `quest_section(text: str, act: int) -> str | None`: o trecho entre `<section begin=act{N} />` e `<section end=act{N} />`.
  - `rewards_section(text: str, act: int) -> str | None`: do cabeçalho `===Act {N}===` até o próximo cabeçalho de nível 2 ou 3.
  - `strip_wikitext(text: str) -> str`: `[[a|b]]` vira `b`, `[[a]]` vira `a`, `{{…}}` sai (com aninhamento), tags HTML e marcação de tabela (`{|`, `|-`, `|}`, `!`, `||`) saem, e os espaços são colapsados.
  - `rewards.Reward` (dataclass): `act: int, area_name: str, objective: str, reward: str`.
  - `rewards.parse_rewards(section: str, act: int) -> list[Reward]`: cada linha de tabela que começa com `| ` e tem `||` vira uma recompensa (área = primeira célula sem wikilink). Linhas seguintes que começam com `*` entram no `reward` daquela linha, separadas por `; `.
  - `htmltext.html_to_text(html: str) -> str`: texto visível com `html.parser` da stdlib, sem `<script>`, `<style>` e `<nav>`, com os espaços colapsados.
  - Páginas usadas por ato: `f"Act {n}"`, `"Quest"` (seção `act{n}`) e `"List of quest rewards"` (seção `Act {n}`). Domistae: `f"https://raw.githubusercontent.com/domistae/poe2-leveling/main/poe2_act{n}_guide.html"` só para `n` em `sources["domistae"].acts`.

- [ ] **Step 1: Fixtures sintéticas.**
  - `wiki_quest.txt`: duas seções (`act1` e `act2`) com `* {{Ql|Missão Inventada}}` e uma `(optional)`.
  - `wiki_rewards.txt`: os cabeçalhos `==Quest rewards==`, `===Act 1===`, `===Act 2===` e `==Legacy==`, com tabelas no formato verificado.
    - O Ato 1 tem duas linhas: `| [[Clearfell]] || Kill [[Boss Inventado]] || +10% to Cold Resistance` e `| [[The Riverbank]] || Talk to [[NPC Inventado]] || one of the following:` seguida de duas linhas `* opção A` e `* opção B`.
    - O Ato 2 tem uma linha: `| [[The Halani Gates]] || Open the gate || +2 Weapon Set Passive Skill Points`.
  - `domistae_act.html`: `<html><head><style>x{}</style><script>y()</script></head><body><nav>menu</nav><h2>Clearfell</h2><p>Texto inventado de teste.</p></body></html>`.
- [ ] **Step 2: Testes que falham:**

```python
def test_quest_section(): assert "Missão Inventada" in quest_section(load("wiki_quest.txt"), 1); assert quest_section(load("wiki_quest.txt"), 5) is None
def test_rewards_section_bounds(): s = rewards_section(load("wiki_rewards.txt"), 2); assert "===Act 1===" not in s and "Legacy" not in s
def test_rewards_section_missing_returns_none(): assert rewards_section(load("wiki_rewards.txt"), 5) is None
def test_parse_rewards():
    r = parse_rewards(rewards_section(load("wiki_rewards.txt"), 1), 1)
    assert r[0] == Reward(1, "Clearfell", "Kill Boss Inventado", "+10% to Cold Resistance")
    assert "; " in r[1].reward and len(r) == 2
def test_strip_wikitext(): assert strip_wikitext("[[Clearfell|Vila]] {{c|x|{{y}}}} <br> ''a''") == "Vila a"
def test_html_to_text(): assert html_to_text(load("domistae_act.html")) == "Clearfell Texto inventado de teste."
def test_fetch_wikitext_error_raises(): ...  # MockTransport devolve {"error": {"code": "missingtitle"}} → FetchError
```

- [ ] **Step 3: Rodar e ver falhar.**
- [ ] **Step 4: Implementar.** `strip_wikitext` remove `''` e `'''` (ênfase da wiki).
- [ ] **Step 5: Rodar e ver passar.**
- [ ] **Step 6: Commit.** `git add pipeline && git commit -m "feat: leitura das seções da wiki, recompensas permanentes e texto do domistae"`

### Task 5: Pacote por ato, hash incremental e estado

**Files:**
- Create: `pipeline/src/poe2route/snapshot.py`, `pipeline/src/poe2route/state.py`, `pipeline/tests/test_snapshot.py`

**Interfaces:**
- Consumes: `areas.included`, `wiki.*`, `rewards.parse_rewards`, `htmltext.html_to_text`, `Fetcher`, `Source`.
- Produces:
  - `ActBundle` (dataclass):
    - `act: int`;
    - `parts: dict[str, str]`, com as chaves `"repoe"`, `"wiki_act"`, `"wiki_quests"`, `"wiki_rewards"` e `"domistae"`. Uma parte ausente para o ato (seção inexistente, domistae fora dos Atos 1–4) **fica de fora** do dicionário, não vale `""`;
    - `rewards: list[Reward] | None` (`None` quando não há seção de recompensas);
    - `corpus: dict[str, str]`, o texto "limpo" de cada fonte para o detector de cópia. As chaves são as mesmas das `parts`, exceto `repoe`: para a wiki, `strip_wikitext(parte)`; para o domistae, a própria parte (já é `html_to_text`).
  - `normalize(text: str) -> str`: colapsa espaços e tira espaços nas pontas.
  - `repoe_part(world: dict, act: int) -> str`: JSON canônico (`sort_keys=True`, `separators=(",",":")`) da lista ordenada das áreas `included` do ato, com os campos `id,name,area_level,is_town,has_waypoint,parent_town,connections`.
  - `collect_bundles(fetcher, sources, world: dict) -> dict[int, ActBundle]`:
    - Busca cada página da wiki **uma vez**.
    - Os textos da wiki entram nas `parts` já recortados por ato e passados por `normalize`.
    - Para o `domistae`, a parte é o `html_to_text` da página do ato.
    - Qualquer `FetchError` propaga.
  - `part_hashes(bundle) -> dict[str, str]`: `sha256` hex de cada parte.
  - `state.State` (dataclass): `acts: dict[int, ActState]`; `ActState`: `hashes: dict[str,str], prompt_version: str, generated_at: str, model: str`. A versão do prompt fica **por ato**, para que um ato adiado ou com falha não force a regeneração dos outros.
  - `state.load_state(path=STATE_DIR / "state.json") -> State`: um arquivo ausente vira o estado vazio.
  - `state.save_state(state, path)`: JSON com `indent=2` e `sort_keys=True`.
  - `state.acts_to_regenerate(state, hashes: dict[int, dict[str,str]], prompt_version: str, force: set[int]) -> list[int]`: devolve, em ordem crescente, os atos que estão em `force`, que faltam em `state.acts`, cujos hashes diferem, ou cujo `ActState.prompt_version != prompt_version`.

- [ ] **Step 1: Testes que falham:**

```python
def test_repoe_part_is_canonical(): assert repoe_part(w, 1) == repoe_part(dict(reversed(list(w.items()))), 1)
def test_whitespace_only_change_keeps_hash(): assert part_hashes(b1) == part_hashes(b1_with_extra_spaces)
def test_collect_bundles_fetches_each_wiki_page_once(): ...  # MockTransport com fixtures sintéticas; conta chamadas por page
def test_domistae_only_for_listed_acts(): assert "domistae" in bundles[1].parts and "domistae" not in bundles[5].parts
def test_acts_to_regenerate_rules():
    st = State({1: ActState({"repoe": "a"}, "1", "t", "m"), 2: ActState({"repoe": "b"}, "1", "t", "m")})
    h = {1: {"repoe": "a"}, 2: {"repoe": "X"}, 3: {"repoe": "c"}}
    assert acts_to_regenerate(st, h, "1", set()) == [2, 3]
    assert acts_to_regenerate(st, h, "1", {1}) == [1, 2, 3]
    assert acts_to_regenerate(st, h, "2", set()) == [1, 2, 3]
    st.acts[1] = ActState({"repoe": "a"}, "2", "t", "m")
    assert acts_to_regenerate(st, h, "2", set()) == [2, 3]   # ato 1 já está na versão 2
def test_state_roundtrip(tmp_path): ...; assert load_state(p) == st
def test_missing_state_file_is_empty(tmp_path): assert load_state(tmp_path / "nope.json").acts == {}
```

- [ ] **Step 2: Rodar e ver falhar.**
- [ ] **Step 3: Implementar.** As chaves inteiras de `acts` viram strings no JSON e voltam a ser inteiras no `load_state`.
- [ ] **Step 4: Rodar e ver passar.**
- [ ] **Step 5: Commit.** `git add pipeline && git commit -m "feat: pacote de fontes por ato com hash incremental e estado"`

### Task 6: Marcações e detector de cópia literal

**Files:**
- Create: `pipeline/src/poe2route/markup.py`, `pipeline/src/poe2route/copycheck.py`, `pipeline/tests/test_markup.py`, `pipeline/tests/test_copycheck.py`

**Interfaces:**
- Produces:
  - `markup.MARKUP_KINDS = ("buff","quest","area","boss","trial","opcional","dica")` e `MARKUP_RE = re.compile(r"\{(buff|quest|area|boss|trial|opcional|dica):([^{}]+)\}")`, iguais aos de `app/src/markup.ts`.
  - `markup.invalid_markup(text: str) -> list[str]`: remove as marcações válidas; se sobrar `{` ou `}`, devolve os trechos problemáticos (lista vazia = ok).
  - `markup.tagged(text: str, kind: str) -> list[str]`: o conteúdo das marcações daquele tipo.
  - `copycheck.words(text: str) -> list[str]`: tira as marcações, mantendo o conteúdo; passa para minúsculas; troca tudo que não é letra ou dígito Unicode por espaço; divide.
  - `copycheck.find_copies(texts: list[tuple[str, str]], corpus: dict[str, str], n: int = 8) -> list[tuple[str, str, str]]`: para cada `(onde, texto)`, procura um n-grama de `n` palavras que também exista em algum documento do corpus. Devolve `(onde, nome_do_documento, trecho)`, com no máximo um achado por `(onde, documento)`.

- [ ] **Step 1: Testes que falham:**

```python
def test_kinds_match_frontend():
    ts = (repo_root() / "app/src/markup.ts").read_text()
    m = re.search(r"\\\{\(([a-z|]+)\):", ts)
    assert m, "não achei o regex MARKUP em app/src/markup.ts; atualize este teste junto com o markup.ts"
    assert tuple(m.group(1).split("|")) == MARKUP_KINDS
def test_invalid_markup(): assert invalid_markup("Mate {boss:X} e {foo:Y}") == ["{foo:Y}"]; assert invalid_markup("{area:A} ok") == []; assert invalid_markup("{boss:sem fim") != []
def test_tagged(): assert tagged("Vá a {area:Clearfell} e {area:Mud Burrow}", "area") == ["Clearfell", "Mud Burrow"]
def test_find_copies_hits_eight_words():
    corpus = {"wiki_act": "the player must make their way through the foul underground slums to the base"}
    hits = find_copies([("1/G5_2/0", "Siga: The player must make their way through the foul underground")], corpus)
    assert hits and hits[0][1] == "wiki_act"
def test_find_copies_ignores_seven_words(): assert find_copies([("x", "the player must make their way through")], corpus) == []
def test_markup_does_not_hide_copy(): assert find_copies([("x", "{area:the player must make} their way through the foul")], corpus)
```

- [ ] **Step 2: Rodar e ver falhar.**
- [ ] **Step 3: Implementar.** Monte o conjunto de n-gramas de cada documento do corpus uma vez por chamada.
- [ ] **Step 4: Rodar e ver passar.**
- [ ] **Step 5: Commit.** `git add pipeline && git commit -m "feat: checagem de marcações e detector de cópia literal"`

### Task 7: Validador da rota

**Files:**
- Create: `pipeline/src/poe2route/validate.py`, `pipeline/tests/test_validate.py`, `pipeline/tests/fixtures/route_valid.json` (Atos 1 e 2 coerentes com `world_areas.min.json`), `pipeline/tests/fixtures/facts_act1.json`, `facts_act2.json`

**Interfaces:**
- Consumes: `contract/route.schema.json` e `contract/areas.schema.json`, `AreaGroup`, `Reward`, `Source`, `markup`, `copycheck`.
- Produces:
  - `Issue` (dataclass congelada): `level: Literal["error","warning"]`, `act: int | None` (o ato a que o problema pertence; `None` se for global), `where: str` (ex.: `"ato 1 / G1_2 #2 / passo 3"`), `message: str` em pt-BR.
  - `source_domains(sources: list[str], registry: dict[str, Source]) -> set[str]`:
    - Um id do registro vira o `domain` dele (ids desconhecidos geram erro no validador).
    - Uma URL vira o host em minúsculas, sem `www.`.
    - URLs do GitHub (`github.com` e `raw.githubusercontent.com`) viram `github.com/<owner>`.
  - `validate_route(route: dict, areas_rows: list[dict], groups: dict[int, list[AreaGroup]] | None, rewards: dict[int, list[Reward] | None], facts: dict[int, list[dict]], registry: dict[str, Source], corpus: dict[int, dict[str,str]] | None) -> list[Issue]`.
    - As regras 3 a 9 valem **só para os atos presentes na rota**. Uma rota parcial (por exemplo, só o Ato 1) não é cobrada pela cobertura dos outros atos.
    - Com `groups is None`, a regra 4 não roda e gera um único `warning` "cobertura não conferida".
    - Um ato que falta em `rewards` conta como `None`.
    - Regras (todas erro, salvo indicação):
    1. O schema `route.schema.json` passa (`Draft202012Validator(...).iter_errors`, com `where = error.json_path`). Se houver erro de schema, devolve só esses erros.
    2. Os atos são 1–6, únicos e em ordem crescente, e cada um tem ≥1 visita.
    3. Todo `areaId` e todo `altAreaIds` existem em `areas_rows` com o mesmo `act` da visita. O `areaId` não é cidade.
    4. **Cobertura:** cada `AreaGroup` do ato tem uma visita cujo `areaId` ou `altAreaIds` cai em `members`, ou uma entrada em `excluded` (mesmo ato) com `areaId` em `members` e `reason` não vazio.
    5. **Marcações:** `invalid_markup` vazio em cada passo e dica; cada `{area:X}` tem `X` igual ao `name` de alguma linha de `areas_rows`.
    6. **Fontes de passo:** `len(source_domains) >= 2`, ou `kind in authoritative_for` de alguma fonte citada (hoje `repoe` → `move`/`waypoint`). **Fontes de dica:** sempre ≥2 domínios. Um id que não está no registro é erro.
    7. Toda URL citada no ato aparece em alguma lista `urls` de `facts[act]`.
    8. **Recompensas:** para cada `Reward` do ato, existe uma visita a uma área cujo `name == reward.area_name` com um passo que contém `{buff:`. Se `rewards[act] is None`, vira `warning` "Ato N sem tabela de recompensas na wiki; recompensas não conferidas".
    9. **Cópia literal:** para cada ato com `corpus` não `None` e `corpus.get(act)` não `None`, `find_copies` sobre todos os passos e dicas do ato; cada achado é um erro que mostra o trecho. Cada ato sem corpus gera um `warning` "detector de cópia não rodou no ato N (sem cache das fontes)".
  - `has_errors(issues) -> bool`.

- [ ] **Step 1: Fixtures.** `route_valid.json` usa as áreas da fixture do RePoE e casa com as recompensas da fixture sintética da Task 4. Defina esta fixture: o Ato 1 da `wiki_rewards.txt` tem as áreas **"Clearfell"** e **"The Riverbank"**, e o Ato 2 tem **"The Halani Gates"**.
  - **Ato 1:**
    - `G1_1`: passo 0 `move` com `["repoe"]`; passo 1 `buff` "Pegue {buff:recompensa inventada} em {area:The Riverbank}" com `["wiki", "https://a.example/x"]`.
    - `G1_2`: passo 0 `buff` "Mate o chefe → {buff:+10% resistência a frio}" com `["wiki", "https://a.example/x"]`; passo 1 `quest` com `["https://a.example/x", "https://b.example/y"]`. Uma dica `vendor` com `["https://a.example/x", "https://b.example/y"]`.
    - `Conquerors_ForestCamp`: `skippable: true`, um passo `optional: true` `quest` com duas URLs de domínios diferentes.
  - **Ato 2:** visita `G2_3` com `"altAreaIds":["G2_3a","G2_3s"]`: passo 0 `waypoint` com `["repoe"]`; passo 1 `buff` em {area:The Halani Gates} com `["wiki", "https://b.example/y"]`.
  - `excluded` vazio.
  - `facts_act1.json` e `facts_act2.json`: listas de fatos (`id`, `statement`, `kind`, `area`, `urls`) que contêm essas URLs.
  - Nos testes, `rewards = {1: parse_rewards(rewards_section(...,1),1), 2: parse_rewards(rewards_section(...,2),2)}` e `groups = coverage_groups(world_areas.min.json)`.
- [ ] **Step 2: Testes que falham** (cada teste "quebrado" parte de uma cópia profunda de `route_valid.json` com uma única alteração):

```python
def test_valid_route_has_no_errors(): assert not has_errors(run(valid))
def test_schema_error_short_circuits(): issues = run(drop(valid, "acts.0.zones.0.steps")); assert issues and all("steps" in i.message or "steps" in i.where for i in issues)
def test_unknown_area_id(): assert errors_with(run(set_area(valid, 0, 0, "G1_99")), "G1_99")
def test_area_from_other_act(): assert errors_with(run(set_area(valid, 0, 0, "G2_3")), "pertence ao ato 2")
def test_partial_route_only_checks_present_acts(): r = copy.deepcopy(valid); r["acts"] = r["acts"][:1]; assert not has_errors(run(r))
def test_town_as_visit_is_error(): assert errors_with(run(set_area(valid, 0, 0, "G1_town")), "cidade")
def test_missing_coverage_group(): assert errors_with(run(remove_visit(valid, 0, "Conquerors_ForestCamp")), "Conquerors_ForestCamp")
def test_excluded_with_reason_satisfies_coverage(): r = remove_visit(valid, 0, "Conquerors_ForestCamp"); r["excluded"] = [{"act": 1, "areaId": "Conquerors_ForestCamp", "reason": "conteúdo opcional"}]; assert not has_errors(run(r))
def test_alt_area_id_counts_for_coverage(): ...  # visita com areaId "G2_3a" (canonical G2_3) cobre o grupo
def test_unknown_area_name_in_markup(): assert errors_with(run(set_text(valid, 0, 0, 0, "Vá para {area:Lugar Inventado}")), "Lugar Inventado")
def test_invalid_markup_kind(): assert errors_with(run(set_text(valid, 0, 0, 0, "{foo:bar}")), "{foo:bar}")
def test_single_source_quest_step_is_error(): assert errors_with(run(set_step(valid, 0, 1, 0, kind="quest", sources=["https://a.example/x"])), "fontes")
def test_two_urls_same_domain_count_once(): assert errors_with(run(set_step(valid, 0, 1, 0, kind="quest", sources=["https://a.example/x", "https://www.a.example/y"])), "fontes")
def test_repoe_alone_ok_for_move(): assert not has_errors(run(valid))  # já coberto pela fixture; manter explícito com set_step kind="move", sources=["repoe"]
def test_url_not_in_facts(): assert errors_with(run(set_step(valid, 0, 1, 0, sources=["wiki", "https://inventado.example/z"])), "inventado.example")
def test_missing_reward_buff(): assert errors_with(run(set_text(valid, 0, 1, 0, "Mate o chefe.")), "Clearfell")
def test_missing_rewards_table_is_warning(): issues = run(valid, rewards={1: None, 2: None}); assert not has_errors(issues) and any(i.level == "warning" and "recompensas" in i.message for i in issues)
def test_copy_detected(): issues = run(set_text(valid, 0, 1, 1, "the player must make their way through the foul underground"), corpus={1: {"wiki_act": "the player must make their way through the foul underground slums"}}); assert errors_with(issues, "wiki_act")
def test_no_corpus_is_warning(): assert any(i.level == "warning" and "cópia" in i.message for i in run(valid, corpus=None))
def test_issue_carries_act(): assert all(i.act == 1 for i in run(set_area(valid, 0, 0, "G1_99")) if i.level == "error")
```

  (`run`, `drop`, `set_area`, `remove_visit`, `set_text`, `set_step` e `errors_with` são helpers locais do arquivo de teste. Os índices são `(ato, visita, passo)`, todos a partir de 0. `run(route, rewards=…, corpus=…)` usa por padrão as recompensas e os grupos das fixtures e `corpus={}`, ou seja, sem corpus para nenhum ato, só avisos.)
- [ ] **Step 3: Rodar e ver falhar.**
- [ ] **Step 4: Implementar `validate.py`.** As mensagens ficam em pt-BR e citam o id ou o trecho problemático, que é o que os testes conferem.
- [ ] **Step 5: Rodar e ver passar.**
- [ ] **Step 6: Commit.** `git add pipeline && git commit -m "feat: validador da rota com schema, cobertura, fontes, recompensas e cópia literal"`

### Task 8: Cliente do Claude, cliente falso e custo

**Files:**
- Create: `pipeline/src/poe2route/llm.py`, `pipeline/src/poe2route/cost.py`, `pipeline/tests/test_llm_cost.py`, `pipeline/tests/helpers.py`

`helpers.py` (usado pelas Tasks 8–12) constrói as respostas do `FakeClient`:
- `resp(content, stop, usage=None)`: `usage` padrão `{"input_tokens": 1000, "output_tokens": 100}`, `model` `"claude-sonnet-5-5"`;
- `text_resp(text, stop)`;
- `search_block_resp(urls, stop)`: um bloco `server_tool_use` mais um `web_search_tool_result` com `content` = lista de `{"type": "web_search_result", "url": u, "title": "t", "encrypted_content": "x"}`, e `usage` com `server_tool_use.web_search_requests = 1`;
- `record_resp(facts, stop)`: um bloco `tool_use` com `name` `"record_facts"`, `id` `"tu_1"` e `input` `{"facts": facts}`;
- `fact(statement, urls, kind="quest", area="")`.

**Interfaces:**
- Produces:
  - `llm.LLMResponse` (dataclass): `content: list[dict], stop_reason: str, usage: dict, model: str`.
  - `llm.LLMClient` (Protocol): `create(**params) -> LLMResponse`.
  - `llm.AnthropicClient(refusal_fallback: bool)`:
    - Usa `anthropic.Anthropic()`, que lê `ANTHROPIC_API_KEY` do ambiente.
    - `create` faz streaming e devolve `LLMResponse` com `message.model_dump(mode="json", exclude_none=True)`.
    - Se `refusal_fallback`, a chamada vai por `client.beta.messages.stream(..., betas=["server-side-fallback-2026-07-01"], fallbacks="default")`; senão, por `client.messages.stream(...)`. Nos dois casos, `.get_final_message()`.
    - **Antes de escrever, confira no Context7 o nome exato dos parâmetros `betas`/`fallbacks` no SDK Python.** Se o parâmetro não existir no SDK instalado, mande-o por `extra_body={"fallbacks": "default"}` com o mesmo beta.
  - `llm.FakeClient(responses: list[dict])`:
    - Cada `dict` tem `content`, `stop_reason`, `usage` e `model`.
    - `create` registra os `params` em `self.calls` e devolve a próxima resposta.
    - Quando as respostas acabam, `AssertionError("FakeClient sem respostas")`.
  - `cost.CostMeter(cfg: Config)`:
    - `add(model: str, usage: dict) -> float` soma e devolve o custo da chamada:
      - `input_tokens × input`, `output_tokens × output` e `cache_read_input_tokens × cache_read` (preços por MTok de `cfg.prices[model]`);
      - mais `server_tool_use.web_search_requests × web_search_usd_per_1000 / 1000`;
      - o `cache_creation_input_tokens` é cobrado como entrada.
      - Modelo sem preço no config: `KeyError` com a mensagem "preço do modelo X ausente em config.yaml".
    - `total: float`; `per_act: dict[int, float]`, preenchido pelo `act` passado em `add(..., act=N)`; `searches: int`.
    - `can_start_act() -> bool`: `total + cfg.estimated_usd_per_act <= cfg.budget_usd_per_run`.
    - `check() -> None` lança `BudgetExceeded` se `total >= cfg.budget_usd_per_run`.
  - `cost.BudgetExceeded(Exception)`.

- [ ] **Step 1: Testes que falham:**

```python
def test_cost_add_sonnet(): m = CostMeter(cfg); c = m.add("claude-sonnet-5-5", {"input_tokens": 1_000_000, "output_tokens": 100_000, "server_tool_use": {"web_search_requests": 10}}, act=1); assert c == pytest.approx(2.0 + 1.0 + 0.10); assert m.per_act[1] == pytest.approx(3.10) and m.searches == 10
def test_unknown_model_price(): with pytest.raises(KeyError, match="config.yaml"): CostMeter(cfg).add("claude-x", {"input_tokens": 1, "output_tokens": 1})
def test_budget_blocks_next_act(): m = CostMeter(cfg); m.add("claude-sonnet-5-5", {"input_tokens": 2_200_000, "output_tokens": 0}, act=1); assert m.total == pytest.approx(4.4); assert not m.can_start_act()
def test_check_raises_at_budget(): ...; with pytest.raises(BudgetExceeded): m.check()
def test_fake_client_records_and_exhausts(): f = FakeClient([text_resp("x", stop="end_turn")]); f.create(model="m", messages=[]); assert f.calls[0]["model"] == "m"; with pytest.raises(AssertionError): f.create()
def test_anthropic_client_reads_key_from_env_only(): src = inspect.getsource(llm); assert "api_key=" not in src
```

- [ ] **Step 2: Rodar e ver falhar.**
- [ ] **Step 3: Implementar.** Não há teste do `AnthropicClient` contra a rede; ele é exercitado só na Task 15.
- [ ] **Step 4: Rodar e ver passar.**
- [ ] **Step 5: Commit.** `git add pipeline && git commit -m "feat: cliente do Claude, cliente falso e medição de custo com teto"`

### Task 9: Pesquisa por ato (web search + `record_facts`)

**Files:**
- Create: `pipeline/src/poe2route/prompts.py`, `pipeline/src/poe2route/research.py`, `pipeline/tests/test_research.py`

**Interfaces:**
- Consumes: `LLMClient`, `CostMeter`, `Config`, `ActBundle`, `AreaGroup`.
- Produces:
  - `prompts.PROMPT_VERSION = "1"` (aumentar sempre que um prompt ou schema de saída mudar).
  - `prompts.RESEARCH_SYSTEM` e `prompts.WRITER_SYSTEM` (strings em inglês, mais confiáveis para o modelo; a saída pedida é pt-BR).
  - `research.RECORD_FACTS_TOOL`: `{"name": "record_facts", "description": …, "strict": True, "input_schema": …}`.
    - O schema é `{facts: [{statement: string, kind: enum ["reward","quest","boss","route","optional","trial","vendor","crafting","skip","other"], area: string, urls: [string]}]}`, todo objeto com `additionalProperties: false` e todos os campos em `required`.
    - `area` é o nome em inglês da área, ou `""`.
  - `research.Fact` (dataclass): `id: str` (`"F{act}-{n}"`, atribuído na ordem), `statement, kind, area: str, urls: list[str]`.
  - `research.normalize_url(u: str) -> str`: sem fragmento e sem `/` final; esquema e host em minúsculas.
  - `research.research_act(client, cfg, meter, act: int, bundle: ActBundle, groups: list[AreaGroup], area_names: dict[str,str], approved_act: dict | None) -> ResearchResult`.
  - `ResearchResult` (dataclass): `facts: list[Fact], seen_urls: set[str], dropped: int`.
- O `RESEARCH_SYSTEM` precisa dizer, como regras:
  1. Objetivo: fatos da campanha do Path of Exile 2 **versão 1.0 (lançada em 11/12/2026)** para o Ato N. Os tipos de fato são recompensas permanentes, missões, chefes, conteúdo opcional/pulável, Trials de Ascensão, dicas de vendor/crafting e ordem eficiente das zonas.
  2. Só registrar um fato que tenha apoio em ≥2 sites de domínios diferentes, com as duas URLs. Informação pré-1.0 (0.4/0.5, Interlúdios) só vale se uma fonte da 1.0 confirmar.
  3. `statement` em pt-BR, com palavras próprias, ≤30 palavras, nunca citação. Os nomes do jogo ficam em inglês.
  4. Registrar os fatos chamando `record_facts` (pode chamar várias vezes) e terminar com uma frase curta, sem mais buscas.
- A mensagem do usuário leva: o número do ato; as áreas do ato (canonical, nome, nível, waypoint); as recompensas da wiki do ato; a seção de missões (`bundle.parts["wiki_quests"]`); e, se existir, o texto aprovado do ato (`approved_act`), com a instrução "confirme ou corrija estes fatos; não repita buscas desnecessárias".
- Algoritmo do loop (o que o teste não determina):

```
messages = [user]; facts = []; seen = set()
tools = [{"type": cfg.web_search["tool_type"], "name": "web_search", "max_uses": cfg.web_search["max_uses"],
          "blocked_domains": cfg.web_search["blocked_domains"]}, RECORD_FACTS_TOOL]
for turn in range(cfg.max_research_turns):
    meter.check()
    r = client.create(model=cfg.models["research"], max_tokens=cfg.max_tokens["research"], system=RESEARCH_SYSTEM,
                      tools=tools, messages=messages, output_config={"effort": cfg.effort["research"]})
    meter.add(r.model, r.usage, act=act)
    for b in r.content:
        if b["type"] == "web_search_tool_result" and isinstance(b["content"], list): seen |= {normalize_url(x["url"]) for x in b["content"]}
        if b["type"] == "tool_use" and b["name"] == "record_facts": facts += b["input"]["facts"]
    messages.append({"role": "assistant", "content": r.content})
    if r.stop_reason == "pause_turn": continue
    if r.stop_reason == "tool_use":
        messages.append({"role": "user", "content": [{"type": "tool_result", "tool_use_id": b["id"], "content": f"ok: {len(b['input']['facts'])} fatos"}
                                                     for b in r.content if b["type"] == "tool_use" and b["name"] == "record_facts"]})
        continue
    break   # end_turn, max_tokens, refusal: usa o que já foi registrado
filtrar: em cada fato, manter só as urls com normalize_url ∈ seen; descartar o fato se len(validate.source_domains(urls, {})) < 2; dropped = descartados
```

- [ ] **Step 1: Testes que falham** (respostas do `FakeClient` montadas no teste como dicts):

```python
def test_collects_facts_across_pause_and_tool_use():
    fake = FakeClient([search_block_resp(["https://a.com/1", "https://b.com/2"], stop="pause_turn"),
                       record_resp([fact("Mate X em {area:Clearfell}", ["https://a.com/1", "https://b.com/2"])], stop="tool_use"),
                       text_resp("fim", stop="end_turn")])
    r = research_act(fake, cfg, CostMeter(cfg), 1, bundle, groups, names, None)
    assert [f.id for f in r.facts] == ["F1-1"] and r.dropped == 0 and len(fake.calls) == 3
    assert fake.calls[2]["messages"][-1]["content"][0]["type"] == "tool_result"
def test_unseen_urls_are_dropped(): ...  # fato cita https://c.com/9 não visto → sobra 1 domínio → dropped == 1, facts == []
def test_same_domain_twice_is_dropped(): ...  # https://a.com/1 e https://a.com/3 vistos → 1 domínio → descartado
def test_search_error_object_is_ignored(): ...  # bloco web_search_tool_result com content={"type":"web_search_tool_result_error","error_code":"max_uses_exceeded"} não quebra
def test_stops_at_max_turns(): ...  # 8 respostas pause_turn → exatamente cfg.max_research_turns chamadas
def test_request_shape(): ...  # calls[0]: tools[0]["type"] == "web_search_20250305", tools[0]["blocked_domains"] == ["domistae.github.io"], tools[1]["strict"] is True, "output_config" sem "format"
def test_budget_exceeded_propagates(): ...  # meter já no teto → BudgetExceeded antes da primeira chamada
```

- [ ] **Step 2: Rodar e ver falhar.**
- [ ] **Step 3: Implementar `prompts.py` e `research.py`.**
- [ ] **Step 4: Rodar e ver passar.**
- [ ] **Step 5: Commit.** `git add pipeline && git commit -m "feat: pesquisa por ato com web search e registro de fatos com duas fontes"`

### Task 10: Redação do ato e montagem da rota

**Files:**
- Create: `pipeline/src/poe2route/writer.py`, `pipeline/src/poe2route/assemble.py`, `pipeline/tests/test_writer_assemble.py`

**Interfaces:**
- Consumes: `Fact`, `AreaGroup`, `Reward`, `Source`, `LLMClient`, `CostMeter`, `prompts.WRITER_SYSTEM`.
- Produces:
  - `writer.ACT_DRAFT_SCHEMA`: `{zones: [{areaId, skippable, steps: [{text, kind, optional, sources: [string]}], tips: [{text, kind, sources}]}], excluded: [{areaId, reason}]}`. Usa os mesmos enums de `kind` do contrato, com `additionalProperties: false` e todos os campos em `required` (`tips` e `excluded` podem vir vazios). Nos `sources` do rascunho, só ids de fato (`F1-3`) ou ids do registro (`repoe`, `wiki`, `domistae`).
  - `writer.WriterError(Exception)`.
  - `writer.write_act(client, cfg, meter, act, groups, area_rows_act: list[dict], rewards: list[Reward] | None, facts: list[Fact], approved_act: dict | None) -> dict`:
    - Uma chamada `client.create(model=cfg.models["writer"], max_tokens=cfg.max_tokens["writer"], system=WRITER_SYSTEM, messages=[user], output_config={"format": {"type": "json_schema", "schema": ACT_DRAFT_SCHEMA}, "effort": cfg.effort["writer"]})`.
    - Se `stop_reason != "end_turn"`, `WriterError` com o `stop_reason`.
    - Faz o `json.loads` do primeiro bloco `text`; se a decodificação falhar, `WriterError`.
    - A mensagem do usuário é `json.dumps(payload, ensure_ascii=False, indent=1)` (separadores padrão, então aparece `"approvedAct": null`). O `payload` tem `act`, `areas` (`id`, `name`, `level`, `hasWaypoint`), `coverageGroups` (`canonical`, `members`, `name`), `rewards` (`area_name`, `objective`, `reward`, ou `null`), `facts` (`id`, `statement`, `kind`, `area`, sem URLs) e `approvedAct` (ou `null`).
  - O `WRITER_SYSTEM` precisa dizer, como regras:
    1. pt-BR, frases curtas no imperativo, com no máximo 140 caracteres por passo.
    2. Nomes do jogo em inglês, dentro das marcações. `{area:X}` usa exatamente um `name` de `areas`. Explica o uso de `buff`, `quest`, `boss`, `trial`, `opcional` e `dica`, que são os únicos tipos válidos.
    3. A ordem das visitas é a da jogada real (ida e volta repetem a área). O `areaId` de cada visita é sempre um `canonical`.
    4. Cada grupo de cobertura aparece numa visita ou em `excluded`, com motivo em pt-BR. Conteúdo opcional (`Conquerors`, side areas) entra com `skippable: true` e passos `optional: true`.
    5. Todo passo cita ≥2 fontes de sites distintos (ids de fato) ou, se for `move`/`waypoint`, pode citar só `repoe`. Recompensa da tabela da wiki cita `wiki` e um fato. Dica cita ≥2 fatos. Nunca invente um id.
    6. Use só os fatos e os dados fornecidos; não copie texto de guias.
    7. Se houver `approvedAct`, reproduza **sem nenhuma alteração** cada visita e passo cujos fatos continuam válidos. Mude só o que um fato novo ou diferente exige, e não reescreva por estilo.
  - `assemble.resolve_sources(draft: dict, facts: list[Fact], registry) -> dict`: troca cada `F…` pelas URLs daquele fato (sem duplicar, mantendo a ordem). Ids do registro ficam como estão. Id de fato inexistente: `WriterError`.
  - `assemble.add_alt_ids(zones: list[dict], groups: list[AreaGroup]) -> list[dict]`: para cada visita cujo `areaId` seja o `canonical` de um grupo com mais de um membro, põe `altAreaIds` com os outros membros.
  - `assemble.assemble_route(previous: dict | None, new_acts: dict[int, dict], registry, game_version: str, generated_at: str) -> dict`:
    - Os atos novos substituem os do `previous` e os outros são copiados dele. Um `previous` com `generatedAt == "exemplo-manual"` conta como `None`.
    - Os atos saem ordenados.
    - `excluded`: entradas de `previous["excluded"]` dos atos copiados, mais as dos atos novos (cada uma com o campo `act`), ordenadas por `(act, areaId)`. Sem nenhuma entrada, o campo é omitido.
    - `sources` traz as entradas do registro (`id`, `name`, `url`, `license`), na ordem do `sources.yaml`, de cada id citado em algum passo ou dica, mais a `web` se houver alguma URL.
    - `gameVersion` = `game_version` e `generatedAt` = `generated_at` (ISO 8601 UTC, informado por quem chama).

- [ ] **Step 1: Testes que falham:**

```python
def test_write_act_request_and_parse():
    fake = FakeClient([text_resp(json.dumps(draft), stop="end_turn")])
    out = write_act(fake, cfg, CostMeter(cfg), 1, groups, rows, rewards, facts, None)
    assert out == draft
    p = fake.calls[0]; assert p["output_config"]["format"]["type"] == "json_schema" and "tools" not in p
    assert '"approvedAct": null' in p["messages"][0]["content"]
def test_write_act_max_tokens_raises(): with pytest.raises(WriterError, match="max_tokens"): write_act(FakeClient([text_resp("{", stop="max_tokens")]), ...)
def test_write_act_bad_json_raises(): with pytest.raises(WriterError): write_act(FakeClient([text_resp("não é json", stop="end_turn")]), ...)
def test_draft_schema_is_structured_output_safe():
    def walk(s):
        if s.get("type") == "object": assert s.get("additionalProperties") is False and set(s["required"]) == set(s["properties"])
        for v in s.get("properties", {}).values(): walk(v)
        if "items" in s: walk(s["items"])
    walk(ACT_DRAFT_SCHEMA)
def test_resolve_sources(): z = resolve_sources(draft_with(["F1-1", "repoe", "F1-1"]), facts, reg); assert step0(z)["sources"] == ["https://a.com/1", "https://b.com/2", "repoe"]
def test_unknown_fact_id_raises(): with pytest.raises(WriterError, match="F1-99"): resolve_sources(draft_with(["F1-99"]), facts, reg)
def test_add_alt_ids(): assert add_alt_ids([{"areaId": "G2_3", ...}], groups2)[0]["altAreaIds"] == ["G2_3a", "G2_3s"]
def test_assemble_keeps_unchanged_acts_and_drops_sample():
    prev = {"generatedAt": "2026-12-01T00:00:00Z", "acts": [act(1), act(2)], ...}
    r = assemble_route(prev, {2: new_act2}, reg, "1.0.0.5.2", "2026-12-17T00:00:00Z")
    assert r["acts"][0] == act(1) and r["acts"][1]["zones"] == new_act2["zones"] and r["gameVersion"] == "1.0.0.5.2"
    assert assemble_route({"generatedAt": "exemplo-manual", "acts": [act(1)]}, {2: new_act2}, reg, "v", "t")["acts"] == [ {"act": 2, "zones": new_act2["zones"]} ]
def test_assemble_sources_registry_order(): r = assemble_route(None, {1: act_citing(["wiki", "repoe", "https://a.com/1"])}, reg, "v", "t"); assert [s["id"] for s in r["sources"]] == ["repoe", "wiki", "web"]
def test_assemble_excluded_has_act(): ...; assert r["excluded"] == [{"act": 1, "areaId": "Conquerors_ForestCamp", "reason": "opcional"}]
def test_assemble_keeps_excluded_of_copied_acts(): prev = {..., "acts": [act(1)], "excluded": [{"act": 1, "areaId": "X", "reason": "r"}]}; r = assemble_route(prev, {2: new_act2}, reg, "v", "t"); assert {"act": 1, "areaId": "X", "reason": "r"} in r["excluded"]
```

- [ ] **Step 2: Rodar e ver falhar.**
- [ ] **Step 3: Implementar.** Fluxo de um ato na Task 12: `draft = write_act(...)`, depois `zones = add_alt_ids(resolve_sources(draft, ...)["zones"], groups)` e `excluded = draft["excluded"]`; os atos vão para `assemble_route` como `{act: {"zones": zones, "excluded": excluded}}` (o `excluded` sai do ato e vai para a raiz).
- [ ] **Step 4: Rodar e ver passar.**
- [ ] **Step 5: Commit.** `git add pipeline && git commit -m "feat: redação do ato com saída estruturada e montagem incremental da rota"`

### Task 11: Diff legível e corpo do PR

**Files:**
- Create: `pipeline/src/poe2route/diffreport.py`, `pipeline/tests/test_diffreport.py`

**Interfaces:**
- Produces:
  - `act_lines(act: dict | None) -> list[str]`: uma linha por passo e por dica, no formato `"{areaId} #{índice da visita}: {texto}"` (dicas com o prefixo `dica: `).
  - `ActDiff` (dataclass): `act: int, added: int, removed: int, lines: list[str]` (saída do `difflib.unified_diff` sem cabeçalho), `previous_total: int`.
  - `diff_act(old: dict | None, new: dict | None, act: int) -> ActDiff`.
  - `is_large(diffs: list[ActDiff], cfg) -> bool`: verdadeiro se for a primeira geração de algum ato (`previous_total == 0` e `added > 0`), se `sum(added + removed) > cfg.large_diff["lines"]`, ou se algum ato com `previous_total > 0` tiver `(added + removed) / previous_total > cfg.large_diff["ratio"]`.
  - `RunSummary` (dataclass, todos os campos com padrão): `game_version: str = ""`, `regenerated: list[int]`, `failed: dict[int, str]`, `deferred: list[int]`, `dropped_facts: dict[int, int]`, `cost_total: float = 0.0`, `cost_per_act: dict[int, float]`, `searches: int = 0`, `warnings: list[Issue]`, `areas_changed: bool = False` (listas e dicts com `field(default_factory=…)`).
  - `render_pr_body(summary: RunSummary, diffs: list[ActDiff], large: bool) -> str`: markdown em pt-BR, nesta ordem:
    1. Título `## Rota gerada para a versão {game_version}`.
    2. Se `large`, o aviso `> [!WARNING]` "Diff grande: revisar com cuidado".
    3. Lista dos atos regenerados, com falhas (ato: motivo) e atos adiados pelo teto.
    4. Custo total e por ato em US$ (2 casas) e o número de buscas.
    5. Avisos do validador.
    6. Fatos descartados por ato.
    7. Para cada ato, um bloco `<details><summary>Ato N: +A −R</summary>` com o diff num bloco de código `diff`.
    8. Uma linha final dizendo que nenhum texto de guia foi copiado e que as fontes estão em `sources` do `route.json`.

- [ ] **Step 1: Testes que falham:**

```python
def test_diff_counts(): d = diff_act(act_with(["a", "b"]), act_with(["a", "c"]), 1); assert (d.added, d.removed, d.previous_total) == (1, 1, 2)
def test_first_generation_is_large(): assert is_large([diff_act(None, act_with(["a"]), 1)], cfg)
def test_small_change_not_large(): assert not is_large([diff_act(act_with(list("abcdefghij")), act_with(list("abcdefghiX")), 1)], cfg)
def test_ratio_triggers_large(): assert is_large([diff_act(act_with(list("abcd")), act_with(list("abXY")), 1)], cfg)
def test_pr_body_sections():
    body = render_pr_body(summary(failed={3: "max_tokens"}, deferred=[5, 6]), [diff_act(None, act_with(["a"]), 1)], True)
    assert "[!WARNING]" in body and "Ato 3: max_tokens" in body and "Atos adiados pelo teto: 5, 6" in body and "```diff" in body
```

- [ ] **Step 2: Rodar e ver falhar.**
- [ ] **Step 3: Implementar.**
- [ ] **Step 4: Rodar e ver passar.**
- [ ] **Step 5: Commit.** `git add pipeline && git commit -m "feat: diff legível por ato e corpo do PR com custo e avisos"`

### Task 12: Orquestração e CLI (`poe2route run` e `validate`)

**Files:**
- Create: `pipeline/src/poe2route/pipeline.py`, `pipeline/src/poe2route/cli.py`, `pipeline/tests/test_pipeline.py`, `pipeline/tests/test_contract.py`

**Interfaces:**
- Consumes: tudo das Tasks 2–11.
- Produces:
  - `pipeline.RunResult` (dataclass): `changed: bool, large: bool, summary: RunSummary, errors: list[Issue]`.
  - `pipeline.run_pipeline(root: Path, cfg: Config, fetcher: Fetcher, client: LLMClient | None, acts: set[int], force: bool, dry_run: bool, now: str) -> RunResult`. O algoritmo:
    1. Carrega as fontes e o estado, mais o `data/route.json` e o `data/areas.json` atuais.
    2. Busca o `world_areas.json` e o título do RePoE (`game_version`) e faz o `collect_bundles`. Qualquer `FetchError` propaga, **antes** de qualquer chamada ao Claude e de qualquer escrita.
    3. Calcula `rows = build_areas(world)`, `groups = coverage_groups(world)`, `hashes` por ato e `todo = acts_to_regenerate(state, hashes, PROMPT_VERSION, force_set)`. O `force_set` é `acts` se `acts` não for vazio; senão, `{1..6}` se `force`; senão, vazio. Se `acts` não for vazio, `todo` fica restrito a `acts`.
    4. Se `dry_run`, devolve sem chamar o Claude (`summary.regenerated = todo`), sem gravar nada em `data/`, `pipeline/state/` nem `pipeline/out/`.
    5. `approved(act)` é o ato correspondente do `data/route.json` atual, ou `None` se a rota for a de exemplo (`generatedAt == "exemplo-manual"`) ou não tiver o ato. Ele é passado a `research_act` e a `write_act`.
    6. Para cada ato em `todo`, em ordem:
       - Se `not meter.can_start_act()`, o ato vai para `deferred`.
       - Senão, roda `research_act`, depois `write_act`, `resolve_sources` e `add_alt_ids`, e valida uma rota com **só esse ato** (`assemble_route(None, {act: …}, …)`), usando `validate_route(..., corpus={act: bundle.corpus})`.
       - Se `BudgetExceeded`, o ato vai para `deferred` e o laço para (os atos restantes também vão para `deferred`).
       - Se `WriterError` ou o validador acusar um erro, o ato vai para `failed[act]` com o motivo (a primeira mensagem de erro) e mantém a versão anterior.
       - Se der certo, entra em `new_acts` e `facts[act]`.
    7. Se `new_acts` não for vazio, monta a rota final com `assemble_route(route_atual, new_acts, …)` e valida a rota inteira. Os fatos vêm de `pipeline/state/facts/act-N.json`, com os novos substituindo os antigos, e o corpus só dos atos novos.
       - Erros de atos em `new_acts` não deveriam ocorrer (já passaram no passo 6). Se ocorrerem, vão para `errors`.
       - Erros com `act` fora de `new_acts` (atos antigos mantidos que agora reprovam, por exemplo porque uma área sumiu) viram **avisos** no PR.
    8. Se `errors` não for vazio, grava só `pipeline/out/` e devolve, sem tocar em `data/` nem em `pipeline/state/`.
    9. `changed` = `new_acts` não vazio **ou** `rows` difere do `areas.json` atual.
    10. Se `changed`:
        - grava `data/areas.json` (JSON com `indent=2`, `ensure_ascii=False` e `\n` no fim);
        - **só se `new_acts` não for vazio**, grava também `data/route.json` (mesmo formato, `generatedAt = now`), `pipeline/state/facts/act-N.json` dos atos novos (`id`, `statement`, `kind`, `area` e `urls` dos fatos) e o `state.json`, em que só os atos novos ganham `hashes`, `prompt_version`, `generated_at` e o modelo de redação.
    11. Sempre (fora do `dry_run`) grava `pipeline/out/meta.json` (`{"changed": bool, "large": bool, "cost_usd": float}`), `pipeline/out/pr-body.md` e `pipeline/out/report.md` (as issues). Devolve.
  - `cli.main(argv=None) -> int` (via `argparse`):
    - `poe2route run [--acts 1,3] [--force] [--dry-run]`:
      - Cria o `Fetcher(CACHE_DIR / "http", cfg.user_agent)` e o `AnthropicClient(cfg.refusal_fallback)`; com `--dry-run`, o cliente é `None` e não há chave.
      - `now = datetime.now(UTC)` em ISO, com `Z`.
      - Imprime o corpo do PR.
      - Código de saída: 1 se houver `errors`, 2 se houver `FetchError` (a mensagem vai para o stderr) e 0 nos outros casos.
      - Com `GITHUB_OUTPUT` definido, acrescenta `changed=true|false` e `large=true|false`.
    - `poe2route validate [--offline]`:
      - Valida o `data/route.json` atual com áreas, grupos e recompensas **da última coleta em cache** (`fetcher.cached_text`), mais os fatos commitados.
      - Com `--offline`, ou sem cache: as áreas saem de `data/areas.json`; os grupos de cobertura saem do `world_areas.json` em cache, ou a cobertura é pulada com aviso; as recompensas ficam `None`; o corpus fica `None`.
      - Uma rota com `generatedAt == "exemplo-manual"` imprime "rota de exemplo; nada a validar" e sai com 0.
      - Sai com 1 se houver erro.

- [ ] **Step 1: Testes que falham** (`test_pipeline.py`). Montagem comum:
  - Copie `contract/`, `pipeline/config.yaml` e `pipeline/sources.yaml` para um `tmp_path` com um `data/` de exemplo.
  - O `Fetcher` usa `MockTransport`, que serve as fixtures das Tasks 3 e 4 por URL: RePoE, o título do RePoE, `api.php` por `page` e o raw do domistae.
  - O `FakeClient` é roteirizado. Use `acts={1}` para manter o roteiro curto. `fake_for_act1()` devolve, nesta ordem:
    1. `search_block_resp(["https://a.example/x", "https://b.example/y"], stop="pause_turn")`;
    2. `record_resp([...], stop="tool_use")` com os fatos de `facts_act1.json` (Task 7);
    3. `text_resp("fim", stop="end_turn")`;
    4. `text_resp(json.dumps(draft_act1), stop="end_turn")`. O `draft_act1` é o Ato 1 de `route_valid.json` (Task 7) no formato do rascunho: fontes como ids de fato (`F1-1`, `F1-2`) ou do registro, e `excluded: []`.
  - O MockTransport serve, na página `List of quest rewards`, a `wiki_rewards.txt` da Task 4. Assim, o validador cobra as recompensas de "Clearfell" e "The Riverbank", que o `draft_act1` cumpre.
  - Helper `seed_state(root, fetcher, acts)`: grava no `state.json` os hashes atuais (`part_hashes` dos bundles coletados) e o `PROMPT_VERSION` dos atos dados. Use-o para que só os atos sob teste estejam "mudados".

```python
def test_end_to_end_first_run_writes_everything(tmp_path):
    res = run_pipeline(root, cfg, fetcher, fake_for_act1(), {1}, False, False, "2026-12-17T00:00:00Z")
    assert res.changed and res.large and not res.errors
    route = json.loads((root / "data/route.json").read_text()); assert route["acts"][0]["act"] == 1 and route["gameVersion"] == "1.0.0.5.2"
    assert (root / "pipeline/state/facts/act-1.json").exists() and load_state(root / "pipeline/state/state.json").acts[1].hashes
def test_second_run_without_changes_calls_nothing(tmp_path):
    run_pipeline(... first, acts={1} ...); seed_state(root, fetcher, {2, 3, 4, 5, 6}); fake2 = FakeClient([])
    res = run_pipeline(root, cfg, fetcher, fake2, set(), False, False, "2026-12-18T00:00:00Z")
    assert not res.changed and fake2.calls == [] and json.loads((root / "pipeline/out/meta.json").read_text())["changed"] is False
def test_fetch_failure_aborts_before_llm(tmp_path): ...  # MockTransport 500 para api.php → FetchError; FakeClient sem chamadas; data/route.json inalterado (bytes iguais)
def test_failed_act_keeps_previous_version(tmp_path): ...  # writer devolve stop_reason "max_tokens" → summary.failed == {1: …}; data/route.json com bytes iguais aos de antes; state sem ato 1
def test_old_act_failing_new_rules_is_warning(tmp_path): ...  # 1ª execução grava o ato 1; seed_state dos atos 3–6; a rota do ato 1 é editada à mão para citar uma área inexistente; a 2ª execução com acts={2} (roteiro do ato 2) grava o ato 2, e o problema do ato 1 aparece em summary.warnings
def test_budget_defers_remaining_acts(tmp_path): ...  # cfg com budget 0.5 e estimated 0.8 → acts {1,2} vão para deferred, nenhuma chamada; data/route.json inalterado
def test_dry_run_writes_nothing(tmp_path): ...  # client None; res.summary.regenerated == [1]; data/, pipeline/state/ e pipeline/out/ inalterados
def test_cli_validate_sample_route_is_noop(tmp_path, capsys): assert main(["validate", "--offline"]) == 0  # com repo_root apontando para um tmp com a rota de exemplo
```

  E em `test_contract.py`:

```python
def test_contract_schemas_are_valid(): Draft202012Validator.check_schema(load("route.schema.json")); Draft202012Validator.check_schema(load("areas.schema.json"))
def test_contract_examples_validate(): for ex in ["route-min.json", "route-full.json"]: assert not list(Draft202012Validator(load("route.schema.json")).iter_errors(load_example(ex)))
def test_generated_data_matches_contract():
    route = json.loads((repo_root() / "data/route.json").read_text()); areas = json.loads((repo_root() / "data/areas.json").read_text())
    assert not list(Draft202012Validator(load("areas.schema.json")).iter_errors(areas))
    if route["generatedAt"] != "exemplo-manual": assert not list(Draft202012Validator(load("route.schema.json")).iter_errors(route))
```

  O Rust confere o mesmo `data/route.json` pelo `embedded_data_is_consistent` (Task 1). Os dois lados leem o mesmo arquivo e os mesmos exemplos: isso é o teste de contrato.
- [ ] **Step 2: Rodar e ver falhar.**
- [ ] **Step 3: Implementar `pipeline.py` e `cli.py`.** O `run_pipeline` deriva todos os caminhos de `root`; nos testes da CLI, defina `POE2ROUTE_ROOT` com `monkeypatch.setenv`.
- [ ] **Step 4: Rodar e ver passar** a suíte inteira: `uv run --project pipeline pytest pipeline/tests -q`.
- [ ] **Step 5: Smoke sem chave**, com rede: `uv run --project pipeline poe2route run --dry-run`. Expected: imprime "Atos a regenerar: 1, 2, 3, 4, 5, 6" (ou equivalente) e não grava nada em `data/`.
- [ ] **Step 6: Commit.** `git add pipeline && git commit -m "feat: orquestração incremental do pipeline e CLI run/validate"`

### Task 13: CI (`ci.yml`)

**Files:**
- Create: `.github/workflows/ci.yml`

**Interfaces:**
- Produces: o workflow `ci.yml`, com os gatilhos `push` (branch `main`), `pull_request` e `workflow_dispatch`. A Task 14 o dispara com `gh workflow run ci.yml --ref route/auto`.

- [ ] **Step 1: Escrever o workflow** (`permissions: contents: read`). Dois jobs em `ubuntu-latest`:
  - **`pipeline`:**
    1. `actions/checkout@v7`.
    2. `astral-sh/setup-uv@v10` com `enable-cache: true` e `working-directory: pipeline`.
    3. `uv run --project pipeline --frozen pytest pipeline/tests -q`.
    4. `uv run --project pipeline --frozen poe2route validate --offline`.
  - **`app`:**
    1. `actions/checkout@v7`.
    2. `sudo apt-get update && sudo apt-get install -y libwebkit2gtk-4.1-dev build-essential libxdo-dev libssl-dev libayatana-appindicator3-dev librsvg2-dev` (lista da documentação do Tauri 2).
    3. `pnpm/action-setup` com `version: 12` (a versão local é a 12.29.0; confira no Context7 a tag atual da action).
    4. `actions/setup-node@v6` com `node-version: lts/*`, `cache: pnpm` e `cache-dependency-path: app/pnpm-lock.yaml`.
    5. `dtolnay/rust-toolchain@stable`.
    6. `swatinem/rust-cache@v2` com `workspaces: app/src-tauri -> target`.
    7. `pnpm --dir app install --frozen-lockfile`.
    8. `pnpm --dir app build` (o `generate_context!` precisa do `app/dist`).
    9. `pnpm --dir app vitest run`.
    10. `cargo test --manifest-path app/src-tauri/Cargo.toml`.
- [ ] **Step 2: Validar a sintaxe localmente.** `uvx --from check-jsonschema check-jsonschema --builtin-schema vendor.github-workflows .github/workflows/ci.yml`. Expected: `ok -- validation done`.
- [ ] **Step 3: Commit.** `git add .github/workflows/ci.yml && git commit -m "ci: testes do pipeline e do app em push e PR"`. A execução real é conferida depois do push, na Task 15.

### Task 14: Action do pipeline (`route-pipeline.yml`)

**Files:**
- Create: `.github/workflows/route-pipeline.yml`

**Interfaces:**
- Consumes: `poe2route run` (Task 12), as saídas `changed`/`large` em `GITHUB_OUTPUT` e `pipeline/out/pr-body.md`.
- Produces: PRs na branch fixa `route/auto`, com os labels `rota-gerada` e, se for grande, `revisao-cuidadosa`.

- [ ] **Step 1: Escrever o workflow:**
  - **Gatilhos:**
    - `schedule: - cron: "17 6 * * *"` (todo dia, 06:17 UTC);
    - `workflow_dispatch.inputs.acts`: `type: string`, `default: ""`, descrição "atos separados por vírgula (vazio = só os que mudaram)";
    - `workflow_dispatch.inputs.force`: `type: boolean`, `default: false`.
  - **Workflow:** `permissions: {contents: write, pull-requests: write, actions: write}`, `concurrency: {group: route-pipeline, cancel-in-progress: false}`.
  - **Job `generate`** (`ubuntu-latest`, `timeout-minutes: 60`):
    1. `actions/checkout@v7`.
    2. **Pular se já houver PR aberto** (`id: guard`; só no `schedule`, com `if: github.event_name == 'schedule'`): `n=$(gh pr list --head route/auto --state open --json number --jq length)`. Se `n > 0`, escreva `skip=true` em `GITHUB_OUTPUT` e encerre o job sem erro. Assim, um PR não mergeado não gasta API toda noite. Use `env: GH_TOKEN: ${{ github.token }}`. Os passos seguintes têm `if: steps.guard.outputs.skip != 'true'`.
    3. `astral-sh/setup-uv@v10` (`enable-cache: true`, `working-directory: pipeline`).
    4. `uv run --project pipeline --frozen pytest pipeline/tests -q`.
    5. **Gerar** (`id: gen`): `uv run --project pipeline --frozen poe2route run ${ACTS:+--acts "$ACTS"} ${FORCE:+--force}`.
       - `env: ANTHROPIC_API_KEY: ${{ secrets.ANTHROPIC_API_KEY }}`.
       - `ACTS: ${{ inputs.acts }}`.
       - `FORCE: ${{ inputs.force && '1' || '' }}`.
    6. Se falhar (`if: failure()`): `cat pipeline/out/report.md || true`.
    7. **Labels** (se `steps.gen.outputs.changed == 'true'`): `gh label create rota-gerada --force --color 1d76db` e `gh label create revisao-cuidadosa --force --color d93f0b`, com `env: GH_TOKEN: ${{ github.token }}`.
    8. **PR** (`id: cpr`, mesmo `if`), com `peter-evans/create-pull-request@v8`:
       - `branch: route/auto`, `delete-branch: true`, `base: main`;
       - `title: "Rota: atualização automática"`;
       - `body-path: pipeline/out/pr-body.md`;
       - `commit-message: "feat: rota gerada pelo pipeline"`;
       - `add-paths: |` com `data/route.json`, `data/areas.json` e `pipeline/state/**`;
       - `labels: ${{ steps.gen.outputs.large == 'true' && 'rota-gerada,revisao-cuidadosa' || 'rota-gerada' }}`.
    9. **CI no PR** (`if: steps.cpr.outputs.pull-request-operation == 'created' || steps.cpr.outputs.pull-request-operation == 'updated'`): `gh workflow run ci.yml --ref route/auto`, com `GH_TOKEN`.
- [ ] **Step 2: Validar a sintaxe** com o mesmo comando da Task 13 (`check-jsonschema`). Expected: ok.
- [ ] **Step 3: Conferir que nenhum segredo entrou no repositório:** `git grep -n "sk-ant" -- . ':!*.lock'` não acha nada.
- [ ] **Step 4: Commit.** `git add .github/workflows/route-pipeline.yml && git commit -m "ci: Action diária e manual que gera a rota e abre PR"`

### Task 15: Primeira execução real (com o Bruno) e HANDOFF

O Bruno precisa estar presente, porque a chave e as configurações do repositório são dele. O subagente prepara, o Bruno executa e o subagente registra.

**Files:**
- Modify: `HANDOFF.md`, `docs/superpowers/specs/2026-12-16-overlay-campanha-design.md` (seção nova "Decisões do plano da Fase 3")

- [ ] **Step 1: Pré-requisitos (o Bruno roda os comandos):**
  - `gh secret set ANTHROPIC_API_KEY --repo gi2k15/poe2-overlay` (cola a chave quando o comando pedir; ela nunca vai para arquivo);
  - `gh api -X PUT repos/gi2k15/poe2-overlay/actions/permissions/workflow -f default_workflow_permissions=read -F can_approve_pull_request_reviews=true` (libera a Action para criar PR);
  - push da `main` com as Tasks 1–14.
- [ ] **Step 2: Disparar.** `gh workflow run route-pipeline.yml -f force=true`, e depois `gh run watch`. Expected:
  - um PR `route/auto` com os labels `rota-gerada` e `revisao-cuidadosa`;
  - o corpo do PR com os atos gerados e um custo ≤ US$ 5. **É aceitável que alguns atos fiquem adiados pelo teto na primeira execução.** Como a Action parte da `main`, os adiados só avançam depois do merge do PR; então faça o merge e dispare de novo (`gh workflow run route-pipeline.yml`) até os 6 atos existirem. Se o custo real por ato ficar bem acima de US$ 0,8, ajuste `estimated_usd_per_act` no `config.yaml`;
  - o `ci.yml` rodando na branch `route/auto`.
- [ ] **Step 3: Pontos a conferir na primeira execução** (anotar no HANDOFF):
  - `web_search_20250305` foi aceito pelo `claude-sonnet-5-5`. Se não foi, trocar `tool_type` para `web_search_20260209` no `config.yaml` e conferir se ainda chegam blocos `web_search_tool_result` com URLs.
  - O reenvio do `content` com `model_dump(exclude_none=True)` foi aceito; os blocos de thinking precisam voltar inalterados.
  - O `fallbacks="default"` foi aceito.
  - Custo e duração por ato.
  - Quantos fatos foram descartados.
- [ ] **Step 4: Revisão do Bruno.** O PR é a revisão manual. Se o validador reprovar atos, eles aparecem como falha no corpo do PR. Não editar a rota à mão; ajustar o prompt (subindo o `PROMPT_VERSION`) ou o validador e rodar de novo.
- [ ] **Step 5: Atualizar a documentação:**
  - Reescrever o `HANDOFF.md` (no máximo uma tela): Fase 3 feita; como rodar (`uv run --project pipeline pytest pipeline/tests -q`, `uv run --project pipeline poe2route run --dry-run` e `gh workflow run route-pipeline.yml`); custo observado; próximos passos (Fase 4, data loader).
  - Acrescentar ao spec as decisões aprovadas da seção abaixo.
- [ ] **Step 6: Commit.** `git add HANDOFF.md docs && git commit -m "docs: HANDOFF e spec com a Fase 3 concluída"`

---

## Decisões do plano (o Bruno pode corrigir)

Aprovadas pelo Bruno em 17/12/2026: `claude-sonnet-5-5` nas duas etapas, teto de US$ 5 por execução, checagem diária, Claude só quando uma fonte muda (sem repesquisa periódica).

**Fontes e dados**

1. **Fonte das áreas: RePoE, não a Cargo da wiki.** A tabela `areas` da wiki ainda não tem a 1.0, e o RePoE já tem a versão do jogo (1.0.0.5.2). A wiki fica para as missões, as recompensas permanentes e o texto de apoio.
2. **Regra das áreas.**
   - Entram no `areas.json`: ato 1–6, o id `G{ato}_*` ou o `parent_town` `G{ato}_town`, sem hideouts, sem `_WorldMap`, sem nomes vazios ou `[DNT…]`.
   - Cobertura obrigatória: `G[1-6]_*` e `Conquerors_*`, que não sejam cidade.
   - `Sanctum_*`, `Abyss_Intro`/`Abyss_Hub` e `ExpeditionSubArea_*` entram só para o nome. Ao passar por elas, o overlay mostra "fora da rota: <nome>", como já é hoje.
3. **Variantes de área** (mesmo ato, nome e nível): uma visita com `areaId` canônico e `altAreaIds`. É a única mudança no app (`Visit::matches`).

**Texto e fontes**

4. **Idioma:** pt-BR, com os nomes do jogo em inglês dentro das marcações, como na rota de exemplo. O nome em `{area:…}` é validado contra o `areas.json`. O de `{boss:…}` não é, porque o RePoE só tem ids de monstro.
5. **"≥2 fontes" é por domínio.** Passos `move` e `waypoint` valem só com `repoe` (dados do jogo). Dicas sempre precisam de 2. Na escrita, os passos citam ids de fato e o pipeline troca pelas URLs, então o modelo nunca digita uma URL.
6. **Recompensas permanentes:** são conferidas onde a wiki tem tabela (hoje, Atos 1–4). Nos Atos 5–6 isso vira um aviso no PR até a wiki publicar a tabela.
7. **Detector de cópia:** n-gramas de 8 palavras contra o texto limpo das fontes coletadas (wiki e domistae). O texto das páginas da busca web não fica disponível (o resultado vem cifrado), então a proteção ali é o prompt mais a frase curta de cada fato, escrita pelo modelo. As fontes ficam só em `pipeline/.cache` (ignorado pelo git).
8. **Fixtures que imitam a wiki e o domistae são sintéticas**, para não pôr texto de terceiros no repositório.

**Geração e Action**

9. **Duas chamadas por ato** (pesquisa com web search; redação com saída estruturada), porque structured outputs não aceita citações. A busca básica (`web_search_20250305`) foi escolhida porque deixa conferir as URLs vistas; dá para trocar no `config.yaml`.
10. **Fallback em recusa** (`fallbacks: "default"`, beta `server-side-fallback-2026-07-01`) ligado por padrão (`refusal_fallback: true`), conforme a recomendação da Anthropic para o Sonnet 5.5. Dá para desligar no `config.yaml`.
11. **Hash incremental por parte normalizada** de cada fonte por ato: um espaço a mais não regenera nada, mas uma edição de conteúdo na página da wiki daquele ato regenera o ato. O `PROMPT_VERSION` regenera tudo quando o prompt muda.
12. **Ato que falha mantém a versão anterior** e não entra no `state.json`, então a próxima execução tenta de novo. A versão do prompt fica por ato, então um ato adiado não força a regeneração dos outros. Um ato antigo que passe a reprovar (por exemplo, por uma área que sumiu do RePoE) vira aviso no PR e não bloqueia os atos novos; como o hash do RePoE desse ato também mudou, ele costuma ser regenerado na mesma execução.
13. **A execução agendada é pulada enquanto o PR `route/auto` estiver aberto**, para não pagar a mesma pesquisa todo dia. O disparo manual sempre roda e atualiza o PR.
14. **Force push na branch do bot.** O `create-pull-request` faz force push na própria branch `route/auto`. É automação numa branch descartável; a regra de nunca usar force push continua valendo para a `main` e para as branches de trabalho.
15. **Testes do app deixam de depender da rota de exemplo:** as fixtures vão para `app/src-tauri/tests/fixtures/`, e `data/` passa a ser só saída do pipeline.

## Fora de escopo / próximos planos

- **Fase 4, data loader:** baixar o `route.json` e o `areas.json` do raw com ETag e manter cache. Ao trocar de rota, o cursor (índice de visita) pode apontar para outra zona; a Fase 4 precisa remapear o progresso pelo `areaId`.
- **Fase 5, janela mapa e layouts** (Atos 1–4 do Path of Levelling 2, com permissão já dada). Antes, confirmar com o Bruno o texto de crédito e onde as imagens ficam.
- **Validar `{boss:…}`** quando houver uma fonte com o nome dos chefes por área (a página `Act N` da wiki tem "Boss: [[…]]" na tabela de progressão).
