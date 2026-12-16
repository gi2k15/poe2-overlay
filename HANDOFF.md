# HANDOFF

**Objetivo:** overlay Linux (CachyOS/KDE Wayland) para a campanha do Path of Exile 2 1.0. Ele lê o `Client.txt` e mostra o guia da zona atual, além de layouts da comunidade numa segunda janela.

**Feito:** brainstorming e design em `docs/design/2026-12-16-overlay-campanha-design.md`.

**Decisões principais:** Tauri 2 + TS. XWayland. Click-through com modo edição. Rota gerada automaticamente (GitHub Action + API do Claude, a partir da poe2wiki e de repositórios OSS) e publicada via PR revisado. Layouts só da comunidade, com licença compatível; a janela de mapa fica escondida quando a zona não tem layout.

**Estado atual:** só o design. Ainda não há código.

**Próximos passos:**
1. Escrever o plano de implementação (sessão nova), começando pelo spike de janela e atalhos.
2. Rodar o PoE2 uma vez para confirmar o caminho do `Client.txt` (a pasta `logs/` ainda não existe na instalação em `/media/disco_bigdata/SteamLibrary/steamapps/common/Path of Exile 2`).

**Como rodar:** ainda não há nada para rodar.
