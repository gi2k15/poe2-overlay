# Ajustes do guia completo: F8 só no jogo, atos colapsáveis, recompensas na luta, conclusão por passo

Data: 2026-12-19 · Estende o [guia completo](2026-12-18-guia-completo-design.md) · **Status: aguardando aprovação do Bruno**

## Por quê

Quatro ajustes pedidos pelo Bruno depois de usar o guia completo (F8):

1. F8 abre o guia completo mesmo com outro app em foco; deve abrir só com o PoE2 em foco.
2. Os atos devem poder ser recolhidos (hoje só as visitas/zonas são `<details>`).
3. Recompensas ("Ganhe +30 de Spirit", "Escolha uma recompensa…") não devem ser um passo da zona, e sim aparecer como recompensa de uma luta.
4. Marcar passos como concluídos: clique alterna só aquele passo; Shift+clique alterna aquele e todos os anteriores para o mesmo estado.

## Decisões do Bruno (19/12)

- F8 é **corrigido**: só abre com o jogo em foco. *(Fechar com F8 continua valendo de qualquer janela, senão o guia fica preso na tela.)*
- Recompensa vira **campo do passo** da luta, exibido abaixo do texto ("Recompensa: …"); o passo solto some e não conta como etapa. Recompensa que não vem de luta (altar, monumento, quest) fica presa ao passo anterior mais próximo.
- Conclusão **por passo**; o passo "atual" é o **primeiro pendente a partir da zona onde o jogador está** (não da rota inteira).

## Objetivos

- F8 fora do jogo não abre o guia; F8 com o guia visível sempre fecha.
- Cada ato é uma seção recolhível (aberta por padrão o ato do passo atual; os outros recolhidos), sem perder o estado ao re-renderizar.
- O campo `reward` do passo aparece no overlay principal e no guia completo, sempre por `textContent`/`renderMarkup`.
- Clique alterna um passo; Shift+clique alterna o passo e todos os anteriores (na rota inteira, em ordem global) para o estado novo do passo clicado.
- O progresso antigo continua válido: passos antes do cursor antigo viram concluídos.

5. Legendas dos atalhos em cinza, **sempre visíveis** na parte inferior do frame (pedido adicional, 19/12).

## Não-objetivos

- Esconder o guia completo quando o jogo perde o foco (o Bruno precisa clicar nele, o que tira o foco do jogo).
- Mudar o formato das dicas (`tips`) ou dos passos opcionais.
- Marcar concluído passo a passo no overlay principal (ele só mostra o atual e avança como hoje).

## Anti-objetivos

- Perder o progresso de personagens existentes ou fazê-los saltar de zona.
- O passo atual do overlay ficar diferente do primeiro pendente mostrado no guia completo.
- Uma recompensa sumir da rota sem aparecer em passo nenhum (perda de conteúdo na migração).

## Design

### 1. F8 só com o jogo em foco

`full_window::decide_toggle` passa a receber também `game_active` (já mantido por `core.rs`/`focus.rs`). Regra: guia visível → oculta (qualquer foco); oculto e jogo ativo → mostra; oculto e jogo inativo → nada. `Effect::ToggleFullGuide` leva `game_active` (`HotkeyAction::ToggleFullGuide` já passa por `AppCore`, que conhece o estado). O handler continua só enfileirando (regra "nunca bloquear em handler de atalho").

### 2. Atos colapsáveis (só front)

Em `full-guide.ts` cada ato vira `<details class="ato-sec">` com `<summary>Ato N</summary>`. Aberto por padrão: o ato que contém o passo atual (primeiro pendente); se tudo estiver concluído, o último. O estado aberto/fechado escolhido pelo leitor é lembrado por ato em memória no front (sobrevive aos re-renders, que só trocam os filhos), sem gravar em disco.

### 3. Recompensa como campo do passo

