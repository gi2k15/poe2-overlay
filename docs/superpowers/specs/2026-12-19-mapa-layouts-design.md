# Janela de mapa com layouts de zona: design

Data: 2026-12-19 · Fase 5 do [design do overlay](2026-12-16-overlay-campanha-design.md) · **Status: a revisar (28/12).** O Bruno passou a aceitar imagens anteriores ao 1.0 nos Atos 1–4, com aviso de que podem divergir. Antes de planejar: escolher entre o Path of Levelling 2 e o Exile-UI (Lailloken, MIT), e atualizar as partes escritas antes das janelas `override-redirect` (regra do KWin) e do data loader.

## Fontes pesquisadas em 19/12 (nenhuma serve)

Regra do Bruno: só imagens de fontes atualizadas depois do 1.0. Resultado:
- **Path of Levelling 2 (Kami-Guru):** imagens e releases de 28/05/2026; os forks recentes são idênticos ao original.
- **Mobalytics (Lolcohol), layouts dos Atos 1–4:** buscas indicam atualização em maio/2026 (Ato 1) e dezembro/2025 (Ato 3); páginas dão 403 ao leitor, datas dos Atos 2 e 4 não verificadas.
- **Maxroll (12/12/2026), outputlag, poe2wiki, poe2db:** sem mapas de zona (só capturas, ícones e quadros de trailer).
- **Exile Compass (12/12/2026):** código fechado.
- Domistae avisa que muitos layouts foram refeitos; o outputlag não diz se os layouts dos Atos 1–4 mudaram no 1.0.

`scripts/update-guides` consulta a data do último commit das imagens de cada fonte candidata (`LAYOUT_SOURCES`) e avisa quando houver imagens posteriores ao 1.0. Quando surgir uma fonte (ou os autores atualizarem), retomar este design com o novo `source` no `layouts.json`.

## Por quê

O guia diz o que fazer em cada zona, mas o Bruno ainda se perde nelas (esse era um dos objetivos do projeto: "jogar a campanha inteira sem abrir guia no navegador e sem se perder nas zonas"). Os layouts do Path of Levelling 2 (PoL2) mostram, por zona, o caminho até a saída, os waypoints e os pontos de interesse. Esta fase mostra o layout da zona atual numa janela própria, ao lado do guia.

## Objetivos

- Mostrar, numa janela de overlay, a imagem do layout da zona em que o jogador está, trocando sozinha quando o log muda de zona.
- `Alt+→` passa para a próxima imagem da zona (Clearfell 1/2 → 2/2 → volta ao 1/2). O atalho já existe e hoje não faz nada (`core.rs`, `HotkeyAction::NextLayout`).
- Dar o crédito dos autores ao lado de cada imagem.
- Não exigir trabalho manual do Bruno: as imagens chegam sozinhas.
- Funcionar com o jogo em tela cheia sem roubar foco nem clique, como o overlay do guia.

## Não-objetivos

- Layouts dos Atos 5 e 6 (não existem na fonte) e da zona "sem layout" (a janela só fica escondida).
- Captura de layouts pelo próprio usuário (descartada antes).
- Zoom, rotação ou edição das imagens; mini-mapa vivo.
- O data loader da Fase 4 (rota e `areas.json` pela rede). O carregador daqui cuida só das imagens; a rota continua embutida no binário.

## Anti-objetivos (seria falha mesmo se "funcionasse")

- Redistribuir as imagens no nosso repositório ou nos releases.
- A janela cobrir a interface do jogo, roubar clique/tecla ou aparecer por cima de outros programas (vale a regra do overlay: só com o PoE2 em foco).
- Um clique do jogo ser engolido pela janela do mapa.
- A falta de rede ou de imagem quebrar o guia.

## Restrições e fatos medidos

