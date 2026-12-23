# Janela universal: plano de implementação

> **Para agentes:** SUB-SKILL OBRIGATÓRIA: superpowers:subagent-driven-development ou superpowers:executing-plans, tarefa por tarefa. Os passos usam checkbox (`- [ ]`).

**Goal:** overlay e guia completo ficam por cima do PoE2 em qualquer desktop com XWayland, sem regra no gerenciador de janelas, e continuam movíveis e redimensionáveis só com o mouse.

**Architecture:** as duas janelas viram X11 `override-redirect` antes do primeiro `show`. Como o gerenciador deixa de controlá-las, o front captura o ponteiro e envia o deslocamento desde o início do arraste; o Rust calcula a geometria (módulo puro), aplica e grava. O `focus.rs` pede para reerguer as janelas quando o jogo ganha foco.

**Tech Stack:** Tauri 2.13 / tao 0.38, `gtk` 0.19 (já no `Cargo.lock`), x11rb, TypeScript sem framework, Vitest + jsdom.

**Spec:** `docs/superpowers/specs/2026-12-23-janela-universal-design.md`

## Global Constraints

- Nunca bloquear dentro de handler de atalho ou do menu da bandeja: eles só enfileiram no `Dispatcher`.
- Chamadas GTK só na thread principal; não segurar nenhum `Mutex` nosso ao chamar a janela ou `run_effects`.
- Geometria em pixels físicos, em `[guide]` e `[full_guide_window]`; o formato do `config.toml` não muda.
- Sem opção de "janela gerenciada" e sem nenhum código que toque no `kwinrulesrc`.
- Nenhum atalho novo; nenhum controle que dependa de foco de teclado ou de popup nativo.
- Tamanho mínimo lógico: guia completo 420×320 (o atual); overlay 280×200 (novo).
- Não testar em GNOME nem Hyprland. Distribuição (parte 2) fica fora.
- Não fazer merge de `spike/override-redirect`.
- Trabalho na branch `janela-universal`, criada da `main`; merge só depois do teste do Bruno na Tarefa 5.

## Review Focus

- **Esc, F10 ou F11 no meio de um arraste:** o arraste termina, a última posição é gravada e os eventos seguintes são ignorados (testes na Tarefa 3).
- **Monitor desligado desde a última vez:** a janela abre alcançável e o `config.toml` não é regravado por isso (Tarefas 3 e 4).
- **Primeira execução, sem posição salva:** sem gerenciador, o guia completo abriria em (0,0); deve abrir centralizado no monitor principal, inteiro na tela (Tarefa 4).
- **Janela salva mais alta que os monitores:** a alça ficaria fora da tela para sempre; a altura é limitada ao abrir (Tarefa 3).
- **Rota ou zona muda durante o arraste:** a barra é recriada pelo `renderGuide`; a captura fica no elemento raiz e o arraste continua (Tarefa 3).

## Arquivos

| Arquivo | Papel |
|---|---|
| `app/src-tauri/src/geometry.rs` (novo) | Matemática pura: mover, redimensionar, manter alcançável, abrir |
| `app/src-tauri/src/drag.rs` (novo) | Estado do arraste, comandos do front e gravação |
| `app/src-tauri/src/unmanaged.rs` (novo) | `override-redirect` e `raise` (GTK) |
| `app/src/drag.ts` (novo) | Ponteiro, captura e envio do deslocamento |
| `app/src/edit.ts`, `main.ts`, `full.ts`, `full-guide.ts`, CSS | Botões no lugar de campo e lista; uso do `drag.ts` |
| `lib.rs`, `full_window.rs`, `core.rs`, `capabilities/*.json` | Integração |

---

### Task 1: teste no KDE sem as regras do KWin (Bruno, com o jogo)

A abordagem depende deste resultado: no teste de 23/12 as duas regras estavam ativas. Nenhum código é escrito antes dele.

