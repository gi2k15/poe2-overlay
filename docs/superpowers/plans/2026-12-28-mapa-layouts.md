# Janela de mapa com layouts de zona: plano de implementação

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** mostrar, numa janela própria ao lado do guia, a imagem do layout da zona em que o jogador está, trocando sozinha pelo log e com `Alt+→` para a próxima imagem.

**Architecture:** a lista "zona → imagens" vai no campo opcional `layouts` do `route.json`. O núcleo (`core.rs`, sem Tauri) decide área, índice, visibilidade e o que baixar; uma thread única (`map_images.rs`) baixa para o cache e informa o estado; a camada Tauri junta os dois num `MapPayload` numerado e o envia à janela `map`, que é `override-redirect` como o overlay. A página lê a imagem pelo protocolo `asset`, com escopo só na pasta do cache.

**Tech Stack:** Rust (Tauri 2.13, serde, ureq 3.6), TypeScript sem framework (Vite, Vitest), Python (jsonschema, httpx, pytest).

**Spec:** `docs/superpowers/specs/2026-12-19-mapa-layouts-design.md`

## Global Constraints

- Textos de tela, comentários e mensagens em português do Brasil, com acentos; identificadores em inglês, como no código atual. Comentários só onde o motivo não é óbvio.
- Nunca bloquear em handler de atalho: ele só chama `dispatch`. Nunca segurar o lock do núcleo (`lock_core`) durante rede, disco ou chamada de janela.
- `layouts` ausente, `null` ou malformado nunca derruba o parse da rota: vira `None`, com `eprintln!` se malformado. `content_hash`, `validate_pair`, o cache de dados e as assinaturas de `data.rs`/`data_loader.rs` não mudam.
- Falta de rede ou imagem ruim nunca afeta o guia.
- Não versionar nenhuma imagem no repositório.
- Janela `map`: nenhuma regra do KWin; esconde por CSS, sem `hide()`/`show()` depois de criada; sem controles que exijam teclado.
- Valores: host fixo `https://raw.githubusercontent.com`; imagem PNG ou JPEG, até 5 MB (5 * 1024 * 1024); timeout de 10 s; pré-busca das próximas 2 visitas; janela 420×380, mínimo 240×220; opacidade padrão 0,82; rodapé `#999999`.
- Nenhuma dependência nova além da feature `protocol-asset` do `tauri` (Tarefa 9).
- Testes: `cargo test --manifest-path app/src-tauri/Cargo.toml`, `pnpm --dir app vitest run`, `uv run --project pipeline --frozen pytest pipeline/tests -q`. `cargo fmt` não está disponível: siga o estilo do arquivo.
- Cada tarefa termina com os testes passando e um commit (Conventional Commits) só dos arquivos dela; nunca `git add -A`. Subagentes não fazem fetch, pull, push nem tag, e não mudam versão (só a Tarefa 10 muda).

## Review Focus

1. Resposta 200 com HTML, corpo cortado ou grande demais → "indisponível", nada gravado no cache (Tarefa 6).
2. Trocar de zona ou apertar `Alt+→` rápido com download em andamento → nunca aparece a imagem anterior na zona nova, nem um estado velho por cima do novo (Tarefas 6 e 8).
3. Rota nova com menos imagens enquanto o jogador está na cidade → o índice lembrado não estoura e volta a 0 (Tarefa 5).
4. Seed maior que `u64` ou com zeros à esquerda → a zona continua sendo reconhecida (Tarefa 4).
5. Arquivo com assinatura válida que o WebKit não decodifica → a página diz "indisponível", sem ícone quebrado, e `Alt+→` tenta de novo (Tarefa 8).

## Decisões deste plano

- **Protocolo `asset`, não data URL.** Os eventos ficam pequenos (o PNG maior tem 758 KB) e o Rust não precisa de base64. O escopo estático fica vazio; no `setup`, `asset_protocol_scope().allow_directory(<pasta do cache>, false)` libera só a pasta real. Isso cobre `XDG_CACHE_HOME`, e `.cache` entra como segmento literal, então `requireLiteralLeadingDot` continua no padrão. Os nomes dos arquivos não começam com ponto.
- **Uma thread de download.** O pedido mais novo substitui a fila antiga entre um arquivo e outro; o primeiro erro encerra o pedido (sem insistir com a rede fora). Pior espera: um download em andamento, até 10 s.
- **Zona sem mapa também dispara a pré-busca** das próximas 2 visitas; cidade não dispara nada.
- **Estado numerado.** Todo `MapPayload` leva `revision` crescente e a página ignora o que for mais velho. É o que evita corrida entre as threads do log, dos atalhos e do download.
- **Seed como `String`:** só é comparada, e um número grande demais não pode fazer a zona se perder.

## Arquivos

| Arquivo | Papel |
|---|---|
| `data/route.json`, `contract/route.schema.json`, `contract/examples/route-full.json` | dados e contrato |
| `pipeline/src/poe2route/layouts.py` (novo) | conferências de `layouts` |
| `app/src-tauri/src/layouts.rs` (novo) | tipos, validação, URL e área → imagens |
| `app/src-tauri/src/map.rs` (novo) | área atual, instância, índice, `MapView`, `MapRequest` |
| `app/src-tauri/src/map_images.rs` (novo) | cache, download, fila e `MapPayload`, sem Tauri |
| `app/src-tauri/src/map_window.rs` (novo) | janela `map` e ligação com o Tauri |
| `app/map.html`, `app/src/{map,map-view}.ts`, `app/src/map.css` (novos) | página |

Ordem: 1 → 2; 1 → 3 → 5; 4 → 5 → 6 → 7 → 8 → 9 → 10. Execute na ordem numérica.

---

### Task 1: Campo `layouts` nos dados, no contrato e no validador

**Files:**
- Create: `pipeline/src/poe2route/layouts.py`, `pipeline/tests/test_layouts.py`
- Modify: `data/route.json`, `contract/route.schema.json`, `contract/examples/route-full.json`, `pipeline/src/poe2route/validate.py`, `pipeline/tests/test_contract.py`

**Interfaces:**
- Produces: `layouts.NO_LAYOUT: frozenset[str]` = `{"G1_1", "G2_6", "G4_5_1"}`; `layouts.layout_issues(route: dict, areas_rows: list[dict]) -> list[Issue]`. `layouts.py` importa `Issue` de `validate.py`; para evitar o ciclo, `validate_route` importa `layout_issues` dentro da função.
- Produces (dados): `route["layouts"] = {"sources": {id: {repo, commit, basePath, credit, license, outdated}}, "areas": {areaId: {source, images}}}`.