- **Fonte:** `Kami-Guru/path-of-levelling-2` (MIT), pasta `assets/Layout Images/poe2/`: 76 PNGs, 19 MB, média de ~250 KB (máximo ~740 KB), em pastas por `areaId` do jogo (`G1_2 Clearfell`). Cobre os Atos 1 a 4 (Ato 1: 13 zonas; Ato 2: 17; Ato 3: 12; Ato 4: 13). Commit em `main` no momento da pesquisa: `4fb074906b2dbdd6b60d97c07cd8957efb6b869c`.
- **Permissão:** o `HANDOFF.md` registra que os dois autores (PoL2 e Lolcohol) autorizaram o uso dos Atos 1 a 4 em 17/12. O texto do pedido (`docs/permissao-layouts.md`) previa as imagens no repositório; esta fase **baixa em vez de embutir** (menos do que foi pedido, portanto dentro da permissão).
- **Última atualização do repositório de origem: 28/05/2026**, antes do patch 1.0 (11/12/2026), que reformulou a campanha ("Campaign Revamp"). As imagens podem divergir do jogo atual em algumas zonas (ver Riscos).
- **IDs divergentes:** os IDs das pastas nem sempre são os do nosso `areas.json`: a Dreadnought é `G2_12_1` na fonte e `G2_12` aqui; Arastas existe como `G4_8b` na fonte e `G4_8a`/`G4_8b` aqui; Ngakanu como `G4_11_1a`. Há zonas com mais de uma pasta/imagem e imagens auxiliares (`*_Tile.png`, `Legend.png`).
- Não há cliente HTTP no app hoje (`Cargo.toml` só tem tauri, serde, toml, regex, global-shortcut, x11rb).
- O overlay roda em XWayland com WebKitGTK sem DMA-BUF, e janelas transparentes perdem o buffer em repaint parcial: o overlay resolve isso com `installFullRepaint` (`app/src/repaint.ts`) e esconde por CSS, sem `hide()`/`show()` nativos. A janela do mapa herda essas duas regras.
- A regra do KWin que mantém o overlay acima do jogo casa classe `^(spike|poe2-overlay)\s` **e título exato `poe2-overlay`** (`~/.config/kwinrulesrc`, fora do repositório).
- Handlers de atalho só enfileiram; efeitos rodam fora do lock do núcleo (deadlock já aconteceu em 17/12).

## Abordagens consideradas (onde ficam as imagens)

| | Como | Troca |
|---|---|---|
| A. No repositório, em WebP | Converter e versionar em `data/layouts/` | Offline e independente da fonte; mas redistribui as imagens e retirar exige nova versão |
| **B. Baixadas pelo app, sob demanda, com cache e commit fixo** | O app baixa só as imagens da zona atual e das próximas visitas, e guarda em `~/.cache/poe2-overlay/layouts/` | Repositório leve, sem redistribuição, retirada imediata; depende de rede e do repositório de terceiros existir |
| C. Baixadas por script antes do build | Script copia para `data/layouts/` fora do git | Cada máquina precisa rodar o script; app empacotado fica sem imagens se esquecer |

**Escolhida: B**, pelo Bruno, depois de ele lembrar que o jogo é online, então haverá conexão. O link aponta para um **commit fixo** (não `main`), para uma reorganização do repositório deles não quebrar o app. Retirada: se um autor pedir, basta remover a entrada do mapeamento; nada fica nos nossos releases.

## Design

### Dados

`data/layouts.json`, nosso, pequeno e versionado:

```json
{
  "source": {
    "repo": "Kami-Guru/path-of-levelling-2",
    "commit": "4fb074906b2dbdd6b60d97c07cd8957efb6b869c",
    "basePath": "assets/Layout Images/poe2",
    "credit": "Layout: Path of Levelling 2 (Kami-Guru), imagem de Lolcohol"
  },
  "areas": {
    "G1_2": ["G1_2 Clearfell/Clearfell_1.png", "G1_2 Clearfell/Clearfell_2.png"],
    "G2_12": ["G2_12_1 The Dreadnought/Dreadnought_1.png"]
  }
}
```

