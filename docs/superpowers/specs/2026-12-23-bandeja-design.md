# Ícone na bandeja: design (aprovado em 23/12/2026)

**Intenção:** as janelas não têm decoração nem aparecem na barra de tarefas; hoje só o terminal encerra o app. O ícone mostra que ele está rodando e dá acesso às ações, inclusive sair.

**Menu:** Mostrar/ocultar overlay (F10) · Guia completo (F8) · Modo edição (F9) · separador · Abrir arquivo de configuração · separador · Sair. As teclas vêm do `config.toml`.

**Comportamento**
- Os cliques entram na fila do `Dispatcher`, como os atalhos; nada bloqueia no handler do menu.
- "Guia completo" abre mesmo sem o jogo em foco (o F8 não muda). Se já estiver visível, oculta.
- "Mostrar/ocultar" equivale ao F10; fora do jogo o overlay continua escondido.
- "Abrir arquivo de configuração" usa `xdg-open`; se o arquivo não existir, é criado antes com os valores atuais.
- "Sair" salva a geometria do overlay (se em edição) e do guia completo (se visível) e encerra.
- Se a bandeja falhar, o app abre normalmente, com aviso no rodapé.

**Fora do escopo:** reagir ao clique esquerdo (o Tauri não emite esse evento no Linux), iniciar com o sistema, ícone que muda de estado.

**Abordagens**
1. **Tauri `tray-icon` (escolhida):** nativa, sem plugin; exige `libayatana-appindicator`, já instalada.
2. `ksni` (D-Bus direto): permitiria clique esquerdo, mas é mais uma dependência e duplica o Tauri.

**A cargo de quem implementa:** nomes internos e organização dos testes.