- [ ] **Step 1: Testes que falham.** Em `test_layouts.py`, com uma rota mínima montada no teste:
  - `test_route_without_field_is_silent`: sem `layouts`, `layout_issues(...) == []`.
  - `test_unknown_area_is_error`: chave `"G9_9"` → um `error` com `G9_9` na mensagem.
  - `test_unknown_source_is_error`: `source: "x"` fora de `sources` → `error`.
  - `test_missing_layout_warns_in_acts_1_to_4_only`: visita do Ato 1 sem chave → `warning`; do Ato 5 → nada; `G1_1`, `G2_6` e `G4_5_1` → nada; visita repetida → um só aviso.
  - `test_alt_area_key_counts`: visita `G4_8a` com `altAreaIds: ["G4_8b"]` e chave só em `G4_8b` → sem aviso.
  - `test_real_data`: sobre `data/route.json` e `data/areas.json`: `layout_issues == []`; 59 áreas, 83 imagens, 55 áreas `pol2` e 4 `exile-ui`; `areas["G2_12"]["images"]` com os 2 caminhos da tabela, nessa ordem; nenhum caminho com `Legend.png`; em toda lista, nenhum arquivo que não termine em `_Tile.png` vem depois de um que termine.

  Em `test_contract.py`, `test_schema_rejects_bad_layouts` (parametrizado, sobre `route-full.json`): commit com 39 caracteres; imagem `"../x.png"`, `"a/../x.png"`, `"/x.png"`, `"x.gif"`; `images: []`; fonte sem `outdated`; propriedade desconhecida. Cada caso gera ao menos um erro.

- [ ] **Step 2: Rodar** `uv run --project pipeline --frozen pytest pipeline/tests/test_layouts.py pipeline/tests/test_contract.py -q`. Esperado: FAIL.

- [ ] **Step 3: Schema.** `layouts` opcional na raiz, com `additionalProperties: false` em todos os objetos de campos fixos. Todos os campos da fonte são obrigatórios. `repo`: `^[A-Za-z0-9_.-]+/[A-Za-z0-9_.-]+$`; `commit`: `^[0-9a-f]{40}$`; `basePath`: `^(?!/)(?!.*(?:^|/)\.{1,2}(?:/|$)).+$`; itens de `images`: `^(?!/)(?!.*(?:^|/)\.{1,2}(?:/|$)).+\.(png|jpg|jpeg)$`, com `minItems: 1`; `outdated`: booleano. Acrescentar a `route-full.json` uma fonte `pol2` (valores abaixo) e a área `G2_3`, com `["G2_3 The Halani Gates/Halani_Gates_SC.png"]`.

- [ ] **Step 4: Dados.** Acrescentar `layouts` como última chave de `data/route.json`, sem mudar mais nada. O arquivo é exatamente `json.dumps(route, ensure_ascii=False, indent=2) + "\n"`: carregue, acrescente e grave assim; `git diff` só pode mostrar o bloco novo e a vírgula antes dele. `sources`:

```json
{
  "pol2": {"repo": "Kami-Guru/path-of-levelling-2", "commit": "4fb074906b2dbdd6b60d97c07cd8957efb6b869c", "basePath": "assets/Layout Images/poe2", "credit": "PoL2 (Kami-Guru) / Lolcohol", "license": "MIT", "outdated": true},
  "exile-ui": {"repo": "Lailloken/Exile-UI", "commit": "299465000cdca442856a623f04b2c362aa9005e0", "basePath": "zones 2", "credit": "Exile-UI (Lailloken)", "license": "MIT", "outdated": true}
}
```

`areas`, lista completa (59 zonas, já conferida com as árvores dos dois commits; os erros de grafia, como `Cemetary` e `Drednought`, são das fontes e têm de ficar):

