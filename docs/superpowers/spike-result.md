# Resultado do spike de janela e atalhos

Data: 2026-12-16/17 · Tauri 2.13.1 (CLI 2.13.1) · `tauri-plugin-global-shortcut` 2.4.1 (`global-hotkey` 0.8.0) · KDE Plasma 6.8.4 (KWin 6.8.4, Wayland) · webkit2gtk-4.1 2.54.5 · NVIDIA RTX 5070, driver 620.85.02 · dois monitores (DP-3 2560×1440 em +1920+0, HDMI 1920×1080 em +0+0).

```
janela: xwayland
atalhos: plugin-x11
focusable_false_ok: sim
esc_global_ok: sim
variaveis_ambiente: GDK_BACKEND=x11 WEBKIT_DISABLE_DMABUF_RENDERER=1
regras_kwin: [poe2overlay-keep-above] em ~/.config/kwinrulesrc — classe (regex, completa) ^(spike|poe2-overlay)\s; manter acima = forçar sim; camada = forçar overlay; aceitar foco = forçar não
observações: ver abaixo
```

## Checklist (variante plugin, XWayland)

| Item | Rodada 1 | Depois da correção (0980421) |
|---|---|---|
| 1. Visível por cima do jogo, também após Alt+Tab | sim (com a regra do KWin) | reteste do Alt+Tab pendente |
| 2. Clique atravessa com click-through | sim | — |
| 3. Atalhos com o jogo em foco, uma vez por toque, jogo não reage | sim | — |
| 4. Alt sozinho não dispara | sim | — |
| 5. F9 liga/desliga cliques no overlay | sim | — |
| 6. F10 esconde/mostra sem tirar o foco | sim, mas deixava frame parcial | 5/5 ciclos inteiros (captura automática); reteste manual pendente |
| 7. Esc sai do modo; fora dele chega ao jogo | não: Esc continuava capturado | grab solto confirmado no servidor X; reteste manual pendente |

Critério do builder check 4 atendido: com o PoE2 em janela sem borda, o guia fica por cima, deixa o clique passar e os atalhos funcionam com o jogo em foco. O portal e o plano B (layer-shell) não foram necessários. A variante portal só foi compilada: sem um `.desktop` instalado, `register_host_app` falha ("App info not found").

## Problemas encontrados e o que o app precisa fazer (Task 13)

1. **Janela não desenha** ("Failed to create GBM buffer … Argumento inválido"): NVIDIA + WebKitGTK com DMA-BUF. Definir `WEBKIT_DISABLE_DMABUF_RENDERER=1` em `main.rs`, como o `GDK_BACKEND`.
2. **O jogo cobre o overlay quando ativo.** O PoE2 (`steam_app_2694490`) se marca `_NET_WM_STATE_FULLSCREEN` mesmo em janela sem borda, e a tela cheia ativa fica acima de "manter acima". Resolve com a regra do KWin acima (camada overlay). O app real precisa ter WM_CLASS `poe2-overlay`, e o README/HANDOFF deve explicar a regra.
3. **`focusable(false)` não impede o KWin de ativar a janela ao aparecer.** A regra "aceitar foco = não" resolve.
4. **`set_ignore_cursor_events` antes de `show()` dá panic** (janela GTK ainda não realizada). Chamar depois do `show()`.
5. **Esc preso depois do `unregister`.** O `global-hotkey` 0.8.0 (X11) faz `ungrab_key` sem flush. Contorno: depois do `unregister("Escape")`, chamar `register` com um atalho já ativo (a tecla de `edit_mode`); o `check()` dele esvazia o buffer e o erro `AlreadyRegistered` é esperado.
6. **Frame parcial depois de `hide()`/`show()`.** No X11 o conteúdo se perde e o WebKit só repinta o que mudou. O F10 deve esconder por CSS (`visibility: hidden` no conteúdo) e ligar `set_ignore_cursor_events(true)`, sem desmapear a janela.
