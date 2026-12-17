# HANDOFF

**Objetivo:** overlay para Linux (CachyOS/KDE Wayland) que guia a campanha do Path of Exile 2 1.0 com o máximo de dicas e com layouts de mapa. Ele lê o `Client.txt` e mostra o guia da zona atual.

**Feito:** brainstorming completo (via skill superpowers), design em `docs/superpowers/specs/2026-12-16-overlay-campanha-design.md`, mockup aprovado em `docs/superpowers/specs/overlay.mockup.html` e builder check incorporado. Repositório agora público.

**Decisões principais:** Tauri 2 + TS sobre XWayland, com o jogo em janela sem borda. Click-through; atalhos Alt+↓/↑ para os passos, Alt+→ para o layout, F9 para o modo edição e F10 para mostrar/ocultar. Rota gerada automaticamente: GitHub Action + API do Claude com web search, usando só fatos reescritos e confirmados em pelo menos duas fontes, poe2wiki e repositórios OSS, com pipeline incremental que abre PR. Layouts dos Atos 1–4 do Path of Levelling 2, condicionados a permissão; os Atos 5–6 entram quando surgir fonte licenciada.

**Estado atual:** design aguardando aprovação final do Bruno. Ainda não há código.

**Próximos passos:**
1. Aprovar o design e escrever o plano (`superpowers:writing-plans`) numa sessão nova.
2. Jogar alguns minutos do PoE2 1.0 para gerar um `Client.txt` real, que vai virar fixture.
3. Enviar o pedido de permissão dos layouts (rascunho virá no plano).

**Como rodar:** ainda não há nada para rodar.