```json
{
  "G1_2": {"source": "pol2", "images": ["G1_2 Clearfell/Clearfell_1.png", "G1_2 Clearfell/Clearfell_2.png"]},
  "G1_3": {"source": "exile-ui", "images": ["g1_3 1.jpg", "g1_3 2.jpg"]},
  "G1_4": {"source": "pol2", "images": ["G1_4 The Grelwood/Grelwood_1.png"]},
  "G1_5": {"source": "pol2", "images": ["G1_5 The Red Vale/Red_Vale_1.png"]},
  "G1_6": {"source": "pol2", "images": ["G1_6 The Grim Tangle/Grim_Tangle_1.png", "G1_6 The Grim Tangle/Grim_Tangle_2.png", "G1_6 The Grim Tangle/Grim_Tangle_3.png"]},
  "G1_7": {"source": "pol2", "images": ["G1_7 Cemetary Of The Eternals/Cemetary_1.png", "G1_7 Cemetary Of The Eternals/Cemetary_2.png"]},
  "G1_9": {"source": "pol2", "images": ["G1_9 Tomb Of The Consort/Consort_1.png"]},
  "G1_8": {"source": "pol2", "images": ["G1_8 Mausoleum Of The Praetor/Praetor_1.png"]},
  "G1_11": {"source": "pol2", "images": ["G1_11 Hunting Grounds/Hunting_1.png"]},
  "G1_12": {"source": "exile-ui", "images": ["g1_12 1.jpg", "g1_12 2.jpg"]},
  "G1_13_1": {"source": "pol2", "images": ["G1_13_1 Ogham Farmlands/Farmlands_1.png", "G1_13_1 Ogham Farmlands/Farmlands_2.png", "G1_13_1 Ogham Farmlands/Farmlands_Una_Tile.png"]},
  "G1_13_2": {"source": "pol2", "images": ["G1_13_2 Ogham Village/Ogham_Village_1.png"]},
  "G1_14": {"source": "pol2", "images": ["G1_14 The Manor Ramparts/Manor_Ramparts.png"]},
  "G1_15": {"source": "pol2", "images": ["G1_15 Ogham Manor/Ogham_Manor_Floor_1.png", "G1_15 Ogham Manor/Ogham_Manor_Floor_2.png", "G1_15 Ogham Manor/Ogham_Manor_Floor_3.png"]},
  "G2_1": {"source": "pol2", "images": ["G2_1 Vastiri Outskirts/Vastiri_Outskirts_1.png"]},
  "G2_10_1": {"source": "pol2", "images": ["G2_10_1 Mawdun Quarry/Mawdun_Quarry_1.png", "G2_10_1 Mawdun Quarry/Mawdun_Quarry_2.png"]},
  "G2_10_2": {"source": "pol2", "images": ["G2_10_2 Mawdun Mine/Mawdun_Mine_1.png"]},
  "G2_3": {"source": "pol2", "images": ["G2_3 The Halani Gates/Halani_Gates_SC.png"]},
  "G2_2": {"source": "pol2", "images": ["G2_2 Traitor's Passage/Traitors_Passage_1.png", "G2_2 Traitor's Passage/Traitors_Passage_2.png"]},
  "G2_5_1": {"source": "pol2", "images": ["G2_5_1 Mastodon Badlands/Mastodon_Badlands_1.png"]},
  "G2_5_2": {"source": "pol2", "images": ["G2_5_2 The Bone Pits/Bone_Pits_1.png", "G2_5_2 The Bone Pits/Bone_Pits_2.png"]},
  "G2_4_1": {"source": "pol2", "images": ["G2_4_1 Keth/Keth_1.png", "G2_4_1 Keth/Keth_2.png", "G2_4_1 Keth/Keth_Head_Tile.png"]},
  "G2_4_2": {"source": "pol2", "images": ["G2_4_2 The Lost City/Lost_City_1.png"]},
  "G2_4_3": {"source": "pol2", "images": ["G2_4_3 Buried Shrines/Buried_Shrines_1.png", "G2_4_3 Buried Shrines/Buried_Shrines_2.png"]},
  "G2_7": {"source": "pol2", "images": ["G2_7 The Titan Grotto/Titan_Grotto_1.png", "G2_7 The Titan Grotto/Titan_Grotto_2.png"]},
  "G2_8": {"source": "pol2", "images": ["G2_8 Deshar/Deshar_1.png"]},
  "G2_9_1": {"source": "pol2", "images": ["G2_9_1 Path Of Mourning/Mourning_1.png", "G2_9_1 Path Of Mourning/Mourning_2.png"]},
  "G2_9_2": {"source": "pol2", "images": ["G2_9_2 The Spires Of Deshar/Spires_1.png", "G2_9_2 The Spires Of Deshar/Spires_Garukhan_Tile.png"]},
  "G2_12": {"source": "pol2", "images": ["G2_12_1 The Dreadnought/Dreadnought_1.png", "G2_12_2 Drednought Vanguard/Dreadnought_Vanguard_1.png"]},
  "G3_1": {"source": "pol2", "images": ["G3_1 Sandswept Marsh/image.png"]},
  "G3_3": {"source": "pol2", "images": ["G3_3 Jungle Ruins/Jungle_Ruins_1.png"]},
  "G3_4": {"source": "exile-ui", "images": ["g3_4 1.jpg", "g3_4 2.jpg", "g3_4 3.jpg"]},
  "G3_2_1": {"source": "pol2", "images": ["G3_2_1 Infested Barrens/Barrens_1.png"]},
  "G3_5": {"source": "pol2", "images": ["G3_5 Chimeral Wetlands/Wetlands_1.png"]},
  "G3_6_1": {"source": "pol2", "images": ["G3_6_1 Jiquani's Machinarium/Machinarium_1.png"]},
  "G3_6_2": {"source": "pol2", "images": ["G3_6_2 Jiquani's Sanctum/Sanctum_1.png"]},
  "G3_2_2": {"source": "pol2", "images": ["G3_2_2 The Matlan Waterways/Waterways_1.png"]},
  "G3_7": {"source": "pol2", "images": ["G3_7 The Azak Bog/Azak_Bog_1.png"]},
  "G3_8": {"source": "pol2", "images": ["G3_8 The Drowned City/image.png"]},
  "G3_9": {"source": "exile-ui", "images": ["g3_9 1.jpg"]},
  "G3_11": {"source": "pol2", "images": ["G3_11 Apex Of Filth/Filth_1.png"]},
  "G3_12": {"source": "pol2", "images": ["G3_12 Temple of Kopec/Kopec_Floor_1.png", "G3_12 Temple of Kopec/Kopec_Floor_2.png"]},
  "G3_14": {"source": "pol2", "images": ["G3_14 Utzaal/Utzaal_1.png", "G3_14 Utzaal/Utzaal_Boss_Tile.png"]},
  "G3_16": {"source": "pol2", "images": ["G3_16 Aggorat/Aggorat_1.png"]},
  "G3_17": {"source": "pol2", "images": ["G3_17 The Black Chambers/Chambers_1.png"]},
  "G4_1_1": {"source": "pol2", "images": ["G4_1_1 Isle of Kin/A4-01-Isle_of_Kin.png"]},
  "G4_1_2": {"source": "pol2", "images": ["G4_1_2 Volcanic Warrens/A4-02-Volcanic-Warrens.png"]},
  "G4_2_1": {"source": "pol2", "images": ["G4_2_1 Kedge Bay/A4-03-Kedge Bay.png"]},
  "G4_2_2": {"source": "pol2", "images": ["G4_2_2 Journey's End/A4-04-Journeys_End.png"]},
  "G4_5_2": {"source": "pol2", "images": ["G4_5_2 Solitary Confinement/A4-09-Solitary-Confinement.png"]},
  "G4_3_1": {"source": "pol2", "images": ["G4_3_1 Whakapanu Island/A4-06-Whakapanu_Island.png"]},
  "G4_3_2": {"source": "pol2", "images": ["G4_3_2 Singing Caverns/A4-07-Singing-Caverns.png"]},
  "G4_7": {"source": "pol2", "images": ["G4_7 Shrike Island/A4-05-Shrike Island.png"]},
  "G4_4_1": {"source": "pol2", "images": ["G4_4_1 Eye of Hinekora/A4-10-Eye of Hinekora.png"]},
  "G4_4_2": {"source": "pol2", "images": ["G4_4_2 Halls of the Dead/A4-11-Halls-of-the-Dead.png"]},
  "G4_8a": {"source": "pol2", "images": ["G4_8b Arastas/A4-12-Arastas.png"]},
  "G4_10": {"source": "pol2", "images": ["G4_10 The Excavation/A4-13-Excavation.png"]},
  "G4_11_1a": {"source": "pol2", "images": ["G4_11_1a Ngakanu/A4-14-Ngakanu.png"]},
  "G4_11_2": {"source": "pol2", "images": ["G4_11_2 Heart of the Tribe/A4-15-Heart-of-the-tribe.png"]}
}
```

Para reconferir com a árvore (opcional; use também `repos/Lailloken/Exile-UI/git/trees/299465000cdca442856a623f04b2c362aa9005e0`):

```bash
gh api 'repos/Kami-Guru/path-of-levelling-2/git/trees/4fb074906b2dbdd6b60d97c07cd8957efb6b869c?recursive=1' --jq '.tree[].path'
```

- [ ] **Step 5: `layout_issues`** e a chamada no fim de `validate_route` (`issues += layout_issues(route, areas_rows)`). Só percorre os atos presentes na rota, para `--acts` funcionar. Mensagem do aviso: `zona sem mapa em layouts: {areaId}`.

- [ ] **Step 6: Rodar** `uv run --project pipeline --frozen pytest pipeline/tests -q` e `uv run --project pipeline --frozen poe2route validate --offline`. Esperado: tudo passa; o validador sai com 0 e nenhuma linha cita `layouts`.

- [ ] **Step 7: Rodar** `cargo test --manifest-path app/src-tauri/Cargo.toml`. Esperado: PASS (o app atual ignora o campo).

- [ ] **Step 8: Commit** `feat(data): layouts de zona no route.json, com schema e validação`

---

### Task 2: Conferência online dos arquivos e aviso de imagens novas

**Files:**
- Modify: `pipeline/src/poe2route/layouts.py`, `pipeline/src/poe2route/cli.py` (`_validate`), `pipeline/src/poe2route/validate.py` (`EXPECTED_WARNING`), `scripts/update_guides.py`, `pipeline/README.md`
- Test: `pipeline/tests/test_layouts.py`, `pipeline/tests/test_cli.py`, `pipeline/tests/test_update_guides.py`

**Interfaces:**
- Consumes: `route["layouts"]` da Tarefa 1; `Fetcher.get_json(url, params)`, que levanta `FetchError`.
- Produces: `layouts.layout_tree_issues(fetcher: Fetcher, route: dict) -> list[Issue]`. Em `update_guides.py`: `LAYOUT_SOURCES: dict[str, str | None]` = `{"pol2": None, "exile-ui": "layouts_2"}` (id da fonte → branch; `None` é o padrão do repositório); `last_image_commit(repo, path, ref, get=None) -> tuple[str, str] | None` (sha e data `AAAA-MM-DD`); `layout_report(layouts: dict | None, get=None) -> list[str]`.