- A chave é o `areaId` **do jogo, como vem do log** (o mesmo que o `areas.json` usa). Os caminhos são relativos ao `basePath` e podem divergir do ID da chave (mapeamento manual das divergências acima). Alt-IDs (`G2_3a`, `G4_8b`) aparecem como chaves próprias, apontando para as mesmas imagens, para a janela seguir a zona real em que o jogador está.
- A URL de cada imagem é `https://raw.githubusercontent.com/<repo>/<commit>/<basePath>/<caminho>` (com percent-encoding).
- Embutido no binário (`include_str!`, como `route.json`). Um teste confere o formato; um script do pipeline (`poe2route layouts`) pode gerar/validar o arquivo a partir da árvore do repositório de origem e checa que toda chave existe em `areas.json`.

### Núcleo (Rust, sem Tauri)

- O `Tracker` passa a guardar o **id da área atual** (hoje só guarda nível e "fora da rota"), atualizado em cada `AreaGenerated`; cidade/hideout o limpam. Entra no snapshot e no evento do mapa.
- Estado do mapa no `AppCore`: `layout_index` (0 por padrão; volta a 0 ao mudar de área) e a lista de imagens da área atual (do `layouts.json`).
- `Alt+→` (`NextLayout`) incrementa `layout_index` módulo o total e emite o evento do mapa; sem imagens ou com uma só, não faz nada.
- Visibilidade do mapa = `effective_visible()` do overlay **e** (a área atual tem imagens **ou** o modo edição está ligado). Reaproveita F10, foco no jogo e modo edição.
- O núcleo não faz rede nem disco: devolve um efeito `EmitMap` com `{areaId, index, total, credit, urls}`; o download é da camada Tauri.

### Camada Tauri

- **Carregador de imagens** (módulo novo, `layouts.rs`): para cada imagem da área atual, se existir em `~/.cache/poe2-overlay/layouts/<hash-da-url>.png`, usa; senão baixa numa **thread de fundo** (nunca no handler de atalho nem com o lock do núcleo preso), grava de forma atômica (arquivo temporário + rename) e então avisa a janela. Pré-busca as imagens das próximas 2 visitas da rota, em segundo plano e uma de cada vez. Timeout curto; falha só gera `eprintln!` e o estado "indisponível". Cliente HTTP: crate pequena e bloqueante (proposta: `ureq`, com TLS rustls; **confirmar a versão e a API atuais na documentação** ao planejar).
- **Entrega à página:** a janela recebe o caminho do arquivo em cache e o exibe por `convertFileSrc` (protocolo `asset` do Tauri, com escopo limitado a `~/.cache/poe2-overlay/layouts/**`) ou, se isso se mostrar frágil, como data URL. Decisão do construtor, com a restrição de não abrir escopo de leitura além dessa pasta.
- **Janela `map`**: transparente, sem decoração, sem foco, sempre por cima, fora da barra de tarefas, `ignore_cursor_events` como o overlay (clique atravessa, exceto no modo edição). **Título `poe2-overlay`**, o mesmo do guia, para a regra do KWin existente valer sem regra nova (o teste `kwin_rule_titles` passa a cobrir os dois). Esconde por CSS, sem `hide()`/`show()`. Tamanho/posição/opacidade em `[map]` do `config.toml` (já existe, 300×300, 0,82); posição padrão à esquerda do guia.
- **Modo edição (F9):** passa a valer também para a janela do mapa (arrastar, redimensionar e opacidade salvos em `[map]`), pelo mesmo caminho do guia.
- Capability própria `map.json` (a janela só precisa receber eventos).

### Front (`app/`)

