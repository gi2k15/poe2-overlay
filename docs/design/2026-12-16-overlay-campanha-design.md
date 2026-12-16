# Overlay de campanha do PoE2: design

Data: 2026-12-16 · Versão do jogo alvo: 1.0 (lançada em 11/12/2026, 6 atos, sem Interlúdios)

## Objetivo

O overlay roda em Linux (CachyOS, KDE Plasma em Wayland). Ele lê o `Client.txt` do PoE2 para saber em que zona o jogador está e mostra o trecho correspondente de um guia da campanha inteira, que é gerado automaticamente e fica sempre atualizado. Uma segunda janela, opcional, mostra layouts da zona atual vindos da comunidade.

## Decisões

| Tema | Decisão |
|---|---|
| Stack | Tauri 2 (backend em Rust, UI em TypeScript + Vite, sem framework) |
| Plataforma de janela | XWayland (`GDK_BACKEND=x11`), igual ao jogo via Proton; regras do KWin como reforço |
| Interação | Click-through por padrão; atalho alterna para o **modo edição** (mover/redimensionar) |
| Avanço do guia | Automático por zona (log) + atalhos globais para avançar e voltar passos dentro da zona |
| Conteúdo | Rota, buffs permanentes (passivas, resistências, vida, spirit), conteúdo opcional/pulável, Trials de Ascensão, nível recomendado, dicas de vendor/crafting |
| Dados | **Totalmente automáticos**: GitHub Action + API do Claude geram a rota a partir da poe2wiki e de repositórios OSS com licença permissiva; o resultado chega como PR para revisão |
| Layouts | Só da comunidade, com licença compatível; se a zona não tem layout, a janela de mapa fica escondida |
| Primeira etapa | Spike técnico de janela, click-through e atalhos com o jogo aberto |

## Arquitetura

```mermaid
flowchart LR
  subgraph GitHub
    GHA[Action agendada] -->|wiki API + guias OSS| LLM[API do Claude]
    LLM --> VAL[Validador]
    VAL -->|PR| DATA[data/route.json<br/>data/areas.json<br/>data/layouts/]
  end
  subgraph Máquina local
    LOG[Client.txt] --> W[log_watcher]
    W --> S[estado]
    DATA -->|download ao iniciar, cache local| L[data_loader]
    L --> S
    HK[atalhos globais] --> S
    S --> G[Janela guia]
    S --> M[Janela mapa]
  end
```

### Backend (Rust, `app/src-tauri`)

- **log_watcher**: encontra o `Client.txt` lendo o `libraryfolders.vdf` da Steam, com caminho manual opcional na config. Acompanha o arquivo como `tail -f`, a partir do fim, e tolera rotação e truncamento. Linhas que interessam:
  - `Generating level N area "G1_1" with seed S` → ID e nível da área (fonte principal)
  - `: You have entered <Nome>.` → confirmação e nome
  - `: <Char> (<Classe>) is now level N` → nível do personagem
- **state**: guarda a área atual, o índice do passo dentro da zona e o progresso por personagem. Persiste em `~/.local/state/poe2-overlay/progress.json`. Áreas de cidade e hideout não resetam o passo da última zona de campanha.
- **data_loader**: baixa `route.json`/`areas.json` do branch `main` (raw do GitHub) com ETag, guarda em `~/.cache/poe2-overlay/` e cai para a cópia embutida no binário se estiver offline.
- **hotkeys**: avançar passo, voltar passo, alternar modo edição, mostrar/ocultar. O mecanismo (plugin global-shortcut via X11 ou portal GlobalShortcuts do KDE) é decidido no spike.
- **config**: `~/.config/poe2-overlay/config.toml` com posição, tamanho e opacidade de cada janela, fonte, tamanho da fonte, atalhos e caminho do log.

### Frontend (`app/src`)