- [ ] **Step 1: Testes que falham.**
  - `test_layouts.py`, com `httpx.MockTransport` como em `test_cli.make_fetcher`: árvore com todos os arquivos → `[]`; um arquivo ausente → um `error` com o caminho completo; HTTP 403 numa fonte → um `warning` com `árvore de layouts não conferida`, e a outra fonte ainda é conferida; `"truncated": true` ou resposta sem `tree` → o mesmo `warning`; rota sem `layouts` → `[]` e nenhuma requisição.
  - `test_cli.py`, com o `validate` online: arquivo de layout ausente aparece na saída e o código é 1; com o GitHub fora do ar, o código é o mesmo da rota sem `layouts` e o aviso aparece; `check` nunca pede uma URL com `/git/trees/`.
  - `test_update_guides.py`: `ug.problems("warning [layouts] árvore de layouts não conferida: x") == []` (falha do GitHub não pode acionar o Claude). Substituir `test_layout_report_flags_only_post_1_0_sources` por `test_layout_report_compares_with_the_pinned_commit`: último commit de imagens igual no branch e no commit fixo → `sem imagens novas`; diferente → a linha contém `mais novas`, a data e `4fb0749`; erro de rede → `não deu para consultar`; `layouts` `None` → `["a rota não tem layouts"]`. O pedido do Exile-UI usa `sha=layouts_2`. Ajustar o `monkeypatch` de `layout_report` do arquivo para `lambda *a: []`.

- [ ] **Step 2: Rodar** os três arquivos. Esperado: FAIL.

- [ ] **Step 3: Implementar `layout_tree_issues`**: uma consulta por fonte usada em `areas`, a `https://api.github.com/repos/{repo}/git/trees/{commit}` com `params={"recursive": "1"}`. Só `type == "blob"` conta. Chamar em `cli._validate`, no ramo online e **fora** do `try` de `validate_online`; não chamar de `validate_online` nem de `check.py`, que rodam na conferência diária. `EXPECTED_WARNING` passa a `r"Ato [56] sem tabela de recompensas na wiki|árvore de layouts não conferida"`.

- [ ] **Step 4: Implementar o relatório** em `update_guides.py`. Repositório, pasta e commit vêm de `route["layouts"]["sources"]`. Para cada fonte, comparar o sha do último commit que mexeu na pasta a partir do branch com o mesmo a partir do commit fixo (`/commits?per_page=1&path=...&sha=...`). Remover `RELEASE_1_0`, `layout_source_date` e o comentário antigo. O cabeçalho da seção vira `- Fontes de layouts (janela de mapa):`. O relatório não altera `needs_review`. Em `build_prompt`, acrescentar a regra: `Não mexa em "layouts".`

- [ ] **Step 5:** em `pipeline/README.md`, uma frase no item `validate` sobre a conferência da árvore (só online; falha do GitHub é aviso).

- [ ] **Step 6: Rodar** `uv run --project pipeline --frozen pytest pipeline/tests -q`. Esperado: PASS.

- [ ] **Step 7: Commit** `feat(pipeline): confere os arquivos de layout e avisa de imagens novas`

---

### Task 3: Leitura de `layouts` no Rust

**Files:**
- Create: `app/src-tauri/src/layouts.rs`
- Modify: `app/src-tauri/src/route.rs` (campo em `Route`), `app/src-tauri/src/lib.rs` (`pub mod layouts;`)

**Interfaces:**
- Produces:

```rust
pub struct LayoutImage { pub url: String, pub credit: String, pub outdated: bool } // Debug, Clone, PartialEq, Eq
pub struct Layouts { /* privado */ }                                              // Debug, Clone
pub fn lenient<'de, D: Deserializer<'de>>(d: D) -> Result<Option<Layouts>, D::Error>;
impl Layouts { fn images(&self, key: &str) -> Option<Vec<LayoutImage>> }
// Em Route: #[serde(default, deserialize_with = "crate::layouts::lenient")] pub layouts: Option<Layouts>
impl Route { pub fn layout_images(&self, area_id: &str) -> Vec<LayoutImage> }     // vazio = sem mapa
```

- [ ] **Step 1: Testes que falham** (em `layouts.rs`, com JSON montado por `serde_json::json!` sobre `tests/fixtures/route-sample.json`):
  - `absent_or_null_is_none`: rota parseia e `layouts.is_none()`.
  - `malformed_is_dropped_whole_and_route_survives`: para cada caso, `parse_route(...)` é `Ok`, `visits().len() == 5` e `layouts.is_none()`. Casos: `"x"`, `[]`, `images` com número, `images` vazia, fonte inexistente, sem `outdated`, commit curto, `repo` igual a `"../x"`, `"a"` ou `"a/b/c"`, imagem `"../x.png"`, `"a/../x.png"`, `"a/./x.png"`, `"/x.png"` e `"a//x.png"`, `basePath` igual a `"../x"`.
  - `malformed_layouts_keep_the_pair_valid`: `validate_pair` com essa rota e `areas-sample.json` é `Ok`.
  - `unknown_fields_are_ignored`: campo extra na fonte e em `layouts` → `Some`.
  - `url_is_encoded_per_segment`, com dados embutidos (`load_embedded`): `G1_3` →
    `https://raw.githubusercontent.com/Lailloken/Exile-UI/299465000cdca442856a623f04b2c362aa9005e0/zones%202/g1_3%201.jpg`;
    a primeira de `G2_2` termina em `/assets/Layout%20Images/poe2/G2_2%20Traitor%27s%20Passage/Traitors_Passage_1.png`; `%`, `#`, `?` e `é` viram `%25`, `%23`, `%3F` e `%C3%A9`.
  - `variants_resolve_through_the_visit`: `G2_3a`, `G2_3s`, `G4_8b` e `G4_11_1b` devolvem o mesmo que `G2_3`, `G4_8a` e `G4_11_1a`, sem ser vazio; `G2_12` tem 2; `G1_1`, `G2_6`, `G4_5_1`, `G5_1` e `Nada` têm 0. Um caso montado com a chave só numa variante resolve pela área principal.
  - `embedded_covers_acts_1_to_4`: toda visita dos Atos 1–4, fora as três sem mapa, tem imagem, `outdated == true` e crédito não vazio.

- [ ] **Step 2: Rodar** `cargo test --manifest-path app/src-tauri/Cargo.toml layouts`. Esperado: erro de compilação.

- [ ] **Step 3: Implementar.** `lenient` lê um `Option<serde_json::Value>` e só depois converte e valida; qualquer falha vira `eprintln!("layouts ignorado: {motivo}")` e `Ok(None)`. A validação exige: `repo` com exatamente 2 segmentos; commit de 40 hexadecimais; nenhum segmento vazio, `.` ou `..`. Percent-encoding escrito à mão sobre os bytes UTF-8, mantendo só `A-Z a-z 0-9 - . _ ~`. `layout_images`: chave exata; senão, na primeira visita em que `Visit::matches(area_id)`, a chave de `area_id` da visita ou de um dos `alt_area_ids`.

- [ ] **Step 4: Rodar** a suíte Rust inteira. Esperado: PASS.

