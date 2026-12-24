# Guias em dia Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** o GitHub confere a rota todo dia e avisa só o Bruno por uma issue; o jogador vê "Atualizar guias" apenas quando há rota nova na `main`, aplicada sem reiniciar.

**Architecture:** o `pipeline/` ganha a leitura das datas das páginas citadas, uma conferência que separa "mudou" de "não deu para consultar" e a sincronização de uma única issue via `gh`; `guides-check.yml` só liga essas peças. No app, o download automático se divide em consultar (sem gravar nada) e aplicar (no clique): a troca de rota acontece no `AppCore`, sob o lock que já existe, e reposiciona o progresso com a mesma lógica usada na abertura.

**Tech Stack:** Python 3.12 (httpx, pytest, uv), GitHub Actions + `gh`, Rust/Tauri 2.13 (`tray-icon`, `ureq` 3), TypeScript sem framework (Vitest).

**Spec:** `docs/superpowers/specs/2026-12-24-guias-em-dia-design.md`

## Global Constraints

- Sem IA no GitHub, sem API paga, sem login guardado lá (só o `GITHUB_TOKEN` do próprio Actions), sem systemd. Nada publica texto dos guias sem revisão do Bruno.
- **As Tarefas 1 e 2 decidem se o plano segue.** Resultado negativo: parar, avisar o Bruno e só continuar com a resposta dele.
- `workflow_dispatch` só dispara se o arquivo existir na branch padrão (`main`). Por isso as Tarefas 1 e 2 são da **sessão principal**, direto na `main`. Depois que o arquivo existe lá, `gh workflow run ARQUIVO --ref BRANCH` testa a versão de outra branch.
- Fetch, pull e push são só da sessão principal; subagentes fazem no máximo o commit da tarefa. Os passos marcados **[sessão principal]** não vão para subagente.
- Falha de rede nunca conta como mudança; **3** conferências seguidas com falha na mesma fonte viram aviso.
- Só a versão do jogo mudar não gera aviso. O poe2db fica de fora da conferência de datas.
- `auto_update_data = false` desliga também a consulta do app.
- Nenhum atalho de teclado novo. Nunca bloquear dentro de um handler de atalho ou de menu: usar `dispatch` (ver `Dispatcher` em `lib.rs`).
- Textos visíveis em português do Brasil. Reusar `Fetcher` (`pipeline/src/poe2route/fetch.py`), que já manda o `user_agent` do `config.yaml`.
- Testes: `uv run --project pipeline --frozen pytest pipeline/tests -q`, `cargo test --manifest-path app/src-tauri/Cargo.toml`, `pnpm --dir app vitest run`.

## Review Focus

1. A fonte responde 200 com conteúdo inútil (página de bloqueio, RePoE vazio): conta como falha de consulta, nunca como "todas as áreas sumiram" (Tarefas 3 e 4).
2. A wiki cai enquanto há uma mudança pendente nela: o aviso continua aberto e com o texto anterior (Tarefas 4 e 5).
3. O jogador clica em "Atualizar guias" e a rede cai, ou clica duas vezes: rota e progresso intactos, um só download, botão pronto para tentar de novo (Tarefas 7 e 8).
4. A rota nova insere zonas antes da atual: cursor, passos feitos e nível da área continuam certos, para todos os personagens (Tarefa 8).
5. Uma página muda enquanto o `update-guides` roda: a mudança não pode ser marcada como vista (Tarefas 3 e 6).

## O que já foi apurado (24/12, no PC do Bruno)

- O repositório é público, a `main` não é protegida e o token padrão do Actions é só de leitura: cada job declara as permissões que usa.
- A rota cita 8 páginas da wiki e 1 do Maxroll (as mesmas dos fatos).
- Wiki: `GET https://www.poe2wiki.net/api.php?action=query&prop=revisions&rvprop=timestamp&titles=A|B&redirects=1&format=json&formatversion=2` devolve `query.pages[].revisions[0].timestamp`; página inexistente vem com `missing: true`; a troca de `_` por espaço vem em `query.normalized`.
- Maxroll: a data está em `<meta property="article:modified_time" content="...">`. O cabeçalho HTTP `Last-Modified` **não serve**: é a hora do cache. A página traz datas de outros artigos; usar só essa meta.
- Agendamento: a documentação do GitHub diz só "no repository activity has occurred in 60 days" e não define atividade.

## Arquivos

| Arquivo | Papel |
|---|---|
| `.github/workflows/guides-probe.yml` | teste manual de acesso (temporário, apagado na Tarefa 10) |
| `.github/workflows/guides-check.yml` | conferência diária e registro mensal |
| `pipeline/src/poe2route/source_dates.py` | URLs vigiadas, datas de edição, `sources-seen.json` |
| `pipeline/src/poe2route/online.py` | `load_facts` e validação online, extraídas de `cli.py` |
| `pipeline/src/poe2route/check.py` | resultados por fonte e estado entre conferências |
| `pipeline/src/poe2route/issue.py` | texto e ciclo de vida da issue |
| `pipeline/state/sources-seen.json` | datas vistas na última revisão do Bruno |
| `scripts/update_guides.py` | relatório das fontes e gravação do `sources-seen.json` |
| `app/src-tauri/src/{data_loader,state,core,full_guide,hotkeys,lib,tray}.rs` | consultar, aplicar e avisar |
| `app/src/{types,full-guide,full}.ts`, `app/src/full.css` | botão no guia completo |

---

### Task 1: Testar se as fontes respondem ao GitHub [sessão principal]

**Files:**
- Create: `.github/workflows/guides-probe.yml`

**Interfaces:**
- Consumes: `poe2route.fetch.Fetcher(cache_dir, user_agent)`, `poe2route.config.load_config()`, `poe2route validate`.
- Produces: a decisão de seguir ou parar. Nenhuma outra tarefa usa este arquivo.

- [ ] **Step 1: Criar o workflow.** Usa o mesmo cliente HTTP da conferência (o Cloudflare pode tratar `curl` e `httpx` de forma diferente) e três jobs, para variar a máquina.

