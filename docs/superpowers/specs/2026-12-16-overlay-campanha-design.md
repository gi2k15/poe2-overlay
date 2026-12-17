# Overlay de campanha do PoE2: design

Data: 2026-12-16 · Versão do jogo alvo: 1.0 (lançada em 11/12/2026, 6 atos, sem Interlúdios)
Mockup: [overlay.mockup.html](overlay.mockup.html), aprovado · **Design aprovado em 2026-12-16**

## Por quê

Os overlays de leveling para PoE2 que existem (Path of Levelling 2, ExileXP, poe-leveling-overlay) foram feitos para Windows. O Bruno quer um que **funcione no Linux** (CachyOS, KDE Plasma em Wayland) e que o **guie com eficácia pela campanha com o máximo de dicas possível, incluindo layouts de mapa**.

**Sucesso:** jogar a campanha inteira sem abrir guia no navegador e sem se perder nas zonas.
**Anti-objetivos:** um overlay que atrapalha o jogo (rouba clique ou tecla, cobre a interface), um guia desatualizado em relação ao patch, ou um guia que exige trabalho manual do usuário para se manter.

## Objetivos e não-objetivos

- Objetivos: detectar a zona pelo `Client.txt`; mostrar a rota com buffs permanentes, conteúdo opcional/pulável, Trials de Ascensão, nível recomendado e dicas de vendor/crafting; mostrar layouts da zona quando existirem; manter os dados atualizados sem trabalho do usuário.
- Não-objetivos: endgame/Atlas; gemas e equipamento por build; suporte a Windows/macOS; captura de layouts pelo próprio usuário (descartada pelo Bruno).
- Restrição: **respeitar licenças**. Nada de redistribuir texto ou imagens sem permissão; fatos de jogo podem ser usados, desde que reescritos e com a fonte citada.

## Abordagens consideradas (dados do guia)

| | Como | Troca | |
|---|---|---|---|
| A. Híbrida | Wiki via API + rota curada à mão em YAML | Confiável, mas exige manutenção manual a cada patch | recomendação inicial |
| **B. Automática** | Pipeline com LLM gera tudo; PR revisado | Zero trabalho manual na rota; qualidade depende do validador e da revisão | **escolhida** |
| C. Manual | Tudo à mão | Máxima confiabilidade, máxima manutenção | descartada |

O Bruno escolheu a B porque o requisito é "sempre na versão mais atual" com o mínimo de trabalho dele. A revisão do PR é o único ponto manual que sobra.

## Decisões

| Tema | Decisão |
|---|---|
| Stack | Tauri 2 (backend em Rust, UI em TypeScript + Vite, sem framework) |
| Janela | XWayland (`GDK_BACKEND=x11`), como o jogo via Proton; regras do KWin como reforço |
| Interação | Click-through por padrão; **F9** liga o modo edição (mover, redimensionar, opacidade, tamanho da fonte) |
| Atalhos padrão | **Alt+↓** avança passo · **Alt+↑** volta passo · **Alt+→** próximo layout · **F9** modo edição · **F10** mostrar/ocultar. Conferidos contra os padrões do jogo (fonte não oficial) e os atalhos globais do KDE da máquina; todos configuráveis. Evitar Ctrl+X (Ctrl troca o conjunto de skills) e Alt+letra (colide com Alt segurado para ver loot) |
| Avanço do guia | Automático por zona (log) + atalhos para os passos dentro da zona |
| Fontes de texto | poe2wiki (API Cargo) + repositórios OSS (ex.: domistae/poe2-leveling, MIT) + **busca na web pela API do Claude** em guias públicos: só fatos, confirmados em ≥2 fontes, reescritos com palavras próprias, com os links guardados |
| Layouts | Atos 1–4: imagens do **Path of Levelling 2** (repo MIT, imagens creditadas ao Lolcohol), **somente depois de permissão** do autor e do Lolcohol. Atos 5–6: o pipeline vigia fontes e importa quando surgir alguma com licença compatível. Zona sem layout = janela de mapa escondida |
| Publicação | GitHub Action semanal (e manual) abre PR; o Bruno faz o merge |
| Primeira etapa | Spike de janela, click-through e atalhos com o jogo aberto |
| Modo de tela | O PoE2 deve rodar em **Janela sem borda** (Windowed Fullscreen); tela cheia exclusiva não é suportada (decisão do Bruno) |
| Repositório | `gi2k15/poe2-overlay` é **público**, então o download pelo raw não precisa de token (decisão do Bruno) |

## Arquitetura