- [ ] **Step 5: Commit** `feat(app): lê os layouts de zona da rota`

---

### Task 4: Seed e última área no log

**Files:**
- Modify: `app/src-tauri/src/log/parser.rs`, `app/src-tauri/src/log/history.rs`, `app/src-tauri/src/state.rs:547` (só o auxiliar de teste)

**Interfaces:**
- Produces: `LogEvent::AreaGenerated { level: u32, area_id: String, seed: String }`; `LogHistory.last_area: Option<(String, String)>` (id e seed da última área gerada, inclusive cidade).

- [ ] **Step 1: Testes que falham.**
  - `area_generated` passa a esperar `seed: "2189550375".into()`.
  - `huge_seed_is_still_an_area`: `with seed 99999999999999999999999` → `Some(AreaGenerated { .. })` com a seed por extenso; `with seed 007` → `"007"`.
  - Em `history.rs`, `remembers_the_last_area`: gerar `G1_2` seed 1 e depois `G1_town` seed 5 → `Some(("G1_town".into(), "5".into()))`; histórico vazio → `None`; `Async connecting to x.login.y:1` depois da área não a apaga.

- [ ] **Step 2: Rodar** `cargo test --manifest-path app/src-tauri/Cargo.toml log`. Esperado: FAIL.

- [ ] **Step 3: Implementar**: grupo de captura para a seed em `AREA_RE`, sem afrouxar as âncoras (os testes de falsificação pelo chat continuam valendo).

- [ ] **Step 4: Rodar** a suíte Rust inteira. Esperado: PASS.

- [ ] **Step 5: Commit** `feat(app): seed e última área gerada no log`

---

### Task 5: Estado do mapa no núcleo

**Files:**
- Create: `app/src-tauri/src/map.rs`
- Modify: `app/src-tauri/src/core.rs`, `app/src-tauri/src/lib.rs` (`pub mod map;` e braço provisório em `run_effects`)

**Interfaces:**
- Consumes: `Route::layout_images`, `LayoutImage`, `LogEvent::AreaGenerated.seed`, `LogHistory.last_area`.
- Produces:

```rust
// map.rs
#[derive(Default)] pub struct MapState { /* área atual (None na cidade), última instância (área, seed), índice */ }
impl MapState {
    pub fn enter(&mut self, area_id: &str, seed: &str, areas: &Areas);
    pub fn clear(&mut self);                    // esquece só a área atual
    pub fn current(&self) -> Option<&str>;
    pub fn remembered(&self) -> Option<&str>;   // área da última instância
    pub fn index(&self, count: usize) -> usize; // sempre < count; 0 se count == 0
    pub fn advance(&mut self, count: usize);
    pub fn reset(&mut self);                    // índice 0
}
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MapRequest { pub show: Option<String>, pub urls: Vec<String> } // `show`, se houver, é urls[0]
#[derive(Debug, Clone, PartialEq)]
pub struct MapView { pub visible: bool, pub edit_mode: bool, pub opacity: f64, pub index: usize,
                     pub count: usize, pub hotkey: String, pub image: Option<LayoutImage> }
// core.rs
Effect::ShowMap   // pede as imagens (exibida + pré-busca) e reenvia o estado à janela
Effect::EmitMap   // só reenvia o estado
impl AppCore {
    pub map: MapState                           // campo
    pub fn map_visible(&self) -> bool;
    pub fn map_view(&self) -> MapView;
    pub fn map_request(&self) -> MapRequest;
}
```

- [ ] **Step 1: Testes que falham.** Auxiliar `core_with_maps()`: a rota de exemplo (visitas `G1_1`, `G1_2`, `G1_3`, `G1_2`, `G1_4`) com `layouts` para `G1_2` = `a.png`, `b.png`, `G1_3` = `c.png` e `G1_4` = `d.png`, e log em `Watching`. Abaixo, letras são as URLs.
  - `entering_a_zone_requests_its_images_first`: entrar em `G1_2` → efeitos contêm `ShowMap`; `map_request()` = `show: a`, `urls: [a, b, c]` (a 2ª visita a `G1_2` não repete); `map_visible()`; `map_view()` com `index 0`, `count 2`, `hotkey "Alt+→"`, `opacity 0.82`.
  - `next_layout_cycles`: `NextLayout` → `[ShowMap]`, índice 1, `urls: [b, a, c]`; de novo → índice 0. Com uma imagem só (`G1_3`) → `[ShowMap]`, índice 0.
  - `next_layout_needs_a_visible_map`: `[]` sem imagens, na cidade, com F10 oculto e com `GameActive(false)`; em todos, o índice não muda.
  - `choice_belongs_to_the_instance`: índice 1 em `G1_2` seed 1 → cidade → `G1_2` seed 1 → índice 1; `G1_2` seed 2 → 0; `G1_3` e de volta a `G1_2` seed 1 → 0.
  - `town_clears_the_area`: `G1_town` → efeitos contêm `EmitMap`, `current() == None`, `!map_visible()`; o mesmo para `HideoutShoreline`.
  - `zone_without_map_still_prefetches`: entrar em `G1_1` → `ShowMap`, `show: None`, `urls: [a, b, c]`, `!map_visible()`.
  - `edit_mode_shows_the_empty_frame`: sem área e `edit_mode = true` → `map_visible()` e `image == None`; com F10 oculto → `false`.
  - `opening_mid_zone_shows_the_map`: `on_log_opened` com histórico terminado em `G1_2` → `ShowMap`; terminado em `G1_town` → área `None`; `last_area` `None` → área `None`. Reabrir o mesmo log mantém o índice.
  - `new_route_resets_only_when_images_changed`: índice 1 e rota aplicada com as mesmas imagens → 1; com outras → 0 e `ShowMap`; com o jogador na cidade e a rota nova deixando `G1_2` com 1 imagem → ao voltar à mesma instância, índice 0; rota sem `layouts` → `EmitMap` e `!map_visible()`.
  - `index_never_overflows`: `MapState` com índice 1 e `index(1) == 0`, `index(0) == 0`.

  Os testes existentes de efeitos exatos não mudam: sem `layouts`, nenhum efeito novo aparece.

- [ ] **Step 2: Rodar** `cargo test --manifest-path app/src-tauri/Cargo.toml core`. Esperado: erro de compilação.

- [ ] **Step 3: Implementar.** Em `on_log_line`, a área entra no mapa **depois** de `tracker.apply`, que move o cursor. Cidade e hideout: `Areas::is_town_or_hideout`. As próximas 2 visitas são as posições `cursor.visit + 1` e `+ 2`, todas as imagens de cada uma, sem repetir URL. As demais imagens da área seguem a ordem cíclica a partir da exibida. Regra única do efeito, usada ao trocar de área, abrir o log e aplicar rota: na área atual com `urls` não vazia → `ShowMap`; senão, se antes havia imagem → `EmitMap`; senão nada. Nos vetores existentes, o efeito novo entra no fim. `map_visible() = effective_visible() && (há imagens || edit_mode)`. Remover o comentário "Até existir a janela do mapa." Em `lib.rs`: `Effect::ShowMap | Effect::EmitMap => {} // ligados na criação da janela do mapa`.

- [ ] **Step 4: Rodar** a suíte Rust inteira. Esperado: PASS.

