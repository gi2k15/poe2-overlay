# Chefes e loot Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** todo chefe de área da rota tem um passo próprio, com o loot documentado no campo `reward`.

**Architecture:** só conteúdo. Cada tarefa edita um ato em `data/route.json` e os fatos correspondentes em `pipeline/state/facts/act-N.json`. O levantamento já foi feito (tabelas abaixo); quem executa confere cada linha na fonte, escreve o texto e valida.

**Tech Stack:** JSON; API do poe2wiki; `poe2route validate`.

**Spec:** `docs/superpowers/specs/2026-12-24-chefes-e-loot-design.md` (a seção "Níveis no cabeçalho" já está implementada).

## Global Constraints

- Nenhuma mudança no app, no schema ou no validador.
- Chefe = monstro **único** da área segundo a wiki, ou nome listado em "Bosses" da zona no Maxroll. Raros de nome fixo fora do Maxroll e chefes das áreas em `excluded` (Conquerors, Trials) ficam fora.
- `reward` é o que o chefe solta e, se for item de quest, o que se ganha ao entregá-lo. Garantido é escrito direto; único só como `pode cair {…}`, com fonte que cite aquele chefe **naquela área**. Sem loot documentado, sem `reward`. Nada é deduzido.
- `{buff:}` só em `reward` e só para bônus permanente.
- Cada passo de chefe tem ao menos 2 domínios, e uma das URLs tem de afirmar o loot. Toda URL citada consta em `facts/act-N.json`.
- Nomes de item em inglês, texto em português, redação própria. O detector de cópia não cobre as páginas de área nem o Maxroll: conferir isso lendo.
- Preservar o que já está certo nos passos (dicas de luta, `reward` existente). Loot citado no `text` passa para o `reward`, sem repetir.
- Formato: `json.dumps(..., ensure_ascii=False, indent=2)` mais `\n` no fim em `route.json`. Não mexer em `gameVersion`.
- Tarefas em sequência: todas editam `data/route.json`. Subagentes não fazem fetch, pull nem push.

## Review Focus

1. Loot do chefe homônimo do endgame atribuído ao da campanha: `The King in the Mists` derruba From Nothing, Ingenuity, Pragmatism e The Burden of Shadows só no Crux of Nothingness (Tarefa 1).
2. Item com nome parecido lido como drop: a página da Beira cita `Beira's Anguish`, mas não diz que ela o derruba (Tarefa 1).
3. Recompensa entregue por NPC ou por outro chefe atribuída ao chefe errado, como já acontece com Captain Hartlin (Tarefas 2 e 4).
4. Chefe pulável mostrado como obrigatório, ou bônus permanente do Ato 5 perdido porque o passo não avisa (Tarefa 5).
5. Fontes divergentes: escrever só a parte em que concordam e registrar a diferença no fato (Tarefas 3 e 5).

## Fontes e como conferir

- Página de área da wiki, seção "Points of interest": chefe e drop. URL citada: `https://www.poe2wiki.net/wiki/NOME_COM_UNDERSCORE`.
- Leitura só pela API, com **várias páginas na mesma chamada** (até 50) e alguns segundos entre chamadas; muitas chamadas seguidas passam a devolver a página "Just a moment...":

```bash
curl -sG -A poe2route https://www.poe2wiki.net/api.php -d action=query -d prop=revisions -d rvprop=content -d rvslots=main -d redirects=1 -d format=json -d formatversion=2 --data-urlencode "titles=Clearfell|Mud Burrow|The Grelwood"
```

- Itens de quest e de onde caem, numa consulta só (`items.drop_text` está preenchido; `drop_monsters` é que está vazio):

```bash
curl -sG -A poe2route https://www.poe2wiki.net/api.php -d action=cargoquery -d tables=items -d limit=300 -d format=json -d formatversion=2 --data-urlencode "fields=items.name,items.drop_text,items.description" --data-urlencode "where=items.class_id='QuestItem' AND items.is_in_game=true"
```

- **Únicos:** a mesma consulta com `items.rarity_id='unique' AND items.drop_text IS NOT NULL` devolveu 118 linhas em 24/12, nenhuma de chefe da campanha. A lista "pode cair" fica vazia, salvo fonte nova achada na conferência.
- Segundo domínio: o guia do Maxroll já citado (Atos 1 a 4) e `https://poe2db.tw/us/Act_N`.

Nas tabelas, "gema de skill 2" significa `Uncut Skill Gem de nível 2`; "support" e "spirit" seguem a mesma regra. A fonte do loot é a página da área na wiki, salvo indicação.