```yaml
name: Teste das fontes
on:
  workflow_dispatch:
permissions:
  contents: read
jobs:
  probe:
    runs-on: ubuntu-latest
    strategy:
      fail-fast: false
      matrix:
        tentativa: [1, 2, 3]
    steps:
      - uses: actions/checkout@v7
      - uses: astral-sh/setup-uv@v10.4.2
      - name: Datas das páginas e RePoE
        shell: bash
        run: |
          cat > "$RUNNER_TEMP/probe.py" <<'PY'
          import re, sys
          from pathlib import Path
          from poe2route.areas import REPOE_INDEX_URL, WORLD_URL
          from poe2route.config import load_config
          from poe2route.fetch import Fetcher
          from poe2route.wiki import WIKI_API

          f = Fetcher(Path("/tmp/probe-cache"), load_config().user_agent)
          def wiki():
              d = f.get_json(WIKI_API, {"action": "query", "prop": "revisions", "rvprop": "timestamp",
                  "titles": "Quest|List of quest rewards|Act 1|Act 2|Act 3|Act 4|Act 5|Act 6",
                  "redirects": 1, "format": "json", "formatversion": 2})
              dates = [p["revisions"][0]["timestamp"] for p in d["query"]["pages"]]
              assert len(dates) == 8, dates
              return dates
          def maxroll():
              html = f.get_text("https://maxroll.gg/poe2/getting-started/path-of-exile-2-campaign-guide")
              return re.search(r'<meta property="article:modified_time" content="([^"]+)"', html).group(1)
          checks = {"wiki": wiki, "maxroll": maxroll,
                    "repoe-indice": lambda: len(f.get_text(REPOE_INDEX_URL)),
                    "repoe-areas": lambda: len(f.get_json(WORLD_URL))}
          bad = 0
          for name, fn in checks.items():
              try:
                  print(f"PASSOU {name}: {fn()}")
              except Exception as e:
                  bad += 1
                  print(f"FALHOU {name}: {e!r}")
          sys.exit(bad)
          PY
          uv run --project pipeline --frozen python "$RUNNER_TEMP/probe.py" | tee -a "$GITHUB_STEP_SUMMARY"
      - name: Validador online completo
        if: always()
        run: uv run --project pipeline --frozen poe2route validate
```

- [ ] **Step 2: Commit e push na `main`.** Sem isso o disparo não existe.

```bash
git add .github/workflows/guides-probe.yml
git commit -m "ci: teste manual de acesso às fontes dos guias"
git push
```

- [ ] **Step 3: Disparar e ler o resultado.** Repetir pelo menos 1 hora depois, para somar 6 jobs.

```bash
gh workflow run guides-probe.yml
```

```bash
gh run list --workflow guides-probe.yml -L 2
```

```bash
gh run view ID_DA_EXECUCAO --log | grep -E "PASSOU|FALHOU|erro de coleta"
```

- [ ] **Step 4: Decidir.**

| Resultado nos 6 jobs | O que fazer |
|---|---|
| Cada item e o validador passam em 5 ou 6 | **Passou.** Seguir para a Tarefa 2. |
| Só o Maxroll falha em 2 ou mais | **Parar e perguntar ao Bruno:** seguir sem a data do Maxroll (1 página, citada em grande parte dos passos) ou desistir da conferência no GitHub. |
| Wiki, RePoE ou validador falham em 2 ou mais | **Parar.** Sem eles a conferência diária não se sustenta; avisar o Bruno com o código HTTP visto e rever o design. |

Se o erro do validador for de conteúdo (saída 1), e não de coleta (saída 2), o acesso passou; tratar a rota à parte. Não contornar bloqueio com User-Agent falso ou proxy.

---

### Task 2: Manter o agendamento ativo após 60 dias [sessão principal]

**Files:**
- Create: `.github/workflows/guides-check.yml` (só com o job `registro`, ainda sem agendamento)

**Interfaces:**
- Produces: o job `registro` e o input `max_idle_days`; a Tarefa 5 acrescenta o agendamento e o job `conferir` ao mesmo arquivo.

**O que dá e o que não dá para saber agora**
- Dá: que o `GITHUB_TOKEN` consegue commitar na `main`, e se repositórios públicos que só recebem commits do bot continuam com o agendamento ativo.
- Não dá: provar neste repositório que o contador de 60 dias zera. Isso só se confirma na data do Step 5.
- Evidência já vista em 24/12: em `simonw/scrape-hacker-news-by-domain` o último commit do dono é de 01/02/2026, os pushes são de `github-actions[bot]` e o agendamento rodou em 24/12/2026. É indício forte, não prova: lá os commits são frequentes, e o dono pode ter reativado à mão.
- Alerta: o repositório da action `gautamkrishnar/keepalive-workflow`, a solução pronta mais conhecida, está bloqueado pelo GitHub por violação dos termos (`reason: tos`, 21/04/2025; motivo exato não informado). Não usar essa action nem commits vazios. O commit aqui é um registro real da conferência, no máximo um por mês e só quando o repositório está parado, mas o risco não é zero e o Bruno precisa aceitá-lo.

- [ ] **Step 1: Criar o workflow com o job `registro`.** Todo dia ele vê a idade do último commit; com 30 dias ou mais, grava `pipeline/state/last-check.json`. Enquanto o Bruno estiver ativo, nenhum commit do bot aparece.

```yaml
name: Conferência dos guias
on:
  workflow_dispatch:
    inputs:
      max_idle_days:
        description: Dias sem commit antes de registrar a conferência (0 força o registro)
        default: "30"
permissions: {}
concurrency:
  group: guides-check
  cancel-in-progress: false
jobs:
  registro:
    if: ${{ always() && github.ref == 'refs/heads/main' && github.repository == 'gi2k15/poe2-overlay' }}
    runs-on: ubuntu-latest
    permissions:
      contents: write
    steps:
      - uses: actions/checkout@v7
      - name: Registrar a conferência se o repositório estiver parado
        env:
          MAX_IDLE_DAYS: ${{ inputs.max_idle_days || '30' }}
          RUN_URL: ${{ github.server_url }}/${{ github.repository }}/actions/runs/${{ github.run_id }}
        run: |
          idle=$(( ($(date +%s) - $(git log -1 --format=%ct)) / 86400 ))
          echo "Dias desde o último commit: $idle (limite: $MAX_IDLE_DAYS)"
          [ "$idle" -ge "$MAX_IDLE_DAYS" ] || exit 0
          jq -n --arg at "$(date -u +%FT%TZ)" --arg run "$RUN_URL" \
            '{checkedAt: $at, run: $run}' > pipeline/state/last-check.json
          git config user.name "github-actions[bot]"
          git config user.email "41898282+github-actions[bot]@users.noreply.github.com"
          git add pipeline/state/last-check.json
          git commit -m "chore: registro mensal da conferência dos guias"
          git push origin HEAD:main
```