- [x] **Passo 1: preparar o protótipo.** `git worktree add ../poe2-overlay-spike spike/override-redirect`, depois `pnpm --dir ../poe2-overlay-spike/app install` e `pnpm tauri build --debug --no-bundle` na pasta `app` dele. Compilar do mesmo jeito a `main`, para o controle.
- [x] **Passo 2: confirmar com o Bruno e fazer o backup.** Copiar `~/.config/kwinrulesrc` para `~/.config/kwinrulesrc.bak-janela-universal` e mostrar o valor atual de `[General] Order`. **Só seguir com o "sim" dele.**
- [x] **Passo 3: desativar as regras.** `kwriteconfig6 --file kwinrulesrc --group <regra> --key Enabled --type bool false` nas duas, depois `qdbus6 org.kde.KWin /KWin reconfigure`. Tirar o nome de `[General] Order` **não** desativa: o KWin 6.8 recoloca na lista todo grupo do arquivo.
- [x] **Passo 4: controle.** Bruno abre o app da `main` com o jogo em foco. Esperado: o jogo **cobre** o overlay. Se não cobrir, as regras ainda valem e o teste não prova nada: parar e investigar.
- [x] **Passo 5: teste.** Bruno fecha o da `main` e abre o protótipo com `POE2_SPIKE_OR=1`. Conferir: por cima do jogo; idem após Alt+Tab e após trocar de zona; clique atravessa; F11 abre, clica e rola; overlay some fora do jogo.
- [x] **Passo 6: restaurar.** Regravar o `Order` original, `reconfigure`, remover a worktree e anotar o resultado em "Fatos" da spec. Commit: `docs: resultado do teste sem as regras do KWin`.

**Se o Passo 5 falhar:** parar aqui, restaurar as regras e voltar à spec com o Bruno.

---

### Task 2: modo edição só com o mouse

**Arquivos:** `app/src/edit.ts`, `app/src/styles.css`; testes em `app/src/edit.test.ts`.

**Interfaces — Produz:** `setEditMode(root, on, state, cb)` com a mesma assinatura. Marcação: `button.fonte-menos`, `span.fonte-valor`, `button.fonte-mais`, `div.personagens > button.personagem`. `EditCallbacks` não muda nesta tarefa.

- [ ] **Passo 1: testes que falham.** Substituir os testes de `input[type=number]` e `select` por:

```ts
const q = (s: string) => root.querySelector<HTMLButtonElement>(s)!;

test('botões da fonte respeitam 10..24 e acumulam cliques', () => {
  setEditMode(root, true, s, cb); // fontSize 14
  q('.fonte-mais').click();
  q('.fonte-mais').click();
  expect(cb.onAppearance).toHaveBeenLastCalledWith({ opacity: 0.82, fontSize: 16 });
  expect(q('.fonte-valor').textContent).toBe('16');
  setEditMode(root, true, { ...s, appearance: { ...s.appearance, fontSize: 24 } }, cb);
  expect(q('.fonte-mais').disabled).toBe(true);
  setEditMode(root, true, { ...s, appearance: { ...s.appearance, fontSize: 10 } }, cb);
  expect(q('.fonte-menos').disabled).toBe(true);
});

test('personagens são botões; o atual fica marcado e não dispara', () => {
  setEditMode(root, true, s, cb); // ['A', 'B'], atual 'A'
  const b = [...root.querySelectorAll<HTMLButtonElement>('.personagens .personagem')];
  expect(b.map((x) => [x.textContent, x.getAttribute('aria-pressed')])).toEqual([['A', 'true'], ['B', 'false']]);
  b[0].click();
  expect(cb.onSelectCharacter).not.toHaveBeenCalled();
  b[1].click();
  expect(cb.onSelectCharacter).toHaveBeenCalledWith('B');
});

test('sem personagem atual mostra o aviso', () => {
  setEditMode(root, true, { ...s, current: null }, cb);
  expect(root.querySelector('.personagens')!.textContent).toContain('(sem personagem)');
  expect(root.querySelector('[aria-pressed="true"]')).toBeNull();
});

test('nenhum controle pede teclado ou popup nativo', () => {
  setEditMode(root, true, s, cb);
  expect(root.querySelector('select, input:not([type=range])')).toBeNull();
});
```

