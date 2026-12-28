# Janela de mapa com layouts de zona: design

Data: 2026-12-19, reescrito em 2026-12-28 · Fase 5 do [design do overlay](2026-12-16-overlay-campanha-design.md) · **Status: aprovado pelo Bruno em 28/12/2026.**

## Por quê

O guia diz o que fazer em cada zona, mas o Bruno ainda se perde nelas. O objetivo do projeto é jogar a campanha inteira sem abrir guia no navegador e sem se perder. Esta fase mostra o layout da zona atual numa janela própria, ao lado do guia.

## Objetivos

- Mostrar a imagem do layout da zona em que o jogador está, trocando sozinha quando o log muda de zona.
- `Alt+→` passa para a próxima imagem da zona e dá a volta no fim. É a única interação durante o jogo.
- Mostrar, junto da imagem, o crédito e o aviso de que ela é anterior ao 1.0.
- Corrigir ou retirar um mapa sem publicar uma versão nova do app.
- As imagens chegam sozinhas, sem trabalho manual do Bruno.

## Não-objetivos

- Layouts dos Atos 5 e 6 (nenhuma fonte tem).
- Escolher a variante por etapas, como o Exile-UI faz; girar, espelhar ou dar zoom; minimapa vivo.
- Captura de layouts pelo usuário.
- Controle de opacidade do mapa na tela.

## Anti-objetivos (seria falha mesmo se "funcionasse")

- Redistribuir as imagens no nosso repositório ou nos releases.
- Cobrir a interface do jogo sem o Bruno poder mover a janela, engolir clique ou tecla do jogo, ou aparecer por cima de outros programas.
- Falta de rede, imagem ruim ou lista malformada quebrar o guia.
- Mostrar uma imagem antiga sem dizer que é antiga.

## Fontes (comparadas em 28/12)

| | Path of Levelling 2 (PoL2) | Exile-UI (Lailloken) |
|---|---|---|
| Zonas da rota, Atos 1–4 (62) | 55 | 60 |
| Imagens | 76 PNG, 19 MB; esquema, com a rota desenhada em boa parte | 331 JPG de 600×600 (301 dos Atos 1–4, 11 MB); contorno igual ao do minimapa |
| Uso | 1 a 3 imagens por zona | em muitas zonas, árvore de variantes com até 4 etapas |
| Última mudança | 27/05/2026 (6 imagens refeitas para o 0.5) | 09/05/2026 |
| Licença | MIT; autores autorizaram em 17/12 | MIT |

O changelog do Exile-UI avisou em 28/05 que os layouts de PoE2 podiam estar "moderately to severely outdated" e em 30/06 que estavam "still partially outdated". As imagens não mudaram depois. Desde 26/06 o Exile-UI as distribui pelo branch `layouts_2`, com conteúdo idêntico ao da `main`.

**Decisão do Bruno (28/12):** PoL2 como base e Exile-UI só nas zonas que faltam e cujas imagens não têm etapas. Total: 59 das 62 zonas.

- Do Exile-UI: `G1_3` Mud Burrow (2 imagens), `G1_12` Freythorn (2), `G3_4` The Venom Crypts (3) e `G3_9` The Molten Vault (1). Conferidas: são mapas completos e não dependem de imagem auxiliar.
- Sem mapa: `G1_1` The Riverbank (o PoL2 só tem a legenda), `G2_6` Valley of the Titans e `G4_5_1` Abandoned Prison (o Exile-UI só as cobre por etapas).

**Commits fixos:**
- `Kami-Guru/path-of-levelling-2`: `4fb074906b2dbdd6b60d97c07cd8957efb6b869c`, pasta `assets/Layout Images/poe2`
- `Lailloken/Exile-UI`: `299465000cdca442856a623f04b2c362aa9005e0` (branch `layouts_2`), pasta `zones 2`

## Abordagens

**Onde ficam as imagens** (escolha anterior do Bruno, mantida): baixadas pelo app sob demanda, de um commit fixo, com cache. Descartadas: versionar no repositório (redistribui) e script antes do build (cada máquina precisa rodar).

**Onde fica a lista "zona → imagens"** (escolha do Bruno em 28/12):

| | Troca |
|---|---|
| **A. Campo no `route.json` (escolhida)** | Correções chegam pelo "Atualizar guias" quase sem mexer no carregador; a rota passa a misturar texto e imagens |
| B. `layouts.json` baixado junto | Separação mais limpa, mas o carregador trata um par de arquivos (hash, ETags, 304) e passaria a três |
| C. `layouts.json` embutido | O mais simples, mas cada correção exige versão nova do app |

## Design

### Dados: campo `layouts` em `data/route.json`

