# Data loader: rota e áreas atualizadas pelo GitHub (Fase 4)

Data: 2026-12-19 · Fase 4 do [design do overlay](2026-12-16-overlay-campanha-design.md) · **Status: aguardando aprovação do Bruno**

## Por quê

Hoje `data/route.json` e `data/areas.json` entram no binário por `include_str!` (`route.rs`, `load_embedded`), então qualquer ajuste da rota exige recompilar. A rota é escrita localmente (Claude Code) e vai para o GitHub pelo Bruno; o objetivo é que o app a receba sozinho, sem rebuild e sem trabalho manual, como pede o design original ("manter os dados atualizados sem trabalho do usuário"). Isso importa mais ainda no empacotamento (Fase 6).

## Objetivos

- Ao abrir, o app busca em segundo plano `route.json` e `areas.json` no `main` do repositório público (`gi2k15/poe2-overlay`), com ETag.
- Guarda a cópia em `~/.cache/poe2-overlay/data/` e a usa nas aberturas seguintes; sem rede, ou com dado inválido, usa a cópia em cache e, na falta dela, a embutida.
- **A rota nova só passa a valer na próxima abertura** (decisão do Bruno). O rodapé do guia avisa "Rota atualizada (versão do jogo X); reinicie para aplicar".
- O progresso do personagem continua no passo certo mesmo se a rota mudou (remapeamento por zona).

## Não-objetivos

- Trocar a rota durante a partida; botão ou atalho "aplicar agora".
- Baixar layouts de mapa (janela de mapa em espera; o carregador de imagens é outro assunto).
- Verificação de assinatura; o repositório é público e os dados são só texto/JSON, exibido sempre por `textContent`.
- Atualizar o próprio binário (Fase 6).

## Anti-objetivos

- O guia ficar vazio, travar ou demorar a abrir por causa da rede.
- Um download quebrado (JSON truncado, rota sem as áreas) substituir um dado bom.
- O progresso do Bruno pular para outra zona ou ser apagado por causa de uma rota nova.
- O app ficar preso a um dado velho em cache depois de ser atualizado para uma versão mais nova do binário.

## Fatos que moldam o design

- Sem cliente HTTP no app hoje (`Cargo.toml`: tauri, serde, serde_json, toml, regex, global-shortcut, x11rb).
- O progresso guarda `CharProgress { cursor: { visit, step }, level }` por personagem (`state.rs`). `Tracker::new` só faz `clamp_cursor` se a rota encolheu: se uma visita for inserida ou removida antes do cursor, o número passa a apontar para outra zona.
- Já existe `storage::write_atomic` (arquivo temporário + rename) e o padrão "arquivo inválido nunca é sobrescrito / vai para `.corrupt`".
- `GuideView.notice` já existe e mostra um aviso no rodapé.
- A rota tem `gameVersion` e `generatedAt`. **`generatedAt` não vem sendo atualizado ao editar a rota** (ficou `2026-12-18T00:00:00Z` mesmo com os Atos 2 a 6 de 19/12), então não serve para decidir qual cópia é a mais nova.
- `raw.githubusercontent.com` guarda cache por ~5 minutos; uma rota recém-enviada pode levar esse tempo para chegar.
- Os esquemas JSON estão em `contract/` (`route.schema.json`, `areas.schema.json`); o app Rust só faz `serde` hoje.
- `scripts/update-guides` (Python) é quem hoje atualiza `areas.json` e a rota do lado do desenvolvedor.

## Abordagens consideradas

### 1. Quando a rota nova vale

- **Na próxima abertura (escolhida pelo Bruno):** simples; nada muda no meio da campanha.
- Na hora, com remapeamento: recebe correção sem reiniciar, mas o guia pode pular no meio da partida.
- Só quando o Bruno mandar (atalho): mais controle e mais uma tecla.

### 2. Como remapear o progresso (minha escolha: A)

- **A. Âncora por zona.** Cada `CharProgress` ganha `anchor: { areaId, occurrence }` (qual ocorrência daquela zona na rota; campo opcional, arquivos antigos continuam válidos). Ao abrir, se a visita no número salvo não é a da âncora, o app procura a mesma zona e ocorrência na rota nova; se não achar, a mais próxima do mesmo `areaId`; senão, mantém o `clamp` atual. Não muda o formato da rota.
- B. ID fixo por visita no `route.json`: robusto a reordenar, mas muda o formato e o trabalho de escrita de todos os atos.
- C. Só ajustar o número: quebra ao editar uma visita no meio.

### 3. Qual cópia vale ao abrir (minha escolha)

Cache válido vence a cópia embutida, **a menos que o cache tenha sido baixado por um binário com dados embutidos diferentes**: o `meta.json` guarda `embeddedHash` (hash, calculado em tempo de execução, do `route.json`+`areas.json` embutidos; sem `build.rs`). Hash diferente, ignora o cache e usa a embutida até o próximo download. Assim, atualizar o app, ou editar a rota local no desenvolvimento, nunca deixa o guia preso a um dado velho. (Versão do pacote não serve: está em `0.1.0` e não muda entre builds. `generatedAt` também não serve, ver acima.) *Decisão minha, resposta ao builder check.*