- [ ] **Passo 2:** `pnpm --dir app vitest run src/edit.test.ts` → FALHA nos testes novos.
- [ ] **Passo 3: implementar em `edit.ts`.** O tamanho da fonte vira variável local da barra, porque o evento `appearance` não a recria. Slider e textos ficam. Botões com `type="button"` e `aria-label` ("Diminuir fonte", "Aumentar fonte"). O `mousedown` da barra ignora `input, button, .personagens` (a última cobre a barra de rolagem da lista).
- [ ] **Passo 4: CSS.** Botões escuros (`#2b2b2b`, borda `#ffffff33`, texto branco, área mínima 22×22 px; desabilitado com opacidade 0.4; `aria-pressed="true"` com borda `var(--quest)`). `.personagens`: `flex-basis: 100%`, quebra de linha, `max-height: 84px`, `overflow-y: auto`. `.personagem`: `max-width: 100%`, texto cortado com reticências. Remover as regras de `input[type=number]`.
- [ ] **Passo 5:** `pnpm --dir app vitest run` e `pnpm --dir app build` → tudo passa.
- [ ] **Passo 6: commit** `feat: modo edição usa botões para fonte e personagem`.

---

### Task 3: mover e redimensionar pelo app

**Arquivos:** criar `geometry.rs`, `drag.rs`, `app/src/drag.ts`, `app/src/drag.test.ts`; alterar `lib.rs`, `full_window.rs`, `capabilities/*.json`, `edit.ts`, `main.ts`, `full.ts`, `full-guide.ts`, `full.css` e os testes afetados.

**Interfaces — Produz:**

```rust
// geometry.rs — tudo em pixels físicos
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Rect { pub x: i32, pub y: i32, pub width: u32, pub height: u32 }
pub struct Limits { pub min: (u32, u32), pub header: u32, pub visible: u32, pub monitors: Vec<Rect> }
pub fn keep_reachable(r: Rect, l: &Limits) -> Rect;
pub fn moved(start: Rect, dx: i32, dy: i32, l: &Limits) -> Rect;
pub fn resized(start: Rect, dw: i32, dh: i32, l: &Limits) -> Rect;
pub fn for_opening(saved: Rect, l: &Limits) -> Rect;
/// Centro do monitor, com o tamanho limitado ao dele.
pub fn centered(width: u32, height: u32, monitor: Rect) -> Rect;

// drag.rs
pub struct WindowDrag(Mutex<Option<ActiveDrag>>);            // Default; app.manage antes das janelas
pub fn limits(window: &WebviewWindow) -> tauri::Result<Limits>; // converte pela escala; mínimo conforme o label
pub fn finish_drag(app: &AppHandle, label: &str);            // encerra e grava, se for a janela `label`
// comandos: drag_begin(window, kind: "move" | "resize"), drag_update(window, dx: f64, dy: f64), drag_end(window, dx, dy)
```

```ts
// drag.ts
export type DragKind = 'move' | 'resize';
export interface DragApi {
  begin(kind: DragKind): Promise<unknown>;
  update(dx: number, dy: number): Promise<unknown>;
  end(dx: number, dy: number): Promise<unknown>;
}
export interface DragTargets { move: string; resize: string; ignore: string }
export function installWindowDrag(host: HTMLElement, targets: DragTargets, api?: DragApi): void;
```

- [ ] **Passo 1: testes que falham em `geometry.rs`.** Limites dos testes: `min (280, 200)`, `header 40`, `visible 120`, monitores do Bruno `A = (0,0,1920,1080)` e `B = (1920,0,2560,1440)`.

```rust
fn r(x: i32, y: i32, width: u32, height: u32) -> Rect { Rect { x, y, width, height } }

#[test] fn free_move_and_between_monitors() {
    assert_eq!(moved(r(100, 100, 380, 520), 50, -20, &l()), r(150, 80, 380, 520));
    assert_eq!(moved(r(1700, 100, 380, 520), 100, 0, &l()), r(1800, 100, 380, 520)); // na divisa
}
#[test] fn header_stays_reachable() {
    assert_eq!(moved(r(100, 100, 380, 520), 0, -500, &l()).y, 0);
    assert_eq!(moved(r(100, 100, 380, 520), -5000, 0, &l()).x, 120 - 380);
    assert_eq!(moved(r(2000, 100, 380, 520), 9000, 0, &l()).x, 4480 - 120);
    assert_eq!(moved(r(2000, 100, 380, 520), 0, 9000, &l()).y, 1440 - 40);
}
#[test] fn resize_respects_min_and_origin() {
    assert_eq!(resized(r(100, 100, 380, 520), 50, 30, &l()), r(100, 100, 430, 550));
    assert_eq!(resized(r(100, 100, 380, 520), -900, -900, &l()), r(100, 100, 280, 200));
    // com parte fora à esquerda, encolher não pode esconder o cabeçalho
    assert_eq!(resized(r(-250, 100, 380, 520), -100, 0, &l()), r(-160, 100, 280, 520));
}
#[test] fn opening() {
    assert_eq!(for_opening(r(2000, 50, 380, 520), &l()), r(2000, 50, 380, 520));   // válida: intacta
    assert_eq!(for_opening(r(2000, 50, 380, 520), &only_a()), r(1800, 50, 380, 520)); // B desligado
    assert_eq!(for_opening(r(10, 10, 5, 5), &l()), r(10, 10, 280, 200));
    assert_eq!(for_opening(r(10, 10, 380, 3000), &l()).height, 1440);              // alça alcançável
}
#[test] fn extremes_do_not_panic() {
    let none = Limits { monitors: vec![], ..l() };
    assert_eq!(keep_reachable(r(5, 5, 380, 520), &none), r(5, 5, 380, 520));
    keep_reachable(r(i32::MAX, i32::MIN, u32::MAX, 1), &l());
    moved(r(i32::MAX, 0, 380, 520), i32::MAX, i32::MIN, &l());
}
#[test] fn centered_fits() {
    assert_eq!(centered(760, 860, r(1920, 0, 2560, 1440)), r(2820, 290, 760, 860));
    assert_eq!(centered(760, 860, r(0, 0, 1366, 768)), r(303, 0, 760, 768));
}
```