- Schema (`contract/route.schema.json`): `step.reward` opcional (string, mesma marcação `{buff:}`). O tipo `kind: "buff"` sai do enum de **passo** (continua existindo como marcação de texto `{buff:…}`).
- Rust (`route.rs`): `Step.reward: Option<String>` (`serde(default)`); `StepView` e `full_guide::FullVisit.steps` carregam `reward`; o front mostra uma linha "Recompensa:" abaixo do texto, no overlay e no guia completo.
- Dados (`data/route.json`): os passos `kind: "buff"` (20 hoje, mais os que forem de "Escolha uma recompensa") são fundidos no passo imediatamente anterior da mesma visita (de preferência um `boss`): o texto vira `reward` (sem o "Ganhe " inicial quando fizer sentido), as `sources` do passo removido são somadas às do passo hospedeiro, e `optional` do hospedeiro não muda. Se o buff for o primeiro passo da visita, funde no próximo passo. Nenhuma recompensa se perde: um teste compara o conjunto de textos `{buff:…}` antes e depois.
- Pipeline (`poe2route validate`): aceita `reward`, valida a marcação dele como a do texto, e a regra "≥2 domínios + URL por passo" passa a olhar as `sources` do passo hospedeiro (já somadas).

### 4. Conclusão por passo

Modelo (`state.rs`): `CharProgress.done: BTreeSet<StepKey>` com `StepKey { area_id, occurrence, step }` (zona+ocorrência como na `Anchor`, para o progresso não depender do índice global quando a rota muda), serializado como lista de strings `"G1_2#1:0"`. *Chave por índice do passo dentro da visita: decisão minha; inserir um passo no meio de uma visita desloca as marcas dessa visita (aceito; um id por passo ficaria para depois).*

**Passo atual (decisão do Bruno, 19/12):** o `cursor` continua salvo e é a **posição no jogo**: `cursor.visit` só avança (log do jogo, Alt+↓, ou quando todos os passos da visita ficam concluídos por clique) e nunca recua por causa de uma marcação. O passo atual é o **primeiro passo pendente a partir de `(cursor.visit, 0)`** (na própria visita; se ela estiver toda concluída, o cursor avança para a próxima visita com pendência; se a rota inteira estiver concluída, o último passo). Marcar ou desmarcar um passo antes de `cursor.visit` só muda o visual do guia completo: não puxa o overlay para trás nem mexe na busca de zona do log (`apply` continua procurando só para frente).

- `apply` (entrar numa zona à frente): move `cursor.visit` e marca como concluídos todos os passos antes de `(nova visita, 0)` que estejam depois do cursor antigo (o que foi pulado vira "feito", como hoje); não desfaz desmarcações feitas antes do cursor antigo.
- `step_next` (Alt+↓): conclui o passo atual. `step_prev` (Alt+↑): desmarca o passo concluído mais próximo antes do atual dentro da visita; no passo 0 não faz nada, como hoje. Ambos continuam presos à visita.
- Guia completo: comando `toggle_step(visit, step, range: bool)` substitui `goto_step`. Sem `range`, alterna só esse passo. Com `range` (Shift), o estado novo é o oposto do estado atual do passo clicado, aplicado a ele e a todos os anteriores na ordem global da rota. Dica do cabeçalho: "Clique alterna um passo; Shift+clique alterna este e os anteriores."
- `StepView` ganha `done: bool` (e o guia completo também): o overlay principal mostra como feito todo passo da visita atual em `done`, e o contador "passo N/M" continua baseado no passo atual.
- Migração: `done` ausente no `progress.json` + cursor antigo → todos os passos antes do cursor entram em `done` ao carregar (sem reescrever o arquivo antes de algo mudar). Arquivo novo aberto por versão antiga continua legível (campo extra ignorado).
- Visual: passos em `done` riscados/apagados como o "feito" de hoje; o atual destacado; concluído à frente do atual aparece feito sem mudar o atual.

### 5. Legendas dos atalhos fixas na base