## Roteiro de cada tarefa

- [ ] **A. Conferir** as linhas da tabela do ato na API e no segundo domínio. Linha que não se confirme: não escrever o loot e relatar.
- [ ] **B. Fatos:** em `facts/act-N.json`, um fato por área com loot novo (`id` seguinte da sequência, `statement` em português, `kind` `boss` ou `reward`, `area`, `urls`). Corrigir o fato existente quando ele contradisser a tabela.
- [ ] **C. Rota:** editar os passos e incluir os novos na posição indicada.
- [ ] **D. Listar os chefes do ato** e comparar linha a linha com a tabela (troque o `1` final pelo ato):

```bash
python3 -c 'import json,sys; [print(z["areaId"], "opcional" if s["optional"] else "-", s["text"], "=>", s.get("reward")) for a in json.load(open("/home/bruno/GitHub/poe2-overlay/data/route.json"))["acts"] if a["act"]==int(sys.argv[1]) for z in a["zones"] for s in z["steps"] if "{boss:" in s["text"]]' 1
```

- [ ] **E. Validar** com `uv run --project pipeline poe2route validate --acts N`: saída 0, sem avisos nos Atos 1 a 4; nos Atos 5 e 6 só o aviso "sem tabela de recompensas na wiki".
- [ ] **F. Commit** só de `data/route.json` e `pipeline/state/facts/`, com a mensagem indicada na tarefa.

---

### Task 1: Ato 1

**Files:** Modify: `data/route.json`, `pipeline/state/facts/act-1.json`

| Área | Chefe | `reward` |
|---|---|---|
| Clearfell | Beira of the Rotten Pack | já certo; não citar Beira's Anguish |
| Mud Burrow | The Devourer | gema de skill 2 |
| The Grelwood | The Brambleghast | gema de skill 2 |
| The Grelwood | **novo, opcional:** Areagne, Forgotten Witch | support 1; vale na primeira vitória (Maxroll). Incluir no fim da 1ª visita, sem deslocar os outros passos |
| The Red Vale | The Rust King | Runed Skull Cap (item de quest) e gema de skill 3 |
| The Grim Tangle | The Rotten Druid | support 1 (sai do `text`) |
| Tomb of the Consort | Asinia | Asinia's Memorial Key Piece (sai do `text`) |
| Mausoleum of the Praetor | Draven | Draven's Memorial Key Piece (sai do `text`) |
| Cemetery of the Eternals | Lachlann of Endless Lament | Count Lachlann's Ring (item de quest) e gema de skill 3 |
| Hunting Grounds | The Crowbell | já certo; marcar `optional: true` (Maxroll) |
| Freythorn | The King in the Mists | acrescentar spirit 4 ao +30 de Spirit; página `The_King_in_the_Mists_(Freythorn)` |
| Ogham Village | The Executioner | support 1 (a gema de skill 5 é de Leitis, não do chefe) |
| Ogham Manor | Candlemass | já certo |

Sem `reward`: The Bloated Miller e Count Geonor.

- [ ] Passos A a F. Commit: `feat: chefes e loot do Ato 1`.

### Task 2: Ato 2

**Files:** Modify: `data/route.json`, `pipeline/state/facts/act-2.json`

| Área | Chefe | `reward` |
|---|---|---|
| Mawdun Mine | Rudja, the Dread Engineer | gema de skill 6 |
| Traitor's Passage | Balbala, the Traitor | Balbala's Barya (abre o {trial:Trial of the Sekhemas}) e gema de skill 6 |
| The Halani Gates (2ª visita) | **novo, opcional:** L'im the Impaler, antes de Jamanra | sem `reward`: as armas mágicas vêm dos corpos ao redor; isso pode ir no `text` |
| The Halani Gates | Jamanra, the Risen King | entregue por Zarka no caravan: gema de skill 7 (Maxroll, poe2db) |
| The Bone Pits | Iktab e Ekbab (luta dupla, um passo só) | Mastodon Tusks (item de quest) |
| Keth | Kabala, Constrictor Queen | acrescentar gema de skill 6–7 aos +2 pontos |
| The Titan Grotto | Zalmarath, the Colossus | The Flame Ruby (item de quest; sai do `text`) |
| The Spires of Deshar | Tor Gul, the Defiler | gema de skill 8 |
| The Spires of Deshar | **passo novo** (`kind: quest`, `optional: true`), logo após Tor Gul: monumento das Sisters of Garukhan | recebe o `reward` atual de +10% de resistência a raio, que não é loot do chefe |