- **Janela guia**: fundo preto com opacidade configurável e texto branco. Mostra o cabeçalho (ato, zona, nível recomendado × nível do personagem), os passos da zona com o atual em destaque e o próximo destino.
- **Janela mapa**: galeria de layouts da zona atual, com um atalho para trocar a imagem. Fica escondida quando a zona não tem layout.
- **Paleta semântica** (todas com contraste ≥ 7:1 sobre preto, verificado em teste):

  | Token | Uso | Cor |
  |---|---|---|
  | texto | padrão | `#FFFFFF` |
  | buff | recompensa permanente | `#7CFC8A` |
  | quest | objetivo/NPC | `#FFD75F` |
  | area | nomes de zona/waypoint | `#6FD3FF` |
  | boss | chefes | `#FF8A8A` |
  | trial | Ascensão | `#D7A8FF` |
  | opcional | pulável | `#B8B8B8` (itálico) |
  | dica | vendor/crafting | `#FFB86B` |

  No texto dos passos, uma marcação simples define a cor: `{buff:+30 vida}`, `{area:The Grelwood}` etc.

### Formato dos dados

`data/route.json`:
```json
{
  "gameVersion": "1.0.x",
  "generatedAt": "…",
  "sources": [{"name": "poe2wiki", "url": "…", "license": "CC BY-NC-SA 3.0"}],
  "acts": [{
    "act": 1,
    "zones": [{
      "areaId": "G1_1",
      "steps": [
        {"text": "Mate {boss:…} e siga para {area:…}", "kind": "main"},
        {"text": "{buff:…}", "kind": "buff", "optional": false}
      ]
    }]
  }]
}
```
`data/areas.json` vem direto da tabela Cargo `areas` da wiki: `id`, nome, ato, nível, se é cidade e se tem waypoint.
`data/layouts/<areaId>/manifest.json` traz a lista de imagens com fonte, autor e licença.

### Pipeline de dados (`pipeline/`, Python)

1. **Coleta**: tabelas Cargo da poe2wiki (`areas`, quests e recompensas) e guias de repositórios OSS listados em `pipeline/sources.yaml`, cada um com a licença declarada.
2. **Geração**: API do Claude com saída estruturada (JSON Schema da rota), processando um ato por vez.
3. **Validação**: todo `areaId` existe e é de campanha (Atos 1–6); toda área de campanha aparece ou está marcada como pulável; todas as recompensas permanentes da wiki aparecem; o JSON passa no schema; as marcações de cor são válidas.
4. **Publicação**: um GitHub Action semanal, que também pode ser disparado manualmente, abre um PR com o diff legível da rota. A chave da API fica em secret do repo e o merge é manual.

## Riscos

- **Janela no Wayland**: o "sempre no topo" sobre um jogo em tela cheia e o click-through podem falhar. Mitigações: rodar em XWayland, usar regras do KWin e jogar em janela sem borda. É o objetivo do spike.
- **Atalhos globais** com o jogo em foco: validar no spike.
- **Caminho do log**: a pasta `logs/` do PoE2 ainda não existe nesta instalação. Confirmar depois de rodar o jogo e testar o prefixo do Proton.
- **Qualidade da rota gerada**: mitigada pelo validador e pela revisão manual do PR.
- **Layouts**: ainda não há fonte com licença clara e nada cobre os Atos 5–6. A janela de mapa pode ficar escondida na maioria das zonas até surgirem fontes.
- **Licenças**: a wiki é CC BY-NC-SA, o que obriga o projeto a ser não comercial e exige atribuição na UI ("Sobre").

## Fases

1. **Spike**: janela Tauri transparente, always-on-top, click-through alternável e atalho global, tudo com o PoE2 aberto no KDE Wayland.
2. **Núcleo local**: log_watcher com testes de fixtures, state, config e janela guia com uma rota de exemplo escrita à mão para o Ato 1.
3. **Pipeline**: coleta da wiki, geração com LLM, validador e Action que abre PR.
4. **Data loader**: download, cache e fallback.
5. **Janela mapa**: galeria e manifest de licenças, com importação de fontes compatíveis.
6. **Empacotamento**: AppImage ou PKGBUILD para o CachyOS.

## Testes

- Rust: parser de log (fixtures reais e sintéticas), máquina de estado, parsing de config.
- Pipeline: validador com rotas válidas e quebradas, schema.
- Frontend: renderização das marcações de cor e teste de contraste da paleta.
- Manual: checklist do spike e uma campanha do Ato 1 jogada com o overlay.