- [ ] **Step 5: Commit** `feat(app): núcleo acompanha a zona e o layout escolhido`

---

### Task 6: Download, cache e estado da imagem

**Files:**
- Create: `app/src-tauri/src/map_images.rs`
- Modify: `app/src-tauri/src/lib.rs` (`pub mod map_images;`)

**Interfaces:**
- Consumes: `MapRequest`, `MapView`, `data::fnv1a64`, `storage::write_atomic`, `data_loader::FETCH_TIMEOUT` (10 s; quem o passa é a Tarefa 9).
- Produces:

```rust
pub const MAX_IMAGE_BYTES: u64 = 5 * 1024 * 1024;
#[derive(Debug, Clone, PartialEq)] pub enum ImageState { Loading, Ready(PathBuf), Unavailable }
pub fn cached(dir: &Path, url: &str) -> Option<PathBuf>;  // confere tamanho e assinatura; apaga o inválido
pub fn fetch_image(dir: &Path, url: &str, timeout: Duration) -> Result<PathBuf, String>; // cache ou rede
pub fn run_queue(rx: Receiver<MapRequest>, dir: &Path, timeout: Duration, report: impl FnMut(&str, ImageState));

pub struct MapDisplay { /* url desejada, estado, revisão, Sender<MapRequest> */ }
impl MapDisplay {
    pub fn new(tx: Sender<MapRequest>) -> Self;
    pub fn request(&mut self, req: MapRequest);                       // URL nova: Loading; mesma URL: mantém o estado. Envia à fila
    pub fn set(&mut self, url: &str, state: ImageState) -> bool;      // false e sem efeito se não é a desejada
    pub fn payload(&mut self, view: MapView) -> MapPayload;           // revision + 1 a cada chamada
}
#[derive(Debug, Clone, PartialEq, Serialize)] #[serde(rename_all = "camelCase")]
pub struct MapPayload { pub revision: u64, pub visible: bool, pub edit_mode: bool, pub opacity: f64,
    pub index: usize, pub count: usize, pub hotkey: String, pub credit: String, pub outdated: bool,
    pub status: ImageStatus, pub image_path: Option<PathBuf> }
#[serde(rename_all = "lowercase")] pub enum ImageStatus { Empty, Loading, Ready, Unavailable }
```

- [ ] **Step 1: Testes que falham.** Servidor falso próprio com `TcpListener`, no modelo do de `data_loader.rs`, mas com corpo `Vec<u8>`, registro dos caminhos pedidos e `Content-Length` configurável.
  - `downloads_then_hits_the_cache`: PNG (`89 50 4E 47 0D 0A 1A 0A` + bytes) → `Ok`, bytes iguais; segunda chamada → `Ok` com 1 só requisição. JPEG (`FF D8 FF`) também passa. O nome não começa com ponto e muda quando só o commit da URL muda.
  - `bad_responses_leave_no_file`: HTML com 200, corpo vazio, 404, 302 para uma imagem válida, corpo menor que o `Content-Length` e corpo de `MAX_IMAGE_BYTES + 1` → `Err` e nenhum arquivo na pasta, nem `.tmp`.
  - `invalid_cache_file_is_replaced_once`: arquivo do cache trocado por `b"lixo"` → `Ok`, 1 requisição; se o servidor também devolver lixo → `Err`, 1 requisição, arquivo apagado.
  - `offline_and_silent_servers_fail_in_time`: conexão recusada → `Err`; servidor mudo com timeout de 300 ms → `Err` em menos de 3 s.
  - `queue_reports_only_the_shown_image`: pedido `show: a, urls: [a, b]` com cache vazio → relatos `[(a, Loading), (a, Ready)]`, e `b` fica no cache; repetir → `[(a, Ready)]`, sem requisições.
  - `queue_failure_stops_the_request_and_can_retry`: `a` com 500 → `[(a, Loading), (a, Unavailable)]` e `b` não é pedida; servidor recuperado e o mesmo pedido → termina em `Ready`.
  - `newest_request_wins`: dois pedidos já na fila → só o segundo é processado. `run_queue` termina quando o `Sender` some.
  - `late_result_does_not_change_the_screen`: `request(a)`, `request(b)`, `set(a, Ready) == false`; `payload` da visão de `b` continua `Loading`. `set(b, Ready) == true` → `Ready` com o caminho.
  - `payload_never_mixes_images`: desejada `a` pronta e visão já em `b` → `Loading`, `image_path == None`; visão sem imagem → `Empty`, crédito vazio; revisões estritamente crescentes; o JSON tem `editMode`, `imagePath` e `"status":"loading"`.

- [ ] **Step 2: Rodar** `cargo test --manifest-path app/src-tauri/Cargo.toml map_images`. Esperado: erro de compilação.

- [ ] **Step 3: Implementar.** Agente ureq com `timeout_global(Some(timeout))`, `http_status_as_error(false)` e `max_redirects(0)` (o host é fixo; só 200 vale). Corpo: `resp.body_mut().with_config().limit(MAX_IMAGE_BYTES).read_to_vec()`. Nome do arquivo: `format!("{:016x}", fnv1a64(url.as_bytes()))` + `.png` ou `.jpg`, conforme a extensão da URL. `cached` lê só o tamanho e os primeiros 8 bytes. `run_queue`: antes de cada URL, `rx.try_iter().last()` substitui o pedido em andamento.

- [ ] **Step 4: Rodar** a suíte Rust inteira. Esperado: PASS.

- [ ] **Step 5: Commit** `feat(app): download e cache das imagens de layout`

---

### Task 7: Geometria da janela do mapa

**Files:**
- Create: `app/src-tauri/src/map_window.rs` (por ora, só as constantes)
- Modify: `app/src-tauri/src/{config,core,geometry,placement,drag,lib}.rs`

**Interfaces:**
- Produces: `map_window::MAP: &str = "map"`; `map_window::MAP_TITLE: &str = "Mapa — poe2-overlay"`; `drag::MAP_MIN: (f64, f64) = (240.0, 220.0)`; `AppCore::set_map_geometry(&mut self, x: i32, y: i32, width: u32, height: u32) -> Vec<Effect>`; `geometry::beside(width: u32, height: u32, anchor: Rect, monitors: &[Rect], margin: u32) -> Rect`. `placement::{place, reposition}` e `drag::finish_drag` passam a aceitar a janela `map`, sem mudar de assinatura.

- [ ] **Step 1: Testes que falham.**
  - `config.rs`: `defaults_match_spec` passa a esperar `(420, 380, 0.82)` em `map`; `old_map_size_without_position_gets_the_new_default`: 300×300 sem `x`/`y` → 420×380 depois de `clamped()`, mantendo a opacidade 0.5 do arquivo; com `x` e `y` salvos → continua 300×300; 310×300 sem posição → não muda.
  - `core.rs`: `map_geometry_is_saved` → `[SaveConfig]` e `config.map` com os valores; config inválido → `[]`; `config.guide` intacto.
  - `geometry.rs`, `beside(420, 380, guia, monitores, 24)` com `r(x, y, w, h)`: guia `r(1516, 24, 380, 520)` em 1920×1080 → `r(1072, 24, 420, 380)`; guia `r(0, 24, 380, 520)` → `r(404, 24, 420, 380)` (não cabe à esquerda, vai à direita); guia `r(396, 24, 380, 520)` num monitor 800×600 → `r(0, 24, 420, 380)`; guia com `y = 900` em 1920×1080 → `y = 700`; guia `r(1930, 24, 380, 520)` com monitores 1920×1080 e, à direita dele, 2560×1440 → `x = 2334` (fica no monitor do guia); sem monitores → não entra em pânico.
  - `drag.rs`: `min_size_by_window`: `guide` (280, 200), `full-guide` (420, 320), `map` (240, 220); `take` com um arraste de `"map"` ignora `"guide"`.