- [ ] **Passo 2:** `cargo test --manifest-path app/src-tauri/Cargo.toml geometry` → não compila (funções ausentes).
- [ ] **Passo 3: implementar `geometry.rs`.** `keep_reachable`: para cada monitor, calcular a posição mais próxima com `y` entre o topo e `base − header`, e pelo menos `min(visible, width)` px de largura dentro dele; ficar com o candidato de menor deslocamento. Sem monitores, devolver como veio. Contas em `i64` com saturação na volta; `max`/`min` em vez de `clamp`, que entra em panic se os limites se cruzarem. `resized` e `for_opening` aplicam tamanho e depois `keep_reachable`; `for_opening` limita a altura à do monitor mais alto.
- [ ] **Passo 4: testes que falham em `drag.rs`**, sobre o estado puro `ActiveDrag { label, kind, start, scale, limits, last: Option<Rect> }`, com `fn apply(&mut self, dx: f64, dy: f64) -> Rect`:

```rust
#[test] fn css_delta_uses_scale()  // escala 2.0, start (100,100,380,520), move (10.0, 5.0) → (120, 110, 380, 520), e last guarda esse valor
#[test] fn delta_is_from_start()   // apply(10,0) e apply(20,0) → x = 120 com escala 1.0, não 130
#[test] fn take_only_same_window() // take(&mut Some(drag do guia), "full-guide") → None e o arraste continua; com "guide" → devolve last e limpa
#[test] fn no_movement_saves_nothing() // begin sem apply: take devolve o arraste com last == None
```

- [ ] **Passo 5: implementar `drag.rs`.**
  - `drag_begin`: na janela do overlay, não faz nada fora do modo edição. Lê `outer_position`/`inner_size`, escala e monitores.
  - `drag_update`: sem arraste ativo da mesma janela, não faz nada. Calcula sob o lock, solta e só então chama `set_size` (só em `resize`) e `set_position`.
  - `drag_end`: último `update` e `finish_drag`.
  - `finish_drag`: grava `last` por `set_guide_geometry` ou `set_full_guide_geometry` + `run_effects`. Vira o **único** caminho de gravação.
  - `limits`: `header` 40, `visible` 120 e mínimos lógicos multiplicados pela escala.
- [ ] **Passo 6: integrar no Rust.** Registrar comandos e estado. `set_edit_mode(false)` chama `finish_drag(app, GUIDE)` no lugar da leitura e gravação atual (depois de `edit_mode = false`). Em `full_window.rs`, `hide_full_guide` e o `CloseRequested` chamam `finish_drag(app, FULL_GUIDE)`; `physical_geometry` e `save_geometry` saem, e `save_on_quit` só encerra o arraste. Overlay ganha `.min_inner_size(280.0, 200.0)`. Tirar `allow-start-dragging` e `allow-start-resize-dragging` das duas capabilities.
- [ ] **Passo 7: testes que falham em `drag.test.ts`** (jsdom; `setPointerCapture` substituído por stub; `PointerEvent` com `screenX`/`screenY`; API falsa com promessas controladas):