```json
"layouts": {
  "sources": {
    "pol2": {
      "repo": "Kami-Guru/path-of-levelling-2",
      "commit": "4fb074906b2dbdd6b60d97c07cd8957efb6b869c",
      "basePath": "assets/Layout Images/poe2",
      "credit": "PoL2 (Kami-Guru) / Lolcohol",
      "license": "MIT",
      "outdated": true
    },
    "exile-ui": { "...": "mesmos campos; credit: Exile-UI (Lailloken)" }
  },
  "areas": {
    "G1_2": { "source": "pol2", "images": ["G1_2 Clearfell/Clearfell_1.png", "G1_2 Clearfell/Clearfell_2.png"] },
    "G1_3": { "source": "exile-ui", "images": ["g1_3 1.jpg", "g1_3 2.jpg"] }
  }
}
```

- **Opcional:** rota sem o campo continua válida. As builds atuais o ignoram.
- **Não derruba a rota:** um `layouts` malformado é descartado por inteiro, com `eprintln!`, e o app segue sem mapa.
- **Chave:** o `areaId` do nosso `areas.json`. Se o id do log não for chave, o app procura a visita da rota que casa com ele (`Visit::matches`) e usa a chave da área principal ou de uma variante dela. Assim `G2_3a`, `G4_8b` e `G4_11_1b` não precisam de entrada repetida.
- **IDs divergentes na fonte:** `G2_12` usa `G2_12_1 The Dreadnought/Dreadnought_1.png` e depois `G2_12_2 Drednought Vanguard/Dreadnought_Vanguard_1.png`; `G4_8a` usa a pasta `G4_8b Arastas`; `G4_11_1a` tem o mesmo id.
- **Ordem:** mapas na ordem do nome do arquivo; recortes (`*_Tile.png`: Farmlands, Keth, Spires, Utzaal) por último. `Legend.png` fica de fora.
- **URL:** `https://raw.githubusercontent.com/<repo>/<commit>/<basePath>/<imagem>`, com percent-encoding por segmento. O host é fixo no app, e o app recusa `..` nos caminhos: a lista não consegue apontar para outro servidor nem para fora da pasta.
- **`outdated`:** liga o aviso no rodapé. Quando uma fonte publicar imagens do 1.0, trocar o commit e o campo resolve.

Pipeline:
- `contract/route.schema.json` ganha o campo.
- O `validate` confere que toda chave existe em `areas.json` e toda `source` existe em `sources`. Avisa se uma zona dos Atos 1–4 não tem mapa, exceto as três conhecidas.
- O `poe2route validate` online também confere que cada arquivo existe na árvore do commit fixo. É uma verificação separada da rota: falha do GitHub vira só aviso e não descarta o resto. Fica fora da checagem diária (`guides-check.yml`), porque um commit fixo não muda.
- Em `scripts/update_guides.py`, `LAYOUT_SOURCES` passa a ter as duas fontes (o Exile-UI pelo branch `layouts_2`), e o relatório avisa quando houver imagens mais novas que o commit fixo. Isso substitui a comparação com a data do 1.0.

### Núcleo (Rust, sem Tauri)

- Guarda o **id da área atual**, atualizado em cada `AreaGenerated`. Cidade e hideout o limpam.
- **App aberto no meio de uma zona:** `log/history.rs` já lê o log inteiro ao abrir; passa a devolver também a última área gerada. O mapa aparece sem esperar a próxima troca de zona.
- **Escolha do layout:** o índice vale para uma instância, identificada por área + seed. O log repete a mesma seed quando o jogador volta da cidade, então a imagem escolhida com `Alt+→` continua lá; com outra área ou seed, volta a 0. O parser hoje descarta a seed e passa a devolvê-la (também no histórico). Basta lembrar a última instância fora da cidade, só em memória.
- `NextLayout` avança o índice, dando a volta, e pede a exibição de novo; com uma imagem só, pede a mesma. Sem imagens ou com a janela escondida, não faz nada. O núcleo não precisa conhecer o estado do download.
- **Visibilidade:** `effective_visible()` (F10, foco no jogo, dentro do mundo, modo edição) **e** (a área tem imagens **ou** o modo edição está ligado).
- Ao aplicar uma rota nova, a lista é relida; o índice volta a 0 se as imagens da área atual mudaram.
- O núcleo não faz rede nem disco: devolve efeitos, e a camada Tauri executa.

### Download e cache

- Módulo novo, com o `ureq` que o app já usa. Roda em thread própria, nunca no handler de atalho nem com o lock do núcleo.
- Cache em `~/.cache/poe2-overlay/layouts/`, nome derivado do hash da URL. O commit faz parte da URL, então trocar o commit não reaproveita imagem velha. Sem limpeza automática: o total possível fica perto de 20 MB.
- Baixa primeiro as imagens da área atual; depois, uma por vez, as das próximas 2 visitas da rota.
- Aceita só PNG ou JPEG (pela assinatura do arquivo), até 5 MB, com timeout de 10 s. Grava de forma atômica.
- Arquivo inválido no cache é apagado e baixado de novo uma vez.
- Falha de rede: estado "indisponível". Todo pedido de exibição (entrar na zona ou `Alt+→`) baixa a imagem se ela não estiver no cache; é assim que se tenta de novo, sem laço de repetição.
- Um download que termina depois de o jogador trocar de zona só alimenta o cache; não muda a tela.
- Vale também em `pnpm tauri dev`. `auto_update_data = false` não desliga as imagens, porque trata só da rota.

