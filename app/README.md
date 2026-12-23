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

As janelas não aparecem no Alt+Tab nem na barra de tarefas. Use os atalhos ou o ícone na bandeja.

## Desenvolvimento

```bash
pnpm install
```

```bash
pnpm tauri dev
```