```ts
test('move: begin, update com o deslocamento desde o início, end')  // (100,100) → (130,90) → begin('move'), update(30,-10), end(30,-10)
test('alça usa resize e tem prioridade sobre move')
test('botão, slider e botão direito não iniciam arraste')
test('no máximo um update em voo; o último deslocamento vence')     // 3 moves com o 1º update pendente → só mais um update, com o 3º valor
test('end sai uma vez só, depois do update pendente')               // pointerup seguido de lostpointercapture
test('pointercancel e pointermove com buttons=0 encerram com o último deslocamento')
test('continua se o conteúdo do host for recriado no meio')         // host.replaceChildren() entre down e move
test('begin rejeitado não envia update nem end, e o próximo arraste funciona')
```

- [ ] **Passo 8: implementar `drag.ts`** com listeners e captura em `host` e deslocamento por `screenX`/`screenY` (conferido no WebKitGTK: não oscila enquanto a janela se move). A API padrão chama os três comandos por `invoke`.
- [ ] **Passo 9: usar nas páginas.** `main.ts`: `installWindowDrag(root, { move: '.barra', resize: '.alca', ignore: 'input, button, .personagens' })`. `full.ts`: `installWindowDrag(document.body, { move: '.cab', resize: '#alca', ignore: 'button' })`. Remover `onStartMove`/`onStartResize` de `EditCallbacks`, `onStartMove` de `bindHeaderActions`, os listeners de `mousedown` e os testes deles. `user-select: none` em `.cab` do `full.css`.
- [ ] **Passo 10:** `cargo test --manifest-path app/src-tauri/Cargo.toml`, `pnpm --dir app vitest run` e `pnpm --dir app build` → tudo passa; `git grep -n "startDragging\|startResizeDragging\|start-dragging\|start-resize" -- app/src app/src-tauri/capabilities` → vazio.
- [ ] **Passo 11: commit** `feat: mover e redimensionar as janelas pelo próprio app`.

---

### Task 4: janelas não gerenciadas, reerguidas quando o jogo ganha foco

**Arquivos:** criar `unmanaged.rs`; alterar `Cargo.toml` (`gtk = "0.19"` na seção Linux), `lib.rs`, `full_window.rs`, `core.rs`.

**Interfaces — Consome:** `drag::limits`, `geometry::{Rect, for_opening, centered}`. **Produz:**

```rust
// unmanaged.rs
/// Chamar na thread principal, antes do primeiro `show`.
pub fn make_unmanaged(window: &WebviewWindow) -> tauri::Result<()>;
/// Não bloqueia: agenda na thread principal. Overlay primeiro, guia completo depois (fica por cima).
pub fn raise_windows(app: &AppHandle);
// core.rs: Effect::RaiseWindows
// full_window.rs: pub fn is_shown() -> bool; fn decide_toggle(shown: bool, can_show: bool) -> ToggleAction
```

- [ ] **Passo 1: testes que falham.**

```rust
// core.rs (ajustar também os testes atuais que esperam só ToggleVisible ao ganhar foco)
#[test] fn game_focus_raises_windows() {
    let mut c = core();
    assert_eq!(c.on_action(HotkeyAction::GameActive(false)), vec![Effect::ToggleVisible]);
    assert_eq!(c.on_action(HotkeyAction::GameActive(true)), vec![Effect::ToggleVisible, Effect::RaiseWindows]);
    assert_eq!(c.on_action(HotkeyAction::GameActive(true)), vec![]);
}
#[test] fn raise_also_without_focus_option() {
    let mut c = core();
    c.config.only_when_game_focused = false;
    c.on_action(HotkeyAction::GameActive(false));
    assert!(c.effective_visible());
    assert!(c.on_action(HotkeyAction::GameActive(true)).contains(&Effect::RaiseWindows));
}
// full_window.rs
#[test] fn toggle_decision() {
    assert_eq!(decide_toggle(true, true), ToggleAction::Hide);
    assert_eq!(decide_toggle(true, false), ToggleAction::Hide);
    assert_eq!(decide_toggle(false, true), ToggleAction::Show);
    assert_eq!(decide_toggle(false, false), ToggleAction::Ignore);
}
```