- [ ] **Step 2: Commit, push e dois disparos.**

```bash
git add .github/workflows/guides-check.yml
git commit -m "ci: registro mensal da conferência dos guias"
git push
```

```bash
gh workflow run guides-check.yml
```

Esperado: verde, `limite: 30`, sem commit novo. Depois que terminar:

```bash
gh workflow run guides-check.yml -f max_idle_days=0
```

Esperado: verde e um commit do bot só com `last-check.json`.

```bash
git pull --ff-only
```

- [ ] **Step 3: Refazer a checagem da evidência externa** em pelo menos dois repositórios públicos cujo último commit de pessoa tenha mais de 60 dias, vendo a última execução agendada e quem faz os pushes. Começar pelo já citado:

```bash
gh api "repos/simonw/scrape-hacker-news-by-domain/actions/runs?event=schedule&per_page=1" --jq '.workflow_runs[0] | "\(.created_at) \(.conclusion)"'
```

```bash
gh api "repos/simonw/scrape-hacker-news-by-domain/commits?author=simonw&per_page=1" --jq '.[0].commit.author.date'
```

- [ ] **Step 4: Decidir.** Parar aqui para a resposta do Bruno em qualquer dos casos.

| Resultado | O que fazer |
|---|---|
| Step 2 fez o commit **e** Step 3 achou 2 repositórios ativos | **Passou, com ressalva.** Dizer ao Bruno que é indício e não prova, contar o caso da action bloqueada e pedir o aceite do commit mensal do bot na `main`. Com o aceite, seguir. |
| O commit do bot é recusado | **Falhou.** Mostrar o erro ao Bruno; não criar token pessoal (seria login guardado). |
| Não há 2 repositórios ativos, ou o Bruno recusa o commit | **Falhou.** Opções para ele: aceitar que o agendamento pare após 60 dias e reativar com `gh workflow enable guides-check.yml` ao voltar, ou rever o design. |

- [ ] **Step 5: Anotar no HANDOFF a confirmação que falta.** Quando houver 61 dias sem commit de pessoa, conferir:

```bash
gh api repos/gi2k15/poe2-overlay/actions/workflows/guides-check.yml --jq .state
```

`active` confirma; `disabled_inactivity` mostra que o commit do bot não bastou.

---

### Task 3: Datas das páginas citadas e `sources-seen.json`

**Files:**
- Create: `pipeline/src/poe2route/source_dates.py`, `pipeline/src/poe2route/online.py`, `pipeline/state/sources-seen.json`
- Modify: `pipeline/src/poe2route/cli.py` (comando `sources`; `load_facts` sai daqui), `pipeline/src/poe2route/validate.py` (`_domain_of_url` → `domain_of_url`), `pipeline/README.md`
- Test: `pipeline/tests/test_source_dates.py`, `pipeline/tests/test_cli.py`

**Interfaces:**
- Consumes: `Fetcher.get_json/get_text`, `FetchError`, `WIKI_API`, `paths.state_dir`.
- Produces:
  - `online.load_facts(root, acts) -> dict[int, list[dict]]` (movida sem mudança)
  - `source_dates.WATCHED = ("poe2wiki.net", "maxroll.gg")`, `source_dates.GONE = "ausente"`
  - `watched_urls(route: dict, facts: dict[int, list[dict]]) -> list[str]`
  - `@dataclass SourceDates: dates: dict[str, str]; failures: dict[str, str]` (URL → data; domínio → mensagem)
  - `fetch_source_dates(fetcher: Fetcher, urls: list[str]) -> SourceDates`
  - `@dataclass(frozen=True) SourceChange: url: str; before: str | None; after: str`
  - `changed_sources(seen: dict[str, str], now: dict[str, str]) -> list[SourceChange]`
  - `load_seen(path: Path) -> dict[str, str]`
  - `mark_seen(path: Path, urls: list[str], dates: dict[str, str]) -> None`
  - CLI `poe2route sources [--out ARQ] [--mark-seen [--from ARQ]]`: imprime `mudou URL: ANTES → DEPOIS` (sem registro: `nunca revisada`) e `falha DOMÍNIO: MENSAGEM`; sai com 0, ou 2 se houve falha.

- [ ] **Step 1: Escrever os testes que falham** em `test_source_dates.py`, com `Fetcher` sobre `httpx.MockTransport` como em `test_fetch.py`:

```python
W = "https://www.poe2wiki.net/wiki/"
M = "https://maxroll.gg/poe2/getting-started/path-of-exile-2-campaign-guide"

def test_watched_urls_are_unique_and_skip_poe2db_and_repoe():
    route = {"acts": [{"zones": [{"steps": [{"sources": [W + "Act_1", "repoe", "https://poe2db.tw/us/Act_1"]}]}]}]}
    facts = {1: [{"urls": [W + "Act_1", M]}]}
    assert watched_urls(route, facts) == sorted([W + "Act_1", M])

def test_wiki_dates_map_back_through_normalized_and_redirects(tmp_path):
    # resposta: normalized Act_1→Act 1; redirects "Act 1"→"Act I"; página "Act I" com timestamp
    r = fetch_source_dates(fetcher, [W + "Act_1"])
    assert r.dates == {W + "Act_1": "2026-12-12T07:53:14Z"} and r.failures == {}

def test_removed_wiki_page_is_a_change_not_a_failure(tmp_path):   # missing: true
    assert r.dates == {W + "Act_1": GONE} and r.failures == {}

def test_maxroll_uses_only_the_article_meta(tmp_path):
    # HTML com outras datas ("post_modified_unix", outro "dateModified") antes da meta
    assert r.dates == {M: "2026-12-12T04:48:58+00:00"}

@pytest.mark.parametrize("resp", [Response(403), Response(200, text="<html>Just a moment...</html>")])
def test_blocked_or_useless_answer_is_failure(tmp_path, resp):    # wiki e Maxroll
    assert r.dates == {} and set(r.failures) == {"poe2wiki.net", "maxroll.gg"}

def test_one_host_down_keeps_the_other(tmp_path):
    assert M in r.dates and set(r.failures) == {"poe2wiki.net"}

def test_changed_sources():
    seen = {"a": "1", "b": "1", "velha": "1"}
    assert changed_sources(seen, {"a": "1", "b": "2", "c": "3"}) == [
        SourceChange("b", "1", "2"), SourceChange("c", None, "3")]

def test_mark_seen_keeps_old_date_when_unread_and_drops_uncited(tmp_path):
    # arquivo: {"a": "1", "velha": "1"}
    mark_seen(p, ["a", "b"], {"b": "2"})
    assert load_seen(p) == {"a": "1", "b": "2"}
```