- Segunda página Vite (`map.html` + `map.ts`), como foi feito com `full.html`: imagem ajustada à janela (`object-fit: contain`), rodapé com "Layout 2/3" e o crédito, em texto (`textContent`). Chama `installFullRepaint`.
- Estados: **carregando** (rodapé "baixando layout…"), **pronto**, **indisponível** (crédito + "layout indisponível"; a janela continua visível para o jogador saber que existia layout). Sem entrada em `layouts.json`: janela escondida.

### Sem rede ou sem imagem

A janela mostra "layout indisponível" e o guia segue normal. Imagem já em cache continua funcionando offline. Uma imagem corrompida no cache (não decodifica) é apagada e rebaixada uma vez.

## Riscos

1. **Imagens podem estar desatualizadas para o 1.0.** O repositório de origem não é atualizado desde 28/05/2026, e a campanha foi reformulada. Mitigação: o mapeamento é por zona e pode excluir zonas que o Bruno achar erradas; o rodapé mostra o crédito; vale o Bruno conferir no jogo, Ato 1 primeiro. Não há como saber isso por script.
2. **Dependência de terceiros:** se o repositório for apagado, o commit fixo deixa de resolver. O cache local cobre quem já baixou; o resto cai em "indisponível".
3. **Regra do KWin:** título igual ao do guia deve herdar a regra, mas não foi testado com duas janelas de mesmo título. Se falhar, vira uma segunda regra (título `poe2-overlay` já cobre; caso contrário acrescentar uma, com backup, como nas anteriores).
4. **Repaint da janela transparente:** as outras já deram trabalho (F8/Guia completo acabou opaco). O mapa é uma imagem estática, mas se piscar, o plano B é fundo opaco para essa janela.
5. **Permissão:** o texto combinado fala em embutir as imagens; baixar é mais restrito, mas o texto do crédito vale confirmar com os autores se mudou.

## Decisões minhas (para o Bruno corrigir)

- O mapa segue a **área real do log** (inclui zona fora da rota), não só a visita da rota; em cidade/hideout, fica escondido.
- Ao mudar de zona, volta ao primeiro layout; `Alt+→` dá a volta.
- Pré-busca das próximas 2 visitas da rota.
- Crédito: "Layout: Path of Levelling 2 (Kami-Guru), imagem de Lolcohol".
- Título da janela igual ao do guia para reaproveitar a regra do KWin.
- **Opacidade do mapa:** sem controle na tela. Vale `[map].opacity` do `config.toml` (padrão 0,82). O slider do F9 continua só no guia (o slider em janela transparente já deu falha de repaint). No F9 o mapa só ganha mover e redimensionar, com as permissões `allow-start-dragging` e `allow-start-resize-dragging` na capability `map.json`, e salva a geometria em `[map]`; isso exige estender `set_edit_mode` (hoje só salva a do guia).
- **Abrir o app no meio de uma zona:** o log começa a ser lido do fim, então o id da área só chega na próxima troca de zona. Enquanto não houver id do log, o mapa usa a área da visita salva no cursor do personagem (a mesma que o guia mostra).
- **Imagem corrompida:** quem decide é o Rust, no download e ao ler do cache: confere a assinatura PNG e o tamanho do arquivo (sem crate de imagem). Se falhar, apaga e baixa de novo uma vez. A página não chama nada de volta (a capability continua só com eventos e arrastar/redimensionar).
- **F9 numa zona sem layout ou em cidade:** no modo edição o mapa aparece como uma moldura vazia ("posição do mapa"), para dar para posicioná-lo; fora do modo edição segue a regra normal.
- Imagens auxiliares (`*_Tile.png`, `Legend.png`) entram como mais uma imagem da zona, na ordem do nome do arquivo, salvo exclusão no mapeamento.

## O que fica para o construtor

Escolha exata do cliente HTTP e da forma de servir o arquivo à página; formato do evento do mapa; ordem/nome das imagens de cada zona e quais auxiliares incluir; posição padrão calculada à esquerda do guia; testes (mapeamento válido contra `areas.json`, índice cíclico do `NextLayout`, visibilidade, cache hit/miss com servidor falso).