- Overlay principal: o `rodape` (já cinza `#999999`, com `hotkeyHint` e as fontes) passa a ficar **preso ao fim da janela** (coluna flex com o conteúdo crescendo e o rodapé com `margin-top: auto`), mesmo com poucos passos; nunca rola para fora.
- Guia completo: ganha um rodapé fixo (fora da área rolável), cinza `#999999`, com a legenda dos atalhos: `F8 fecha · Clique conclui o passo · Shift+clique conclui até aqui`. A tecla vem da config (`full_guide`), como o `hotkeyHint` do overlay.
- *Decisão minha:* interpretei "o frame" como as duas janelas; o texto do overlay continua o `hotkey_hint` atual, que passa a incluir também `F8 guia completo`.

## Abordagens consideradas

- **Recompensa:** campo do passo (escolhido) vs. manter passo mas com selo "recompensa" (não atende "não deve ser etapa") vs. lista de recompensas da visita (perde a ligação com a luta).
- **Conclusão:** conjunto por passo com cursor derivado (escolhido pelo Bruno) vs. manter só a posição e marcas visuais (descartada por ele). Chave do conjunto: `(areaId, ocorrência, passo)` (escolhida) vs. índice global (quebra a cada rota nova, justamente o que a Fase 4 resolveu).
- **F8:** decisão no núcleo com `game_active` (escolhida) vs. consultar o X11 dentro do handler (viola a regra de não bloquear).

## Riscos

1. **Migração de dados** da rota é o ponto mais sensível (20+ passos reescritos à mão em 6 atos). Mitigação: script/teste que garante que cada `{buff:…}` antigo aparece em algum `reward` e que a contagem de passos cai exatamente pelo número de fundidos.
2. **Cursor × log do jogo:** resolvido pelo piso `cursor.visit` (nunca recua por marcação); `apply` segue procurando só para frente.
3. **Rota nova da Fase 4:** `done` por `(area, ocorrência, passo)` sobrevive à troca de rota; passo novo numa zona já concluída aparece pendente só no guia completo, sem puxar o overlay.

## Decisões minhas (para o Bruno corrigir)

- `reward` é **uma string**; se dois `buff` seguidos caem no mesmo passo (G4_4_2), são unidos com "; ".
- Os `buff` hoje são 20 e nenhum abre uma visita; não há "Escolha uma recompensa" com outro `kind`. Fusão sempre no passo anterior. Casos em que o hospedeiro é `waypoint` e a ação vem no texto do buff (G3_16 altar, G4_5_1 capela): viram um passo `quest`/`info` com a ação no texto e a recompensa em `reward` (o passo de zona não é o hospedeiro).
- Passo com `reward` sempre cai nas regras de passo não-`move` (URL e ≥2 domínios); a regra 8 do `validate.py` passa a procurar `{buff:` também em `reward`, e `text` de passo não pode conter `{buff:` (só `reward` e dicas). Os fatos do pipeline não citam passos `buff`: nada a atualizar.
- Com `only_when_game_focused = false` não há detecção de foco e o F8 abre de qualquer janela (sem gating); o gating vale só com a opção ligada (padrão).
- O overlay principal passa a mostrar `done` por passo (`StepView.done`).

- Fechar com F8 vale de qualquer foco; só abrir exige o jogo.
- Ato aberto por padrão = o do passo atual; resto recolhido; sem persistir em disco.
- Shift+clique usa o estado novo do passo clicado para todos os anteriores.
- `kind: "buff"` sai do enum de passo (continua como marcação de texto).

## O que fica para o construtor

Texto exato da linha "Recompensa:" e estilo; formato exato de `StepKey` na serialização; script de migração dos dados; ajustes dos testes existentes (`goto_step`, `step_prev`, fixtures com passos `buff`); atualização dos fatos do pipeline (`pipeline/state/facts`) se citarem passos `buff`.