Sem `reward`: Rathbreaker, Azarian (a Essence of Water vem da Water Goddess, passo que já existe) e Jamanra, the Abomination.

- [ ] Passos A a F. Commit: `feat: chefes e loot do Ato 2`.

### Task 3: Ato 3

**Files:** Modify: `data/route.json`, `pipeline/state/facts/act-3.json`

| Área | Chefe | `reward` |
|---|---|---|
| Sandswept Marsh | Rootdredge | gema de skill 9 (sai do `text`) |
| Jungle Ruins | Mighty Silverfist | acrescentar gema de skill 9 aos +2 pontos |
| Chimeral Wetlands | Xyclucian, the Chimera | Chimeral Inscribed Ultimatum (abre o {trial:Trial of Chaos}) e gema de skill 9 |
| Jiquani's Machinarium | Blackjaw, the Remnant | já certo; citar The Flame Core aqui e não no `text` |
| Jiquani's Sanctum | Zicoatl, Warden of the Core | Large Soul Core (item de quest; sai do `text`) e gema de skill 10 |
| The Azak Bog | Ignagduk, the Bog Witch | já certo; acrescentar Ignagduk's Ghastly Spear, para entregar a Servi |
| The Molten Vault | Mektul, the Forgemaster | The Hammer of Kamasa: entregue a Oswald por uma Uncut Skill Gem, um Artificer's Orb e a Forgemaster's Bench. **Sem o nível da gema** (Maxroll 10, poe2db 11) |
| Apex of Filth | The Queen of Filth | Temple Door Idol (item de quest; sai do `text`) |
| Temple of Kopec | Ketzuli, High Priest of the Sun | gema de skill 11 |
| Utzaal | Viper Napuatzi | gema de skill 11 e support 3 |

Sem `reward`: Doryani, Royal Thaumaturge.

- [ ] Passos A a F. Commit: `feat: chefes e loot do Ato 3`.

### Task 4: Ato 4

**Files:** Modify: `data/route.json`, `pipeline/state/facts/act-4.json`

| Área | Chefe | `reward` |
|---|---|---|
| Isle of Kin | The Blind Beast | Blank Greater Rune: Dannig, em Kingsmarch, troca por uma Greater Rune à escolha (sai do `text`) |
| Journey's End | Captain Hartlin | **corrigir:** Verisium Ingots, para Dannig transformar em Verisium Spikes. O `text` deixa de dizer que a vitória liberta Freya |
| Journey's End | **novo, opcional:** Omniphobia, Fear Manifest, logo após Hartlin. O `text` diz para voltar com as Verisium Spikes e libertar Freya, que se revela o chefe | recebe os `{buff:+2 pontos…}` que hoje estão em Hartlin, entregues por Tujen (Mist-shrouded Tome), e gema de skill 13 (Maxroll, poe2db) |
| Whakapanu Island | Great White One | já certo; citar Shark Fin aqui |
| Shrike Island | Scourge of the Skies | spirit 11–12 |
| Halls of the Dead | Yama The White | Silver Coin: entregue a Navali para ir ao Trial of the Ancestors, onde se ganham os +2 pontos; manter o trecho das tatuagens. Página `Yama_The_White_(boss)` |
| Arastas | Torvian, Hand of the Saviour | gema de skill 12 |

Sem `reward`: Krutog, The Prisoner, Diamora, Benedictus e Tavakai.

- [ ] Passos A a F. Em D, conferir que Hartlin não tem `{buff:}` e que Omniphobia tem: o validador só olha a área, então não acusa a troca. Commit: `feat: chefes e loot do Ato 4`.

### Task 5: Atos 5 e 6

**Files:** Modify: `data/route.json`, `pipeline/state/facts/act-5.json`, `pipeline/state/facts/act-6.json`

O validador não confere recompensas destes atos (a wiki não tem a tabela). Cada `{buff:}` precisa da descrição do item na consulta de itens de quest.

