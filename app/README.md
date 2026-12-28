# poe2-overlay

Overlay para Linux que guia a campanha do Path of Exile 2: lê o `Client.txt` do jogo e mostra os passos da zona atual por cima dele. Feito em Tauri 2 e TypeScript.

## Ambientes

| Ambiente | Situação |
|---|---|
| KDE Plasma (Wayland) | Testado |
| Outros desktops com XWayland (GNOME, Hyprland etc.) | Experimental: não testado |
| Jogo como cliente Wayland nativo (ex.: `PROTON_ENABLE_WAYLAND=1`) ou sessão sem XWayland | Não suportado |

Não é preciso criar regra no gerenciador de janelas. Use o jogo em janela sem borda.

## Mover e ajustar

- **Overlay:** F9 entra no modo edição. Arraste a barra para mover e o quadrado amarelo para redimensionar. Esc sai.
- **Guia completo:** F11 abre e fecha. Arraste pelo cabeçalho; o quadrado amarelo redimensiona.
- **Mapa:** mostra o layout da zona atual e a segue quando você troca de zona. `Alt+→` troca a imagem ou, se ela não carregou, tenta de novo. O F9 também move e redimensiona o mapa. A opacidade fica em `[map]` no `config.toml`.

As janelas não aparecem no Alt+Tab nem na barra de tarefas. Use os atalhos ou o ícone na bandeja.

## Créditos dos mapas

- [Kami-Guru/path-of-levelling-2](https://github.com/Kami-Guru/path-of-levelling-2) (MIT): mapas de Lolcohol, usados com autorização dos autores.
- [Lailloken/Exile-UI](https://github.com/Lailloken/Exile-UI) (MIT).

As imagens são baixadas dos repositórios originais quando necessário; este projeto não as redistribui. Elas são anteriores ao 1.0 e podem divergir do jogo. Não há mapas dos Atos 5 e 6, nem de The Riverbank, Valley of the Titans e Abandoned Prison.

## Desenvolvimento

```bash
pnpm install
```

```bash
pnpm tauri dev
```