```mermaid
flowchart LR
  subgraph GitHub
    GHA[Action agendada] --> COL[coleta: wiki API, repos OSS, repo de layouts]
    COL --> LLM[API do Claude + web search]
    LLM --> VAL[validador]
    VAL -->|PR| DATA[data/route.json<br/>data/areas.json<br/>data/layouts/]
  end
  subgraph Máquina local
    LOG[Client.txt] --> W[log_watcher]
    W --> S[estado]
    DATA -->|download ao iniciar, cache| L[data_loader]
    L --> S
    HK[atalhos globais] --> S
    S --> G[Janela guia]
    S --> M[Janela mapa]
  end
```

### Backend (Rust, `app/src-tauri`)

- **log_watcher**: encontra o `Client.txt` pelo `libraryfolders.vdf` da Steam, com caminho manual opcional na config. Acompanha o arquivo como `tail -f`, a partir do fim, e tolera truncamento. Linhas que interessam:
  - `Generating level N area "G1_1" with seed S` → ID e nível da área (fonte principal)
  - `: You have entered <Nome>.` → confirmação
  - `: <Char> (<Classe>) is now level N` → nível do personagem
- **state**: guarda a área atual, o passo dentro da zona e o progresso por personagem, em `~/.local/state/poe2-overlay/progress.json`. Cidade e hideout não resetam o passo da última zona de campanha.
- **data_loader**: baixa `route.json`, `areas.json` e os layouts do `main` (raw do GitHub) com ETag, guarda em `~/.cache/poe2-overlay/` e usa a cópia embutida no binário se estiver offline.
- **hotkeys**: atalhos da tabela acima. O mecanismo (plugin global-shortcut via X11 ou portal GlobalShortcuts do KDE) é decidido no spike.
- **config**: `~/.config/poe2-overlay/config.toml` com geometria e opacidade de cada janela, fonte, tamanho da fonte, atalhos e caminho do log.

### Frontend (`app/src`), conforme o mockup

- **Janela guia** (padrão: canto superior direito, 380 px, opacidade 82%): cabeçalho com zona, ato e passo N/M; nível da área ao lado do nível do personagem; lista de passos (feitos riscados, atual em destaque com barra amarela, opcional em itálico cinza); dica no rodapé; linha com os atalhos e a atribuição das fontes.
- **Janela mapa** (padrão: à esquerda do guia, 300 px): imagem do layout, contador "Layout 2/3" e crédito da imagem. Fica escondida quando a zona não tem layout.
- **Modo edição**: borda tracejada, alça de redimensionar e barra com opacidade e tamanho da fonte; Esc ou F9 sai.
- **Paleta** (contraste ≥ 7:1 sobre preto, verificado em teste):

  | Token | Uso | Cor |
  |---|---|---|
  | texto | padrão | `#FFFFFF` |
  | buff | recompensa permanente | `#7CFC8A` |
  | quest | objetivo/NPC | `#FFD75F` |
  | area | zona/waypoint | `#6FD3FF` |
  | boss | chefe | `#FF8A8A` |
  | trial | Ascensão | `#D7A8FF` |
  | opcional | pulável | `#B8B8B8` itálico |
  | dica | vendor/crafting | `#FFB86B` |

  Marcação nos passos: `{buff:+30 vida}`, `{area:The Grelwood}` etc.

### Formato dos dados

`data/route.json`:
```json
{
  "gameVersion": "1.0.x",
  "generatedAt": "…",
  "sources": [{"id": "wiki", "name": "poe2wiki", "url": "…", "license": "CC BY-NC-SA 3.0"}],
  "acts": [{
    "act": 1,
    "zones": [{
      "areaId": "G1_1",
      "skippable": false,
      "steps": [
        {"text": "Mate {boss:…} → {buff:…}", "kind": "main", "optional": false, "sources": ["wiki", "https://…"]}
      ],
      "tips": [{"text": "…", "kind": "vendor", "sources": ["https://…", "https://…"]}]
    }]
  }]
}
```
`data/areas.json` sai da tabela Cargo `areas` da wiki (`id`, nome, ato, nível, cidade, waypoint).
`data/layouts/<areaId>/manifest.json` traz as imagens com fonte, autor, licença ou permissão.

### Pipeline (`pipeline/`, Python)

1. **Coleta**: tabelas Cargo da poe2wiki (áreas, quests, recompensas); repositórios listados em `pipeline/sources.yaml` com a licença declarada; repositório de layouts.
2. **Geração**: API do Claude com web search, saída estruturada no JSON Schema da rota, um ato por vez. Fatos vindos da web exigem ≥2 fontes e texto reescrito.
3. **Validação**: todo `areaId` existe e é de campanha (Atos 1–6); toda área de campanha aparece ou está marcada como pulável; todas as recompensas permanentes da wiki aparecem; o schema passa; as marcações são válidas; toda dica tem fontes; nenhum trecho longo é cópia literal de uma fonte.
4. **Publicação**: Action semanal e manual abre PR com diff legível; a chave fica em secret do repo.