| Área | Chefe | Mudança |
|---|---|---|
| Plaza of Patrons | The Profane Colossus | `optional: true` (a wiki diz que é opcional); sem `reward` |
| The Grand Arena | Thrax, Cyclops of Trarthus | `optional: true`; Veronica: entregue a Cedrus por `{buff:+2 pontos de passiva de Weapon Set} (permanente)` |
| Eternal Pantheon | Phanos, Last Disciple of Auria | `optional: true`; sem `reward` (só "currencies", loot genérico) |
| The Hallowed Tombs | **novo, opcional:** Caelus, Blighted Knight, antes do passo de saída | sem `reward`; consta na página da área como único e no poe2db |
| Blighted Crypt | Heart of the Blight | `optional: true`; Gemcrust Skull: `{buff:+40 de Spirit} (permanente)`. Não citar a gema de nível 14: a wiki diz Spirit, o poe2db diz Skill |
| Den of Pleasure | Armando, the Showman | `optional: true`; `{buff:+2 pontos de passiva de Weapon Set} (permanente)` |
| Square of the Saviour | Lumerius, the Saviour | sem `reward`; dizer no `text` que os itens dele ficam num baú na área seguinte (página `Lumerius,_the_Saviour`) |
| Oriana's Dream | Oriana, the Fractured | `{buff:+2 pontos de passiva de Weapon Set} (permanente)` |
| Nexus of Nightmare | The Beast | `{buff:+2 pontos de passiva de Weapon Set} (permanente)`, ao falar com Doryani no Ziggurat Refuge; dizer no `text` que os itens ficam num baú lá (página `The_Beast`) |

Sem `reward`: Odyg, Ursea, The Vermin Lord, Siro, Paulius, Nero, Magnus, Asala, Doryani (the Prodigium) e Tavakai (the Ngakuramakoi).

**Mysterious Vial** (pedido do Bruno; não vem de chefe): `Elwynian` o entrega depois de desobstruir a roda-d'água; dá `{buff:+5% de vida máxima} (permanente)`. Fonte: `https://www.poe2wiki.net/wiki/Mysterious_Vial`. A área da roda-d'água ainda não foi apurada: descobrir na API (páginas `Elwynian` e das áreas do Ato 5) e acrescentar o passo nela, com `reward` e um segundo domínio. Se a área não se confirmar, não escrever e relatar.

Fonte dos livros de +2 pontos: `https://www.poe2wiki.net/wiki/Book_of_Specialisation` e `https://poe2db.tw/us/Act_N`.

- [ ] Passos A a F para os dois atos. Commit: `feat: chefes e loot dos Atos 5 e 6`.

### Task 6: Fechamento [sessão principal]

**Files:** Modify: `data/route.json` (`generatedAt`), `HANDOFF.md`; se já existir, `pipeline/state/sources-seen.json`

- [ ] **Step 1:** atualizar `generatedAt` para a hora UTC atual (`AAAA-MM-DDTHH:MM:SSZ`), uma vez só.
- [ ] **Step 2:** `uv run --project pipeline poe2route validate` nos seis atos: saída 0 e só os dois avisos dos Atos 5 e 6.
- [ ] **Step 3:** `uv run --project pipeline --frozen pytest pipeline/tests -q` e `cargo test --manifest-path app/src-tauri/Cargo.toml` (a rota é embutida no app): tudo passa.
- [ ] **Step 4:** abrir o F11 com `cd app && pnpm tauri dev` e conferir os `reward` mais longos (Mektul, Yama, Omniphobia) no overlay e no guia: sem corte nem marcação crua.
- [ ] **Step 5:** se a Tarefa 3 do plano "Guias em dia" já tiver rodado, `uv run --project pipeline poe2route sources --mark-seen`, para as URLs novas não abrirem a issue como "nunca revisada".
- [ ] **Step 6:** `HANDOFF.md`: o que foi feito e o que ficou sem fonte (chefes sem `reward`, divergências de Mektul e do Heart of the Blight, nenhum único documentado, conferir no jogo Caelus e os opcionais do Ato 5). Commit `docs: chefes e loot concluídos; HANDOFF`.

## Relação com "Guias em dia"

- Não há conflito de código. As Tarefas 3 e 6 daquele plano leem ou alteram `data/route.json` pelo `update-guides`: não rodar o script (nem as duas execuções) ao mesmo tempo que as Tarefas 1 a 5 daqui.
- **Decidido pelo Bruno (24/12): as páginas novas da wiki são vigiadas.** Não exige código (`watched_urls` já pega toda URL citada); só muda a contagem da Tarefa 3 de lá, que passa de 9 URLs para as que estiverem citadas quando ela rodar.
- Rota na `main` chega aos jogadores: enviar tudo junto, depois da Tarefa 6, desloca o progresso uma vez só. Os passos novos no meio da visita afetam `G2_3`, `G2_9_2`, `G4_2_2` e `G5_8_1`.