- [ ] **Step 2: Rodar** `cargo test --manifest-path app/src-tauri/Cargo.toml`. Esperado: FAIL.

- [ ] **Step 3: Implementar.** A migração fica em `Config::clamped` (sem posição salva = falta `x` ou `y`). `beside`: monitor que contém o centro do guia (senão, o primeiro); esquerda, depois direita, depois a borda esquerda do monitor; `y` do guia, limitado para a janela caber. Em `placement::target`, para `MAP` sem posição salva, o retângulo do guia sai da mesma conta (com o mínimo do guia), lendo `lock_core(app).config.guide.clone()` e soltando o lock antes de qualquer chamada de janela. Trocar os `if label == FULL_GUIDE` por `match` com `MAP`. Em `drag::begin`, `MAP` também só arrasta com `edit_mode`.

- [ ] **Step 4: Rodar** a suíte Rust inteira. Esperado: PASS, sem avisos novos do compilador.

- [ ] **Step 5: Commit** `feat(app): geometria da janela do mapa`

---

### Task 8: Página do mapa

**Files:**
- Create: `app/map.html`, `app/src/map.ts`, `app/src/map-view.ts`, `app/src/map.css`, `app/src/map-view.test.ts`
- Modify: `app/src/types.ts`, `app/vite.config.ts` (entrada `map`), `app/src/layout.test.ts`

**Interfaces:**
- Consumes: evento `map-view` e comando `get_map`, ambos com o `MapPayload` da Tarefa 6 (o comando nasce na Tarefa 9); `installWindowDrag(host, targets)`; `installFullRepaint(doc, host)`, que devolve `invalidate`.
- Produces:

```ts
// types.ts
export interface MapPayload {
  revision: number; visible: boolean; editMode: boolean; opacity: number; index: number; count: number;
  hotkey: string; credit: string; outdated: boolean;
  status: 'empty' | 'loading' | 'ready' | 'unavailable'; imagePath: string | null;
}
// map-view.ts
export function createMapView(root: HTMLElement, toSrc: (path: string) => string, onPaint: () => void): (p: MapPayload) => void;
```

- [ ] **Step 1: Testes que falham** (`map-view.test.ts`, jsdom; `toSrc = (p) => 'asset:' + p`):
  - `ready`: `img` com `src` do caminho inteiro, inclusive com espaço; rodapé `Layout 1/2 · Alt+→` e `pré-1.0, pode divergir · PoL2 (Kami-Guru) / Lolcohol`.
  - `one image`: `Layout 1/1`, sem a tecla; `outdated: false` → a segunda linha é só o crédito.
  - `loading`: texto `baixando mapa…`, sem `img`, com crédito.
  - `unavailable`: `mapa indisponível · Alt+→ tenta de novo`, com crédito, mesmo com uma imagem só; a tecla vem do payload (`F6`).
  - `edit mode`: `.barra` e `.alca` uma vez cada, mesmo renderizando duas vezes, e classe `edicao`; com `empty`, o texto `posição do mapa` e nenhum rodapé; fora da edição, sem barra nem alça.
  - `visibility and opacity`: `visible: false` → `root.style.visibility === 'hidden'`; `opacity: 0.5` → `root.style.opacity === '0.5'`.
  - `older revision is ignored`: revisão 3 (`G1_4`) e depois 2 → a tela fica na 3; revisão igual também é ignorada.
  - `same image keeps the element`: dois payloads `ready` com o mesmo caminho → o mesmo nó `img`; caminho diferente → outro nó, nunca os dois juntos.
  - `undecodable image`: evento `error` no `img` → texto de indisponível, sem `img`; o próximo payload com o mesmo caminho cria um `img` novo; `error` de um `img` já trocado não faz nada.
  - `credit is text`: crédito `<b>x</b>` aparece literal, sem elemento `b`.
  - `onPaint` é chamado a cada payload aplicado e no `load` e no `error` da imagem.

  Em `layout.test.ts`: a regra de `.mapa img` tem `object-fit: contain`; a de `.mapa > .rodape` tem `color: #999999`; `vite.config.ts` contém `map.html`.

- [ ] **Step 2: Rodar** `pnpm --dir app vitest run`. Esperado: FAIL.

- [ ] **Step 3: Implementar.** `map.html` segue `index.html`: `<div id="mapa" class="mapa"></div>`, `styles.css`, `map.css` e `map.ts`. Barra: `Mapa · arraste para mover · Esc sai`. Moldura da edição tracejada, como `.guia.edicao`; reaproveitar `.barra` e `.alca`. A área da imagem é um item flex com `min-height: 0`, e a janela nunca rola. A opacidade vai no `#mapa` inteiro; o fundo é preto. `map.ts`: `invalidate = installFullRepaint(document, root)`; `installWindowDrag(root, { move: '.barra', resize: '.alca', ignore: 'button' })`; `listen('map-view')` antes de `invoke('get_map')`; `toSrc = convertFileSrc` de `@tauri-apps/api/core`; `onPaint = invalidate`.

- [ ] **Step 4: Rodar** `pnpm --dir app vitest run` e `pnpm --dir app build`. Esperado: PASS, e `app/dist/map.html` existe.

- [ ] **Step 5: Commit** `feat(app): página do mapa`

---

### Task 9: Janela `map` ligada ao app

**Files:**
- Create: `app/src-tauri/capabilities/map.json`
- Modify: `app/src-tauri/src/{map_window,lib,paths,unmanaged}.rs`, `app/src-tauri/Cargo.toml`, `app/src-tauri/Cargo.lock`, `app/src-tauri/tauri.conf.json`

**Interfaces:**
- Consumes: tudo das Tarefas 5 a 8.
- Produces: `paths::layouts_cache_dir() -> PathBuf`; `map_window::{create_map_window(app: &AppHandle, g: &WindowGeometry) -> tauri::Result<()>, start(app: &AppHandle), show_map(app: &AppHandle), emit_map(app: &AppHandle)}`; comando `get_map(app: AppHandle) -> MapPayload`; evento `map-view`.

- [ ] **Step 1: Testes que falham.** `paths.rs`: `layouts_cache_dir()` termina em `poe2-overlay/layouts` e é irmã de `data_cache_dir()`. `unmanaged.rs`: a ordem de reerguer vira a constante `STACK: [&str; 3]`, com teste `== ["map", "guide", "full-guide"]`.

- [ ] **Step 2: Rodar** `cargo test --manifest-path app/src-tauri/Cargo.toml`. Esperado: erro de compilação.