## Riscos

- **Janela no Wayland** (always-on-top sobre jogo em tela cheia, click-through) e **atalhos globais** com o jogo em foco: é o objetivo do spike.
- **Caminho do log**: a pasta `logs/` do PoE2 ainda não existe nesta instalação; confirmar depois de rodar o jogo.
- **Permissão dos layouts** pode ser negada ou não respondida; nesse caso a janela de mapa só aparece com fontes futuras.
- **Atos 5–6** sem layouts e com menos dicas no começo; melhoram conforme a comunidade publica material.
- **Qualidade da rota gerada**: mitigada pelo validador e pelo PR.
- **Licença da wiki** (CC BY-NC-SA): o projeto é não comercial e a atribuição aparece na UI.
- **Custo da API** com web search: limitar a uma execução semanal e um ato por chamada.

## Fases

1. **Spike** descartável: janela Tauri transparente, always-on-top, click-through alternável e atalhos globais com o PoE2 aberto.
2. **Núcleo local**: log_watcher com fixtures, state, config e janela guia com rota de exemplo do Ato 1.
3. **Pipeline**: coleta, geração, validador e Action com PR.
4. **Data loader**: download, cache e fallback.
5. **Janela mapa**: galeria, manifest e importação do Path of Levelling 2 depois da permissão.
6. **Empacotamento**: AppImage ou PKGBUILD.

## Testes

- Rust: parser de log, máquina de estado, config.
- Pipeline: validador com rotas válidas e quebradas, schema, detector de cópia literal.
- Frontend: renderização das marcações e contraste da paleta.
- Manual: checklist do spike; Ato 1 jogado com o overlay.

## Decisões do builder check (decisões do Claude; o Bruno pode corrigir)

1. **Zonas repetidas.** A rota é uma **sequência linear de visitas**: `acts[].zones[]` aceita o mesmo `areaId` mais de uma vez, e cada visita tem seus próprios passos. O estado guarda um **cursor global** (índice da visita + passo). Ao entrar numa área, o cursor vai para a próxima visita com aquele `areaId` a partir da posição atual. Se não houver nenhuma adiante (retorno não previsto), a visita atual é mantida e a zona aparece como "fora da rota". Cidade e hideout nunca movem o cursor.
2. **Personagem atual.** Assume-se o último personagem conhecido. A troca é detectada pela linha `is now level` com outro nome, e o modo edição tem um seletor de personagem para trocar à mão. Personagem novo começa no início da rota. Se o log da 1.0 tiver uma linha de login/seleção de personagem, ela passa a ser a fonte principal.
3. **Pipeline incremental.** Cada execução calcula o hash do conteúdo de cada fonte por ato e só regenera os atos cujas fontes mudaram. O prompt recebe o texto já aprovado e só pode alterá-lo se um fato mudou. Se o diff do PR passar de um limiar, ele é marcado para revisão cuidadosa. Execução sem mudança não abre PR.
4. **Plano B do spike.** Critério de sucesso: com o PoE2 em janela sem borda no KDE Wayland, o guia fica visível por cima do jogo, deixa o clique passar e os atalhos funcionam com o jogo em foco. Se o XWayland falhar, tentar Wayland nativo com layer-shell (`gtk-layer-shell` na janela GTK do Tauri) antes de considerar outra stack.
5. **Log da 1.0.** A fase 2 começa com fixtures sintéticas no formato conhecido (o log do PoE1 e os relatos do PoE2 têm a mesma linha `Generating level`). O Bruno joga alguns minutos da 1.0 para gerar um `Client.txt` real, que vira fixture e valida o parser antes de a fase 2 ser fechada.
   - **Validado em 2026-12-16** com o `Client.txt` real da 1.0 (fixture anonimizada em `app/src-tauri/tests/fixtures/client-1.0-real.txt`): `You have entered` não aparece no log da 1.0, e o `Generating level` é a única fonte da zona. Não há linha de seleção de personagem, então o item 2 continua valendo. O parser não precisou de correção.
6. **Pulável e campanha.** Cada visita tem `skippable: bool`. As áreas de campanha são as da tabela `areas` com ID `G[1-6]_*`, sem cidades nem hideouts, cruzadas com o campo de ato da wiki. O validador exige que cada uma apareça em pelo menos uma visita ou esteja numa lista `excluded` no `route.json`, com o motivo.

## Deixado para quem for construir

Estrutura interna dos módulos, bibliotecas Rust/Python específicas, formato exato do diff do PR e o texto da mensagem de pedido de permissão (rascunho a ser aprovado pelo Bruno).