E em `test_cli.py`, com o `env` existente (acrescentar as respostas `action=query` e Maxroll ao `make_fetcher`):

```python
def test_mark_seen_from_snapshot_keeps_dates_read_before_the_review(env):
    # --out grava a data 1; a página muda para a data 2; --mark-seen --from usa a data 1
    # e só consulta agora as URLs citadas que não estão no arquivo
    assert load_seen(env / "pipeline/state/sources-seen.json")[URL] == DATA_1

def test_sources_network_failure_exits_2_and_writes_nothing_seen(env, monkeypatch): ...
    # saída 2, linha "falha poe2wiki.net:" e sources-seen.json não criado
```

- [ ] **Step 2: Rodar e ver falhar.** `uv run --project pipeline --frozen pytest pipeline/tests/test_source_dates.py -q` → falha de import.
- [ ] **Step 3: Implementar.** Título da wiki = trecho após `/wiki/`, sem `#...`, com `unquote` e `_` → espaço; até 50 títulos por chamada. Resposta sem `query.pages`, ou página sem `revisions` e sem `missing`, é falha do domínio. `sources-seen.json` é um objeto `{url: data}` ordenado, com `indent=2`, gravado com arquivo temporário + `replace`. Sem nenhuma data lida, `mark_seen` não cria o arquivo.
- [ ] **Step 4: Rodar toda a suíte do pipeline.** Esperado: tudo passa.
- [ ] **Step 5: Criar o ponto de partida.** `uv run --project pipeline poe2route sources --mark-seen` e conferir as URLs (eram 9 antes do plano de chefes e loot; depois dele são cerca de 50, todas vigiadas por decisão do Bruno). Isso declara como revistas as versões de hoje, com base na validação limpa de 24/12. Mostrar ao Bruno que a página `Quest` foi editada em 19/12, o mesmo dia em que os Atos 2 a 6 foram escritos.
- [ ] **Step 6: Commit** `feat: datas de edição das páginas citadas pela rota`.

---

### Task 4: Conferência e estado entre execuções

**Files:**
- Create: `pipeline/src/poe2route/check.py`
- Modify: `pipeline/src/poe2route/online.py`, `cli.py`, `areas.py` (recebe `diff_areas`), `validate.py` (`EXPECTED_WARNING`), `scripts/update_guides.py` (importa os dois em vez de definir)
- Test: `pipeline/tests/test_check.py`; `test_update_guides.py` continua passando (`ug.diff_areas` e `ug.problems` seguem existindo)

**Interfaces:**
- Consumes: Tarefa 3; `collect_bundles`, `build_areas`, `coverage_groups`, `validate_route`, `load_sources`.
- Produces:
  - `online.validate_online(root: Path, fetcher: Fetcher, route: dict, world: dict) -> list[Issue]` (o miolo online de `cli._validate`, que passa a usá-la)
  - `validate.EXPECTED_WARNING = re.compile(r"Ato [56] sem tabela de recompensas na wiki")`
  - `check.FAILURES_TO_WARN = 3`
  - `@dataclass CheckResult: findings: list[str]; error: str | None = None`
  - `run_checks(root: Path, fetcher: Fetcher) -> dict[str, CheckResult]`, chaves `"areas"`, `"rota"`, `"poe2wiki.net"`, `"maxroll.gg"`
  - `@dataclass CheckState: findings: dict[str, list[str]]; failures: dict[str, int]; errors: dict[str, str]`, com `to_json() -> str` e `from_json(text: str) -> CheckState | None`
  - `merge_state(prev: CheckState | None, results: dict[str, CheckResult]) -> CheckState`
  - `needs_notice(state) -> bool` e `all_clear(state) -> bool`

- [ ] **Step 1: Escrever os testes que falham** em `test_check.py`:

```python
OK = CheckResult([]); DOWN = CheckResult([], "HTTP 503")

def test_failure_counts_and_warns_only_on_the_third():
    s = None
    for expected in (False, False, True):
        s = merge_state(s, {"maxroll.gg": DOWN})
        assert needs_notice(s) is expected
    assert s.failures == {"maxroll.gg": 3}

def test_success_resets_the_counter():
    s = merge_state(merge_state(None, {"areas": DOWN}), {"areas": OK})
    assert s.failures == {} and all_clear(s)

def test_failure_keeps_previous_findings():
    s = merge_state(None, {"poe2wiki.net": CheckResult(["mudou X"])})
    s = merge_state(s, {"poe2wiki.net": DOWN})
    assert s.findings == {"poe2wiki.net": ["mudou X"]} and needs_notice(s) and not all_clear(s)

def test_state_roundtrip_and_garbage():
    assert CheckState.from_json(s.to_json()) == s
    assert CheckState.from_json("{") is None and CheckState.from_json("[]") is None
```

E de `run_checks`, com o `Fetcher` falso:
- `test_nothing_changed`: todos os `findings` vazios e `error is None`.
- `test_new_area_is_a_finding`: `"+ G1_99 (Nova, ato 1)"` em `results["areas"].findings`.
- `test_game_version_alone_is_not_a_finding`: outra versão no índice do RePoE não muda nada (`run_checks` nem consulta o índice).
- `test_empty_or_odd_repoe_is_failure` (respostas `{}` e `[]`): `areas` e `rota` com `error`, sem `findings`.
- `test_wiki_down_marks_route_and_wiki_as_failed`: `rota` e `poe2wiki.net` com `error`; `areas` e `maxroll.gg` corretos.
- `test_missing_reward_table_in_act_1_is_a_finding`: só os Atos 5 e 6 são ignorados.