- [ ] **Passo 2:** `cargo test --manifest-path app/src-tauri/Cargo.toml` → FALHA.
- [ ] **Passo 3: `unmanaged.rs`.** `make_unmanaged`: `gtk_window()`, `realize()`, `set_override_redirect(true)` na GdkWindow; sem GdkWindow, erro em vez de seguir em silêncio. `raise_windows`: `run_on_main_thread` e `GdkWindow::raise()`; o guia completo só se `is_shown()`.
- [ ] **Passo 4: abertura.** Nas duas funções de criação, `make_unmanaged` antes de qualquer `show`. Com `x` e `y` salvos: `for_opening`. Sem posição: o overlay mantém o canto superior direito; o guia completo usa `centered` no monitor principal, com o tamanho lógico convertido pela escala. Nada disso grava o config.
- [ ] **Passo 5: guia completo.** `toggle_full_guide` perde `is_minimized`, `unminimize` e `set_focus` (sem efeito numa janela não gerenciada). Atualizar os comentários que citam a regra do KWin e renomear o teste `kwin_rule_titles` para `window_titles`.
- [ ] **Passo 6: poller sempre.** Remover o `if only_when_game_focused` em volta de `spawn_poller`; a opção continua valendo em `effective_visible`.
- [ ] **Passo 7:** `cargo test --manifest-path app/src-tauri/Cargo.toml` → passa.
- [ ] **Passo 8: conferir em display virtual**, sem tocar na tela do Bruno. `pnpm tauri build --debug --no-bundle`; rodar em `xvfb-run -s "-screen 0 1600x1000x24"`, sem `WAYLAND_DISPLAY`, com `HOME` e `XDG_*` numa pasta temporária. Com `xdotool` e capturas por `import`:
  - as duas janelas com `override_redirect=1` (Xlib ou x11rb);
  - F9, arrastar a barra e a alça, Esc: posição e tamanho batem com o `[guide]` gravado;
  - Esc com o botão ainda apertado: a janela para e a última posição é gravada;
  - F11: abre centralizado; arrastar, redimensionar abaixo do mínimo (para em 420×320), ✕;
  - `[guide] x = 9000` no config: abre dentro da tela e o arquivo não muda.
- [ ] **Passo 9: commit** `feat: overlay por cima do jogo sem regra do gerenciador de janelas`.

---

### Task 5: teste final no KDE e documentação

- [ ] **Passo 1:** com o "sim" do Bruno, desativar de novo as duas regras (Tarefa 1, Passos 2 e 3).
- [ ] **Passo 2: Bruno testa com o jogo:**
  1. Overlay por cima do jogo, também após Alt+Tab e troca de zona; o clique atravessa.
  2. Alt+↓, Alt+↑, F9, F10 e F11 com o jogo em foco.
  3. Modo edição: mover (inclusive entre os dois monitores), redimensionar, opacidade, fonte −/+, trocar personagem; sem piscar nem sumir.
  4. Esc no meio de um arraste: a janela para e nada fica preso.
  5. Guia completo: mover, redimensionar, rolar, clicar e Shift+clicar num passo, ✕, F11 repetido.
  6. Fechar e abrir o app: as duas janelas voltam ao mesmo lugar e tamanho.
  7. `only_when_game_focused = false`: o overlay volta para cima do jogo depois do Alt+Tab.
- [ ] **Passo 3: documentar.** HANDOFF: a regra do KWin deixa de ser requisito e pode ser removida (com os comandos), janelas não gerenciadas, arraste próprio, gravação ao soltar, suporte experimental fora do KDE, próximo passo = design da parte 2. Spec: resultado final. `app/README.md`: ambientes suportados (KDE testado; demais com XWayland, experimental; jogo em Wayland nativo, não).
- [ ] **Passo 4:** rodar os testes de Rust, Vitest e pytest; revisão final do conjunto; merge na `main` e push.
- [ ] **Passo 5:** perguntar ao Bruno se as regras ficam desativadas, são apagadas ou restauradas, e se a branch `spike/override-redirect` pode ser apagada.

## Decisões deste plano (para o Bruno corrigir)

- A geometria é gravada **ao soltar o mouse**, e não ao sair da edição ou fechar o guia. Assim, abrir com um monitor desligado não apaga a posição salva.
- Tamanho mínimo do overlay: 280×200.
- Ficam sempre visíveis pelo menos 120 px da largura e 40 px do topo da janela, e o topo nunca passa da borda superior do monitor.
- Sem posição salva, o guia completo abre no centro do monitor principal.