- [ ] **Step 3: Configuração.** `tauri` com `features = ["tray-icon", "protocol-asset"]`; em `app.security`: `"assetProtocol": { "enable": true, "scope": [] }`. `capabilities/map.json`: identificador `map`, janela `["map"]`, permissões só `["core:event:default"]`.

- [ ] **Step 4: `map_window.rs`.**
  - Estado gerenciado: `Mutex<MapDisplay>`. Ordem dos locks: primeiro ele, depois o do núcleo; nunca o contrário.
  - `show_map` e `emit_map`: com o lock do `MapDisplay`, ler `map_request()`/`map_view()` do núcleo num bloco curto, chamar `request` (só em `show_map`) e montar o `payload`; soltar os dois locks e só então `emit_to(MAP, "map-view", payload)`. Ler e enfileirar sob o mesmo lock impede que duas threads invertam os pedidos.
  - `start`: cria a pasta do cache, chama `app.asset_protocol_scope().allow_directory(&dir, false)` e sobe a thread de `run_queue` com `FETCH_TIMEOUT`; cada relato chama `set` e, se `true`, `emit_map`. Falha ao criar a pasta: `eprintln!` e segue.
  - `create_map_window`: como `create_window` do overlay, com `map.html`, `MAP_TITLE` e `MAP_MIN`, `make_unmanaged` antes do `show()`, `focusable(false)` e `set_ignore_cursor_events(true)` no fim. Sem o `handle.exit(0)` no `Destroyed`.

- [ ] **Step 5: `lib.rs`.**
  - `setup`: gerenciar o `MapDisplay` junto dos outros estados, antes de qualquer janela; criar a janela do mapa **antes** do overlay, para ficar por baixo. Se falhar, `eprintln!` e aviso em `core.warnings`; o guia abre assim mesmo. `map_window::start` antes de `spawn_watcher`. Registrar `get_map` no `generate_handler!`.
  - `run_effects`: `ShowMap` → `show_map`; `EmitMap` → `emit_map`; `ToggleVisible` também ajusta `set_ignore_cursor_events` da janela `map` com a mesma condição do guia e chama `emit_map`; `RaiseWindows` faz `reposition` na ordem mapa, guia, guia completo.
  - `set_edit_mode`: o mesmo para o mapa: clique, `emit_map` e, ao entrar, `reposition(MAP)`; ao sair, `finish_drag(MAP)`. Isso vale para Esc, F9, F10 e Sair.

- [ ] **Step 6: Rodar** `cargo test --manifest-path app/src-tauri/Cargo.toml`, `pnpm --dir app build` e `pnpm --dir app vitest run`. Esperado: PASS, sem avisos novos. O `Cargo.lock` muda (a feature traz `http-range`) e entra no commit.

- [ ] **Step 7: Commit** `feat(app): janela do mapa com o layout da zona`

**Conferência da sessão principal depois desta tarefa** (precisa de tela; feche o app do Bruno antes, por causa dos atalhos globais). Use pastas temporárias em `XDG_CONFIG_HOME`, `XDG_STATE_HOME` e `XDG_CACHE_HOME`, esta última com um espaço no nome, e um `config.toml` com `only_when_game_focused = false` e `log_path` num arquivo de teste. Rode `pnpm --dir app tauri dev` e acrescente ao log `2026/12/28 10:00:00 1 abc [DEBUG Client 1] Generating level 1 area "G1_2" with seed 1`. Esperado: o mapa de Clearfell aparece à esquerda do overlay; `Alt+→` troca; F9 mostra barra e alça; `G1_town` esconde.

---

### Task 10: Documentação e versão

**Files:**
- Modify: `app/README.md`, `HANDOFF.md`, `app/package.json`, `app/src-tauri/tauri.conf.json`, `app/src-tauri/Cargo.toml`, `app/src-tauri/Cargo.lock`, `pipeline/pyproject.toml`, `pipeline/uv.lock`

- [ ] **Step 1: `app/README.md`** (o repositório não tem README na raiz):
  - em "Mover e ajustar", o item **Mapa**: segue a zona atual; `Alt+→` troca a imagem ou tenta de novo; F9 move e redimensiona; opacidade em `[map]` do `config.toml`;
  - seção "Créditos dos mapas": `Kami-Guru/path-of-levelling-2` (MIT; mapas de Lolcohol, usados com autorização dos autores) e `Lailloken/Exile-UI` (MIT), com links; as imagens são baixadas dos repositórios originais, não redistribuídas; são anteriores ao 1.0 e podem divergir; não há mapas dos Atos 5 e 6 nem de The Riverbank, Valley of the Titans e Abandoned Prison.

- [ ] **Step 2: Versão `0.73.0`** (um `feat` sobe MINOR a partir de 0.72.1) nos quatro arquivos que a declaram e, nos dois lockfiles, só na entrada do próprio projeto (`poe2-overlay` e `poe2route`). O `pnpm-lock.yaml` não a declara.

- [ ] **Step 3: `HANDOFF.md`**, substituindo o que ficou velho, sem acumular: versão 0.73.0; contagem de testes; a janela `map` no parágrafo das janelas (ordem mapa, overlay, guia completo; `MapDisplay` antes do lock do núcleo; protocolo `asset` só na pasta do cache); imagens em `~/.cache/poe2-overlay/layouts/`; como corrigir um mapa (editar `layouts` no `route.json`, push, "Atualizar guias"); o item 3 dos próximos passos vira o roteiro de teste abaixo; a menção à Fase 5 no item 4 sai.

- [ ] **Step 4: Rodar** as três suítes das Global Constraints, `uv run --project pipeline --frozen poe2route validate --offline` e:

```bash
git grep -n "0\.72\.1"
```

Esperado: tudo passa; `0.72.1` só pode restar em docs históricos (`docs/superpowers/`).

- [ ] **Step 5: Commit** `chore: versão 0.73.0 (janela de mapa) e documentação`

**Só a sessão principal**, depois da revisão final do conjunto e do merge: tag anotada `v0.73.0` no commit da versão e `git push --follow-tags`. Não é passo de subagente. O push publica a rota nova; versões instaladas verão "Há uma versão nova dos guias" e ignorarão o campo `layouts`.

---

## Roteiro de teste no jogo (Bruno)

1. Abrir o app com o personagem já numa zona do Ato 1: o mapa aparece à esquerda do overlay sem trocar de zona.
2. Clicar em cima do mapa: o clique vai para o jogo.
3. Trocar de zona: o mapa troca. Na cidade, some. Voltar pelo portal depois de um `Alt+→`: a imagem escolhida continua.
4. F9: mover e redimensionar; Esc no meio de um arraste; reabrir o app e conferir a posição. F9 na cidade: moldura "posição do mapa".
5. F10, Alt+Tab e F11: o mapa some e volta junto com o overlay e nunca fica por cima do guia completo nem de outro programa.
6. Repaint: passar o mouse na barra em modo edição e trocar de zona várias vezes, sem piscar nem apagar. Se piscar, vale o plano B do design (janela opaca).
7. Sem internet, numa zona nova: "mapa indisponível"; religar e apertar `Alt+→`.
8. Legibilidade no Ato 4 (imagens largas) e, no Ato 1, anotar as zonas em que o mapa não bate com o jogo.