- [ ] **Step 2: Rodar e ver falhar** (falha de import).
- [ ] **Step 3: Implementar.** RePoE que não for objeto ou não gerar nenhuma área é falha. `findings` de `rota` são os `Issue` (erros e avisos, menos `EXPECTED_WARNING`) no formato que a CLI já imprime. Os das páginas usam a frase `mudou URL: ANTES → DEPOIS`. Em `merge_state`, fonte com erro soma 1 e mantém os achados anteriores; fonte boa zera e substitui.
- [ ] **Step 4: Rodar toda a suíte do pipeline.** Esperado: tudo passa.
- [ ] **Step 5: Commit** `feat: conferência das fontes com estado entre execuções`.

---

### Task 5: A issue única e o agendamento diário

**Files:**
- Create: `pipeline/src/poe2route/issue.py`
- Modify: `pipeline/src/poe2route/cli.py` (comando `check`), `.github/workflows/guides-check.yml`, `pipeline/README.md`
- Test: `pipeline/tests/test_issue.py`, `pipeline/tests/test_cli.py`

**Interfaces:**
- Consumes: `CheckState`, `needs_notice`, `all_clear`, `run_checks`, `merge_state`.
- Produces:
  - `issue.LABEL = "guias-em-dia"`, `issue.TITLE = "Guias: há o que revisar"`
  - `render_body(state: CheckState) -> str`
  - `@dataclass(frozen=True) Existing: number: int; is_open: bool; body: str`
  - `decide(state: CheckState, existing: Existing | None) -> Literal["none", "create", "update", "reopen", "close"]`
  - `sync(state: CheckState, assignee: str, gh: Callable[[list[str]], str]) -> str` (devolve a ação feita)
  - CLI `poe2route check --state ARQ [--issue --assignee LOGIN]`: lê e regrava o estado e imprime o relatório; sem `--issue` não toca no GitHub. Sai com 0 mesmo com mudanças ou falhas de rede; erro do `gh` ou do programa derruba a execução.

- [ ] **Step 1: Escrever os testes que falham.**

```python
@pytest.mark.parametrize("state,existing,action", [
    (PENDING, None, "create"),
    (PENDING, Existing(7, False, "x"), "reopen"),
    (PENDING, Existing(7, True, "outro texto"), "update"),
    (PENDING, Existing(7, True, render_body(PENDING).replace("\n", "\r\n") + "\n"), "none"),
    (CLEAR, Existing(7, True, "x"), "close"),
    (CLEAR, Existing(7, False, "x"), "none"),
    (CLEAR, None, "none"),
    (ONE_FAILURE, Existing(7, True, "x"), "none"),   # não fecha sem ter conseguido conferir
    (ONE_FAILURE, None, "none"),
])
def test_decide(state, existing, action):
    assert decide(state, existing) == action

def test_body_has_changes_command_and_no_live_mentions():
    s = CheckState({"areas": ["+ G1_9 (@alguem ``` x, ato 1)"]}, {}, {})
    b = render_body(s)
    assert "scripts/update-guides" in b
    assert b.count("```") == 2          # tudo dentro de um bloco de código, que o texto não fecha

def test_body_explains_repeated_failures():
    b = render_body(CheckState({}, {"maxroll.gg": 3}, {"maxroll.gg": "HTTP 403"}))
    assert "maxroll.gg" in b and "3" in b and "HTTP 403" in b

def test_body_is_bounded():             # 5000 achados
    assert len(render_body(big)) < 60000 and "e mais" in render_body(big)

def test_create_assigns_and_labels():   # gh falso guarda as chamadas
    sync(PENDING, "gi2k15", gh)
    assert calls[-1][:2] == ["issue", "create"]
    assert "--assignee" in calls[-1] and "gi2k15" in calls[-1] and LABEL in calls[-1]
```

Mais dois: `reopen` chama `issue edit` e depois `issue reopen` no mesmo número; em `test_cli.py`, duas execuções de `check --state` com a rede fora deixam `failures == 2` e saem com 0.

- [ ] **Step 2: Rodar e ver falhar.**
- [ ] **Step 3: Implementar.** Busca: `gh issue list --label guias-em-dia --state all --limit 1 --json number,state,body` (só quem tem acesso ao repositório põe etiquetas, então issue de terceiros não é confundida). Antes de criar: `gh label create guias-em-dia --force --description "Aviso automático da conferência dos guias"`. Texto por argumento, sem shell. Até 80 achados por fonte, depois `e mais N`. Sem data ou hora no corpo, senão ele mudaria todo dia. Sem comentários: a issue é uma só e o corpo é o estado atual.
- [ ] **Step 4: Rodar toda a suíte do pipeline.** Esperado: tudo passa.
- [ ] **Step 5: Completar o workflow.** Acrescentar o gatilho e o job, e em `registro` pôr `needs: conferir` (o `always()` já existente faz o registro rodar mesmo se a conferência quebrar). 9h17 UTC = 6h17 em Brasília; o minuto 17 foge da virada da hora, que a documentação aponta como sobrecarregada.

```yaml
  schedule:
    - cron: "17 9 * * *"
```

```yaml
  conferir:
    if: github.repository == 'gi2k15/poe2-overlay'
    runs-on: ubuntu-latest
    permissions:
      contents: read
      issues: write
      actions: read
    env:
      GH_TOKEN: ${{ github.token }}
    steps:
      - uses: actions/checkout@v7
      - uses: astral-sh/setup-uv@v10.4.2
        with:
          enable-cache: true
          working-directory: pipeline
      - name: Estado da conferência anterior
        run: gh run download -n guides-check-state -D "$RUNNER_TEMP/estado" || echo "Sem estado anterior"
      - name: Conferir e sincronizar o aviso
        shell: bash
        run: |
          mkdir -p "$RUNNER_TEMP/estado"
          uv run --project pipeline --frozen poe2route check \
            --state "$RUNNER_TEMP/estado/state.json" --issue --assignee "$GITHUB_REPOSITORY_OWNER" \
            | tee -a "$GITHUB_STEP_SUMMARY"
      - uses: actions/upload-artifact@v7
        with:
          name: guides-check-state
          path: ${{ runner.temp }}/estado/state.json