### Janela `map`

- Mesmo modelo do overlay: transparente, `make_unmanaged` (`override-redirect`), sem foco, fora da barra de tarefas, clique atravessa fora do modo edição. **Nenhuma regra do KWin.** Esconde por CSS, sem `hide()`/`show()`.
- Entra em `raise_windows` e `reposition`, na ordem mapa, overlay, guia completo (o último fica por cima).
- Geometria e opacidade em `[map]` do `config.toml`, que já existe. **Padrão novo: 420×380** (era 300×300): as imagens do Ato 4 chegam a 3364 px de largura e os textos ficariam ilegíveis. Mínimo 240×220. Posição padrão: à esquerda do overlay.
- Quem já tem `[map]` com 300×300 e sem posição salva (a janela nunca existiu) recebe o padrão novo.
- **Modo edição (F9):** a janela ganha barra para mover e alça para redimensionar, por `drag.ts`/`drag.rs`, gravando ao soltar em `[map]`. Sem slider: a opacidade muda só no `config.toml`. Em zona sem mapa ou cidade, aparece uma moldura vazia, "posição do mapa".
- Sair da edição (Esc, F9, F10) encerra o arraste em andamento, como no overlay.

### Página (`map.html` + `map.ts`)

```
┌──────────────────────────────┐
│                              │
│      imagem do layout        │
│   (inteira, sem cortar)      │
│                              │
├──────────────────────────────┤
│ Layout 1/2 · Alt+→           │
│ pré-1.0, pode divergir ·     │
│ PoL2 (Kami-Guru) / Lolcohol  │
└──────────────────────────────┘
```

- Imagem com `object-fit: contain`; rodapé em `#999999`, com texto por `textContent`. A tecla vem do config e some quando há só uma imagem, salvo no estado "indisponível".
- Estados: "baixando mapa…", pronto e "mapa indisponível · Alt+→ tenta de novo" (a janela continua visível, com o crédito).
- **Opacidade:** `[map].opacity` (0,82) vale para a janela inteira, imagem e rodapé. As imagens têm fundo próprio opaco; aplicada só ao fundo da página, como no overlay, não teria efeito.
- Usa `installFullRepaint`. Se a janela transparente piscar, o plano B é uma janela opaca, sem opacidade configurável.
- Capability própria, com o mínimo: eventos e os comandos do app.

### Documentação

README com os créditos e as licenças das duas fontes; HANDOFF atualizado.

## Riscos

1. **Imagens diferentes do jogo.** São anteriores ao 1.0, que refez a campanha. Mitigação: aviso no rodapé e correção por "Atualizar guias". Só dá para conferir jogando, Ato 1 primeiro.
2. **Dois estilos visuais.** Em quatro zonas o mapa é um contorno com marcadores numerados e sem legenda.
3. **Repositório de terceiros sumir.** O cache cobre o que já foi baixado; o resto fica "indisponível".
4. **Permissão.** A de 17/12 cobre PoL2 e Lolcohol; para o Exile-UI vale a licença MIT, com crédito.

## Testes

- **Rust:** `layouts` ausente, válido e malformado; variantes de id; índice cíclico, mantido com a mesma seed e zerado com outra; visibilidade; URL e recusa de `..`; cache com servidor falso (acerto, falta, arquivo inválido, falha, resultado atrasado); última área no histórico do log.
- **Vitest:** estados da página, rodapé e modo edição.
- **pytest:** schema, chaves, fontes, aviso de zona sem mapa e relatório das fontes.
- **No jogo, pelo Bruno:** clique atravessa, repaint, legibilidade do Ato 4, F9/F10/Alt+Tab e se os mapas do Ato 1 batem com o jogo.

## Decisões minhas (para o Bruno corrigir)

- O mapa segue a zona real do log, não a visita da rota.
- Tamanho padrão 420×380, à esquerda do overlay.
- Voltar da cidade para a mesma instância mantém a imagem escolhida; instância nova volta à primeira.
- `Alt+→` também serve para tentar de novo um mapa indisponível.
- A opacidade do mapa vale para a imagem também.
- Os recortes de referência entram por último; a legenda do PoL2 não entra.
- Pré-busca das próximas 2 visitas.
- Textos do rodapé e dos créditos.

## O que fica para o construtor

- Como a página recebe a imagem: protocolo `asset` do Tauri (escopo só na pasta do cache; atenção ao ponto inicial de `.cache`) ou data URL. Não abrir leitura além dessa pasta.
- Formato dos eventos e efeitos, nomes de módulos e a divisão em tarefas.
