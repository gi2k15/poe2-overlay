import { listen } from "@tauri-apps/api/event";

const byId = (id: string) => document.getElementById(id) as HTMLElement;

listen<{ name: string; count: number }>("spike-key", (e) => {
  byId("last-key").textContent = `último atalho: ${e.payload.name} (${e.payload.count})`;
});

listen<boolean>("spike-clickthrough", (e) => {
  byId("click-through").textContent = `click-through: ${e.payload ? "ligado" : "desligado"}`;
});

listen<boolean>("spike-visible", (e) => {
  document.body.style.visibility = e.payload ? "visible" : "hidden";
});

let clicks = 0;
byId("btn").addEventListener("click", () => {
  clicks += 1;
  byId("clicks").textContent = `cliques: ${clicks}`;
});