```

- [ ] **Step 6: Commit** `feat: conferência diária dos guias com aviso por issue`.
- [ ] **Step 7: Teste real [sessão principal].** Depois do push na `main`:
  1. `gh workflow run guides-check.yml`: verde e sem issue. Se surgir uma issue, ler o motivo: pode ser mudança real.
  2. Disparar de novo: o log não mostra "Sem estado anterior". Se mostrar, a versão do `gh` do runner não baixa o artefato mais recente sem ID; nesse caso obter o ID com `gh api "repos/$GITHUB_REPOSITORY/actions/artifacts?name=guides-check-state"`.
  3. Criar a branch `teste-aviso` com uma data alterada em `sources-seen.json`, enviar e rodar `gh workflow run guides-check.yml --ref teste-aviso`: nasce uma issue atribuída ao `gi2k15`. **O Bruno confirma que a notificação chegou**; sem ela o aviso não serve, e a tarefa não passa.
  4. Repetir na branch: continua uma só issue. Rodar na `main`: a issue fecha. Repetir na branch: a mesma reabre. Terminar com a `main`, para ficar fechada, e apagar a branch de teste.
  5. No dia seguinte: `gh run list --workflow guides-check.yml --event schedule -L 1` mostra a execução agendada.

---

### Task 6: `scripts/update-guides` com as fontes mudadas

**Files:**
- Modify: `scripts/update_guides.py`
- Test: `pipeline/tests/test_update_guides.py`

**Interfaces:**
- Consumes: `poe2route sources --out ARQ` e `poe2route sources --mark-seen --from ARQ` (Tarefa 3).
- Produces: a seção "Fontes mudadas desde a última revisão" em `pipeline/out/update-report.md` e a gravação do `sources-seen.json`.

- [ ] **Step 1: Escrever os testes que falham.** Estender `_run_main` para guardar os comandos recebidos por `run` e aceitar `sources_out` e `sources_code`; as chamadas atuais continuam valendo.

| Teste | Cenário | Verificação |
|---|---|---|
| `test_source_dates_are_read_first` | qualquer | `sources --out` é o primeiro comando |
| `test_changed_source_is_reported_and_reviewed` | `mudou URL: a → b`, validação limpa | a linha está no relatório e o `claude` é chamado |
| `test_valid_route_marks_sources_seen` | nada mudou, código 0 | `--mark-seen --from pipeline/out/sources-now.json` é chamado |
| `test_invalid_route_does_not_mark` | validação final com código 1 | `--mark-seen` não é chamado |
| `test_check_only_does_not_mark` | `--check-only` | `--mark-seen` não é chamado |
| `test_no_claude_marks_when_valid` | `--no-claude`, fonte mudada, código 0 | `--mark-seen` é chamado |
| `test_source_failure_does_not_stop_the_update` | `falha maxroll.gg: HTTP 503`, código 2 | o script segue e o relatório diz `não deu para consultar` |

- [ ] **Step 2: Rodar e ver falhar.** `uv run --project pipeline --frozen pytest pipeline/tests/test_update_guides.py -q`
- [ ] **Step 3: Implementar.** Ler as datas **antes** de tudo, para que uma edição feita durante a revisão ainda apareça na próxima conferência. Fonte mudada entra em `needs_review`: sem isso o script só registraria a data nova sem ninguém olhar a página. No `build_prompt`, acrescentar que nas páginas listadas em "Fontes mudadas" ele deve rever só os passos que as citam, e que não deve mexer em `pipeline/state/sources-seen.json`. Marcar como visto em todo caminho que termina com validação 0, menos `--check-only`. Atualizar a docstring do módulo.
- [ ] **Step 4: Rodar toda a suíte do pipeline.** Esperado: tudo passa.
- [ ] **Step 5: Conferir de verdade.** `scripts/update-guides --check-only`: o relatório traz a seção nova e `git status` não mostra mudança em `sources-seen.json`.
- [ ] **Step 6: Commit** `feat: update-guides relata as fontes mudadas e registra a revisão`.

---

### Task 7: App: consultar sem gravar, baixar no clique

**Files:**
- Modify: `app/src-tauri/src/data_loader.rs`
- Test: no próprio arquivo

**Interfaces:**
- Consumes: `read_cache`, `write_cache`, `validate_pair`, `content_hash`, `LoadedData` (`data.rs`).
- Produces:
  - `pub fn update_available(dir: &Path, base_url: &str, loaded_hash: &str, timeout: Duration) -> Result<bool, String>`: nunca grava.
  - `pub fn download_update(dir: &Path, base_url: &str, loaded_hash: &str, timeout: Duration) -> Result<Option<LoadedData>, String>`: valida, grava o cache e devolve os dados com `from_cache: true`; `None` se o publicado é igual ao que está em uso.
  - `fetch_update`, `UpdateOutcome` e `update_notice` ficam até a Tarefa 8, que os troca em `lib.rs` e apaga.

- [ ] **Step 1: Escrever os testes que falham**, com o `fake_server` e os auxiliares do módulo:

```rust
#[test] fn check_reports_difference_without_writing() {
    let d = tmp("check-new");
    let (base, _) = server(ok("\"r1\"", ROUTE), ok("\"a1\"", AREAS));
    assert_eq!(update_available(&d, &base, "x", T), Ok(true));
    assert_eq!(fs::read_dir(&d).unwrap().count(), 0);
}
#[test] fn check_same_content_is_false() { /* loaded_hash = content_hash(ROUTE, AREAS) → Ok(false) */ }
#[test] fn check_not_modified_is_false() { /* seeded + nm(), nm() → Ok(false); os dois ETags foram enviados */ }
#[test] fn check_invalid_pair_is_error_and_keeps_cache() { /* rota com área G9_9 → Err; assert_seeded */ }
#[test] fn download_writes_cache_and_returns_data() {
    // Some(l): l.route.visits().len() == 5, l.content_hash == content_hash(ROUTE, AREAS), cache gravado
}
#[test] fn download_failure_keeps_cache() { /* route.json com 500 → Err; assert_seeded */ }
#[test] fn download_same_content_is_none() { /* Ok(None) */ }
```

- [ ] **Step 2: Rodar e ver falhar.** `cargo test --manifest-path app/src-tauri/Cargo.toml data_loader`
- [ ] **Step 3: Implementar.** Extrair de `fetch_update` uma função privada que busca os dois arquivos com ETag, combina com o cache, valida e devolve o par com a `Meta`, ou "nada mudou" no 304 duplo; as três públicas partem dela. O 304 duplo equivale a "igual ao que está em uso", porque o cache só conta para os ETags nas mesmas condições em que `load_data` o usa.
- [ ] **Step 4: Rodar** `cargo test --manifest-path app/src-tauri/Cargo.toml`. Esperado: tudo passa, inclusive os testes antigos.
- [ ] **Step 5: Commit** `refactor: consulta da rota publicada separada do download`.

---

### Task 8: App: aplicar a rota sem reiniciar

**Files:**
- Modify: `app/src-tauri/src/{state,core,full_guide,hotkeys,lib,data_loader}.rs`, `config.rs` (só o comentário de `auto_update_data`: consulta ao abrir, baixa no clique)
- Test: `state.rs`, `core.rs`

**Interfaces:**
- Consumes: `update_available`, `download_update` (Tarefa 7).
- Produces:
  - `Tracker::change_route(&mut self, route: &Route)`
  - em `full_guide.rs`: `#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize)] #[serde(rename_all = "camelCase")] pub enum GuideUpdate { #[default] None, Available, Applying, Failed }` e `FullGuide.update: GuideUpdate`
  - `AppCore.update: GuideUpdate`, `AppCore.data_hash: String` (preenchido em `run()`, como `progress_writable`)
  - `AppCore::on_update_available(&mut self) -> Vec<Effect>`
  - `AppCore::on_update_result(&mut self, r: Result<Option<LoadedData>, String>) -> Vec<Effect>`
  - `HotkeyAction::UpdateGuides`, `Effect::UpdateGuides`, `Effect::SyncTray`
  - comando Tauri `update_guides(app: AppHandle)`, que só chama `dispatch(&app, HotkeyAction::UpdateGuides)`