## Design

### Onde mora o dado

`~/.cache/poe2-overlay/data/`: `route.json`, `areas.json`, `meta.json` (`{ embeddedHash, routeEtag, areasEtag, fetchedAt, gameVersion }`). Escrita atômica por arquivo, `meta.json` por último.

### Download (camada Tauri, módulo novo `data_loader.rs`)

- Roda **uma vez na abertura, numa thread de fundo**, depois do `setup`; nunca no handler de atalho nem com o lock do núcleo preso. Timeout curto (10 s por arquivo). Cliente HTTP bloqueante pequeno (proposta: `ureq` com TLS rustls; **confirmar versão e API atuais na documentação ao planejar**).
- URLs: `https://raw.githubusercontent.com/gi2k15/poe2-overlay/main/data/{route,areas}.json`, com `If-None-Match` do ETag guardado. `304` → nada a fazer. Base configurável em `config.toml` (`data_url`) e desligável (`auto_update_data = false`), para quem quiser a cópia embutida pura.
- **Validação antes de substituir:** os dois arquivos são baixados para memória, tamanho máximo (ex.: 5 MB cada), `parse_route` e `parse_areas` passam, `acts` não vazio, e **todo `areaId` da rota (e `altAreaIds`) existe no `areas.json` novo**. Só se o par for válido é gravado no cache (areas, route, meta). Qualquer falha: `eprintln!`, cache anterior intacto.
- Em caso de sucesso com conteúdo novo, emite o aviso "Rota atualizada (versão do jogo X); reinicie para aplicar" pelo `notice` do guia.

### Escolha ao abrir (substitui `load_embedded` no `setup`)

`load_data()`: tenta o cache (arquivos presentes, `embeddedHash` igual e `auto_update_data` ligado, par válido pelos mesmos testes); senão devolve a embutida. Nunca falha: a embutida é validada em teste.

### Remapeamento do progresso (núcleo, sem Tauri)

- `CharProgress.anchor: Option<Anchor>`; `Tracker` grava a âncora sempre que o cursor muda (avanço pelo log, Alt+↓/↑, clique do guia completo).
- `Tracker::new` passa a **reancorar** cada personagem contra a rota carregada antes do `clamp`, pela regra da abordagem A; o passo (`step`) é limitado ao número de passos da visita encontrada.
- Progresso sem âncora (arquivos de hoje): sem mudança de comportamento, e a âncora é gravada na primeira vez que o cursor mexer.

### Config

`[data]`-style no topo do `config.toml`: `auto_update_data` (padrão `true`) e `data_url` (padrão acima). Config antigo continua válido (`serde(default)`).

### Lado do desenvolvedor

`scripts/update-guides` passa a atualizar `generatedAt` ao final, se a rota mudou (hoje ninguém atualiza; ajuste pequeno, mas o rodapé e o `meta.json` mostram `gameVersion`, não `generatedAt`).

## Riscos

1. **Atraso de ~5 min do `raw.githubusercontent`:** uma rota recém-enviada pode não chegar na abertura seguinte. Aceitável; ETag e a abertura seguinte resolvem.
2. **Dependência do GitHub / do repositório continuar público:** sem rede o app usa o cache ou a embutida; nada quebra.
3. **Rota válida mas errada:** a validação só garante forma e referências, não conteúdo. A revisão do conteúdo continua sendo do Bruno antes de subir (`scripts/update-guides` e o validador do pipeline).
4. **Remapeamento por zona repetida** (Halani Gates, Clearfell, Grelwood aparecem mais de uma vez): a regra "mesma ocorrência" pode errar se a rota nova adicionar uma visita à mesma zona antes. Mitigação: cair para a visita mais próxima do mesmo `areaId`; o log reposiciona o cursor na próxima troca de zona de qualquer forma.

## Decisões minhas (para o Bruno corrigir)

- Âncora por zona (abordagem A) em vez de IDs fixos.
- Cache guarda o hash dos dados embutidos; hash diferente invalida o cache.
- `auto_update_data = false` ignora também o cache (só a cópia embutida).
- Não enviar `If-None-Match` quando o `embeddedHash` do `meta.json` difere do atual, para um `304` não deixar o cache invalidado sem regravar.
- No remapeamento, em empate de zona repetida prefere a ocorrência anterior (`Tracker::apply` só procura para frente, então errar para trás se corrige no log).
- Download só na abertura (não periódico); timeout de 10 s; limite de 5 MB por arquivo.
- Opções `auto_update_data` e `data_url` no config.
- Aviso de atualização pelo `notice` do guia, em português.
- `scripts/update-guides` passa a atualizar `generatedAt`.

## O que fica para o construtor

Cliente HTTP e flags de TLS; formato exato de `Anchor` e do `meta.json`; limites de tamanho; mensagem do aviso; testes (remapeamento com zonas repetidas, rota que encolhe/cresce/reordena, cache inválido, hash embutido diferente, par validado só em conjunto, `304`, falha de rede com servidor falso).
