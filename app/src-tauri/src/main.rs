// Prevents additional console window on Windows in release, DO NOT REMOVE!!
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

/// Resultado do spike: o guia roda em XWayland e a NVIDIA precisa do DMA-BUF desligado.
fn set_default_env(name: &str, value: &str) {
    if std::env::var_os(name).is_none() {
        // SAFETY: chamado no início de `main`, antes de qualquer outra thread existir.
        unsafe { std::env::set_var(name, value) };
    }
}

fn main() {
    set_default_env("GDK_BACKEND", "x11");
    set_default_env("WEBKIT_DISABLE_DMABUF_RENDERER", "1");
    poe2_overlay_lib::run()
}