- [ ] **Step 1: Teste que falha em `state.rs`.** Trocar a rota com o app aberto equivale a reabri-lo:

```rust
#[test] fn change_route_equals_reopening_and_keeps_area_level() {
    // dois personagens em zonas diferentes, com passos feitos; AreaGenerated já aplicado ao atual
    // rota nova: uma zona inserida antes das duas
    let reopened = Tracker::new(t.progress().clone(), &new);
    t.change_route(&new);
    assert_eq!(t.progress(), reopened.progress());
    assert_eq!(t.cursor().visit, old_visit + 1);
    assert_eq!(t.view(&new, &areas).area_level, Some(LEVEL));
}
```

- [ ] **Step 2: Testes que falham em `core.rs`:**

```rust
#[test] fn update_only_starts_when_available_and_only_once() {
    let mut c = core();
    assert_eq!(c.on_action(HotkeyAction::UpdateGuides), vec![]);
    assert_eq!(c.on_update_available(), vec![Effect::EmitView, Effect::SyncTray]);
    assert_eq!(c.on_action(HotkeyAction::UpdateGuides),
               vec![Effect::EmitView, Effect::SyncTray, Effect::UpdateGuides]);
    assert_eq!(c.on_action(HotkeyAction::UpdateGuides), vec![]);          // segundo clique
}
#[test] fn failed_update_keeps_route_and_progress_and_can_retry() {
    // após Applying, on_update_result(Err("sem rede".into()))
    assert_eq!(c.update, GuideUpdate::Failed);
    // rota, progresso e data_hash iguais aos de antes; nenhum SaveProgress
    assert!(c.view().notice.unwrap().contains("Não foi possível atualizar os guias"));
    assert!(c.on_action(HotkeyAction::UpdateGuides).contains(&Effect::UpdateGuides));
}
#[test] fn applied_update_swaps_route_and_clears_notice() {
    // on_update_result(Ok(Some(loaded))) == [EmitView, SaveProgress, SyncTray]
    // route, areas e data_hash novos; update == None; view().notice sem o aviso
}
#[test] fn update_no_longer_needed_clears_notice() {
    // on_update_result(Ok(None)) == [EmitView, SyncTray]; update == None
}
#[test] fn available_update_shows_in_both_windows() {
    // full_guide().update == Available
    // view().notice: "Há uma versão nova dos guias. Clique em Atualizar guias no guia completo (F11) ou na bandeja."
}
```

- [ ] **Step 3: Rodar e ver falhar.** `cargo test --manifest-path app/src-tauri/Cargo.toml`
- [ ] **Step 4: Implementar o núcleo.** `Tracker::new` e `change_route` compartilham o laço de reposicionamento; `change_route` mantém `current`, `area_level` e `off_route`. Os textos entram em `parts` de `AppCore::view()`: o de `Available` acima (tecla do config via `hotkey_label`), `Atualizando os guias…` e `Não foi possível atualizar os guias. Tente de novo.`.
- [ ] **Step 5: Ligar em `lib.rs`.** `spawn_data_update` vira `spawn_update_check`: chama `update_available` e, se `true`, `on_update_available`; erro só vai para o `eprintln!`. `Effect::UpdateGuides` lê `data_url` e `data_hash` sob o lock, solta-o, roda `download_update` em thread própria e entrega o resultado a `on_update_result` (erro também no `eprintln!`). `Effect::SyncTray` fica com braço vazio até a Tarefa 9. Registrar `update_guides` no `generate_handler!`. A consulta segue só com `auto_update` ligado. Apagar `fetch_update`, `UpdateOutcome`, `update_notice` e os testes deles que as funções novas já cobrem; portar para `download_update` os de limite de tamanho, corpo truncado, cache de outra build, combinação com 304, conexão recusada e tempo esgotado.
- [ ] **Step 6: Rodar** `cargo test --manifest-path app/src-tauri/Cargo.toml`. Esperado: tudo passa, sem avisos novos do compilador.
- [ ] **Step 7: Commit** `feat: rota nova aplicada sem reiniciar o app`.

---

### Task 9: App: "Atualizar guias" na bandeja e no guia completo

**Files:**
- Modify: `app/src-tauri/src/tray.rs`, `app/src-tauri/src/lib.rs`, `app/src/types.ts`, `app/src/full-guide.ts`, `app/src/full.ts`, `app/src/full.css`
- Test: `tray.rs`, `app/src/full-guide.test.ts`

**Interfaces:**
- Consumes: `GuideUpdate`, `Effect::SyncTray`, `HotkeyAction::UpdateGuides`, comando `update_guides`.
- Produces: `tray::set_update_item(app: &AppHandle, visible: bool)`; em `types.ts`, `FullGuide.update: 'none' | 'available' | 'applying' | 'failed'`; `bindHeaderActions(root, { onClose, onUpdate })`.

- [ ] **Step 1: Testes que falham.** Em `tray.rs`: `assert_eq!(action_for("tray-update"), Some(HotkeyAction::UpdateGuides));`. Em `full-guide.test.ts` (acrescentar `update: 'none'` ao objeto `base`):

```ts
test('sem atualização, nada aparece', () => {
  render();
  expect(root.querySelector('.atualizacao')).toBeNull();
});
test('rota nova mostra o botão, também sem atos', () => {
  for (const over of [{}, { acts: [] }]) {
    render({ update: 'available', ...over });
    expect(root.querySelector('.atualizacao')!.textContent).toContain('Há uma versão nova dos guias.');
    expect(root.querySelector('button.atualizar')!.textContent).toBe('Atualizar guias');
  }
});
test('durante a atualização o botão fica desligado', () => {
  render({ update: 'applying' });
  const b = root.querySelector<HTMLButtonElement>('button.atualizar')!;
  expect([b.disabled, b.textContent]).toEqual([true, 'Atualizando…']);
});
test('falha permite tentar de novo', () => {
  render({ update: 'failed' });
  expect(root.querySelector('.atualizacao')!.textContent).toContain('Não foi possível atualizar os guias.');
  expect(root.querySelector<HTMLButtonElement>('button.atualizar')!.disabled).toBe(false);
});
test('o clique chama onUpdate uma vez, mesmo após re-render', () => {
  const onUpdate = vi.fn();
  bindHeaderActions(root, { onClose: () => {}, onUpdate });
  render({ update: 'available' });
  render({ update: 'available' });
  root.querySelector<HTMLButtonElement>('button.atualizar')!.click();
  expect(onUpdate).toHaveBeenCalledTimes(1);
});
```

- [ ] **Step 2: Rodar e ver falhar** (`cargo test` e `pnpm --dir app vitest run`).
- [ ] **Step 3: Implementar o guia completo.** `div.atualizacao` logo abaixo do `.cab`, `position: sticky; top: 0` e fundo `#141414`: a janela abre rolada até o passo atual, e um botão só no topo não seria visto. `onUpdate` chama `invoke('update_guides')`.
- [ ] **Step 4: Implementar a bandeja.** Item `tray-update` ("Atualizar guias") inserido na posição 0 com `Menu::insert_items` e retirado com `Menu::remove`; menu, item e `Mutex<bool>` (evita inserir duas vezes) ficam em estado gerenciado, lido com `try_state`, porque pode não haver bandeja. `Effect::SyncTray` chama `set_update_item` com `true` em `Available` e `Failed`. Ele roda só fora da thread principal e sem o lock do núcleo.
- [ ] **Step 5: Rodar** `cargo test`, `pnpm --dir app vitest run` e `pnpm --dir app build`. Esperado: tudo passa.
- [ ] **Step 6: Conferir no app, com servidor local.** Pedir ao Bruno que feche o app dele (os atalhos globais conflitam). Preparar uma pasta com cópias de `data/route.json` (um texto alterado e uma zona repetida inserida no início) e de `data/areas.json`, e um `config.toml` com `data_url = "http://127.0.0.1:8765"` em pastas XDG temporárias, para não tocar no progresso real.

```bash
python3 -m http.server 8765 --bind 127.0.0.1 --directory /tmp/poe2-rota-teste
```

```bash
cd /home/bruno/GitHub/poe2-overlay/app && POE2_DATA_UPDATE=1 XDG_CONFIG_HOME=/tmp/poe2-teste/config XDG_STATE_HOME=/tmp/poe2-teste/state XDG_CACHE_HOME=/tmp/poe2-teste/cache pnpm tauri dev
```

  Verificar:
  1. Aviso no overlay, botão no guia completo e item na bandeja (menu também pelo D-Bus). A documentação confirma a API de menu, mas não o efeito de mudá-lo em execução com a libappindicator. Se o item não aparecer, deixá-lo fixo e usar `MenuItem::set_enabled`, e contar ao Bruno.
  2. Com alguns passos marcados, clicar: o texto muda sem reiniciar, os passos continuam marcados e aviso, botão e item somem.
  3. Reabrir o app: a rota nova continua e nada aparece.
  4. Alterar a rota, reabrir, parar o servidor e clicar: mensagem de falha e guia intacto. Religar e clicar: funciona.
  5. Abrir com o servidor parado, e depois com `auto_update_data = false`: nada aparece.
- [ ] **Step 7: Commit** `feat: botão Atualizar guias na bandeja e no guia completo`.

---

### Task 10: Fechamento

**Files:**
- Delete: `.github/workflows/guides-probe.yml`
- Modify: `HANDOFF.md`, `docs/superpowers/specs/2026-12-24-guias-em-dia-design.md` (só se a execução mudou alguma decisão)

- [ ] **Step 1: Apagar o workflow de teste**, cujo papel acabou na Tarefa 1.
- [ ] **Step 2: Atualizar o `HANDOFF.md`**, sobrescrevendo o que envelheceu:
  - "Guias em dia": o que confere, quando roda, a issue `guias-em-dia`, a regra das 3 falhas e o commit mensal do bot (se um push for recusado, dar `git pull` antes);
  - a confirmação dos 60 dias: data prevista e comando do Step 5 da Tarefa 2;
  - "Data loader (Fase 4)": agora consulta ao abrir e só baixa no clique; tirar "a rota nova vale na próxima abertura";
  - "Atualizar os guias": fontes mudadas e `sources-seen.json`, que precisa ir no commit para o aviso fechar;
  - números de testes e próximos passos.
- [ ] **Step 3: Rodar as três suítes** e `uv run --project pipeline --frozen poe2route validate --offline`. Esperado: tudo passa.
- [ ] **Step 4: Commit** `docs: guias em dia no HANDOFF; remove o teste das fontes`.
- [ ] **Step 5: Conferir o ciclo completo [sessão principal].** Depois do push, disparar `guides-check.yml`: verde e nenhuma issue aberta. O Bruno testa com o jogo aberto na próxima rota publicada: aviso, clique e progresso mantido.
