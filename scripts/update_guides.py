#!/usr/bin/env python3
"""Atualiza os guias: baixa os dados do jogo, valida a rota online e, se algo mudou, pede ao
Claude Code (local, plano Pro, sem API paga) para revisar data/route.json.

Nunca faz commit nem push: o resultado fica no diff para o Bruno revisar.
Uso: scripts/update-guides [--check-only] [--no-claude] [--model NOME]
Saída: 0 = rota válida ao final; 1 = erros de validação; 2 = falha de coleta/ambiente.
"""
import argparse
import json
import os
import re
import shutil
import subprocess
import sys
import urllib.request
from datetime import datetime, timezone
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
DATA = ROOT / "data"
UV = ["uv", "run", "--project", str(ROOT / "pipeline"), "poe2route"]
# Aviso esperado nos Atos 5–6 (a wiki não tem tabela de recompensas): não conta como mudança.
EXPECTED = re.compile(r"sem tabela de recompensas na wiki")
CLAUDE_TOOLS = ",".join([
    "Read", "Edit", "Write", "Grep", "Glob", "WebFetch", "WebSearch",
    "Bash(uv run --project pipeline poe2route:*)", "Bash(uv run --project pipeline pytest:*)",
    "Bash(git diff:*)", "Bash(git status:*)",
])


# Fontes candidatas de layouts de zona (repositório, pasta das imagens). A janela de mapa só usa
# imagens com commit depois do lançamento do 1.0 (11/12/2026); ver docs/superpowers/specs/2026-12-19-mapa-layouts-design.md.
LAYOUT_SOURCES = [("Kami-Guru/path-of-levelling-2", "assets/Layout Images/poe2")]
RELEASE_1_0 = "2026-12-11"


def layout_source_date(repo: str, path: str, get=None) -> str | None:
    """Data (AAAA-MM-DD) do último commit que mexeu em `path` no repositório, ou None se falhar."""
    url = f"https://api.github.com/repos/{repo}/commits?per_page=1&path={path.replace(' ', '%20')}"
    try:
        if get is None:
            req = urllib.request.Request(url, headers={"User-Agent": "poe2-overlay-update-guides"})
            with urllib.request.urlopen(req, timeout=20) as r:
                data = json.load(r)
        else:
            data = get(url)
        return data[0]["commit"]["committer"]["date"][:10]
    except Exception:
        return None


def layout_report(get=None) -> list[str]:
    out = []
    for repo, path in LAYOUT_SOURCES:
        d = layout_source_date(repo, path, get)
        if d is None:
            out.append(f"{repo}: não deu para consultar")
        elif d >= RELEASE_1_0:
            out.append(f"{repo}: imagens atualizadas em {d}, DEPOIS do 1.0 → rever a janela de mapa (design em espera)")
        else:
            out.append(f"{repo}: última atualização das imagens em {d} (antes do 1.0)")
    return out


def run(cmd: list[str]) -> tuple[int, str]:
    p = subprocess.run(cmd, cwd=ROOT, capture_output=True, text=True)
    return p.returncode, (p.stdout + p.stderr).strip()


def load(path: Path):
    return json.loads(path.read_text(encoding="utf-8")) if path.exists() else None


def diff_areas(old: list[dict] | None, new: list[dict]) -> list[str]:
    if old is None:
        return ["areas.json não existia"]
    o, n = {a["id"]: a for a in old}, {a["id"]: a for a in new}
    out = [f"+ {n[i]['id']} ({n[i]['name']}, ato {n[i]['act']})" for i in sorted(n.keys() - o.keys())]
    out += [f"- {o[i]['id']} ({o[i]['name']}, ato {o[i]['act']})" for i in sorted(o.keys() - n.keys())]
    for i in sorted(o.keys() & n.keys()):
        ch = [f"{k}: {o[i][k]!r} → {n[i][k]!r}" for k in o[i] if o[i][k] != n[i].get(k)]
        if ch:
            out.append(f"~ {i} ({n[i]['name']}): " + "; ".join(ch))
    return out


def problems(validate_out: str) -> list[str]:
    return [l for l in validate_out.splitlines()
            if re.match(r"(error|warning) ", l) and not EXPECTED.search(l)]


GENERATED_AT = re.compile(r'("generatedAt"\s*:\s*")[^"]*(")')


def stamp_generated_at(path: Path, before: str, now: str | None = None) -> bool:
    """Atualiza generatedAt se a rota mudou (ignorando o próprio generatedAt)."""
    after = path.read_text(encoding="utf-8")
    if GENERATED_AT.sub(r"\1\2", before) == GENERATED_AT.sub(r"\1\2", after):
        return False
    now = now or datetime.now(timezone.utc).strftime("%Y-%m-%dT%H:%M:%SZ")
    path.write_text(GENERATED_AT.sub(lambda m: m.group(1) + now + m.group(2), after, count=1), encoding="utf-8")
    return True


GAME_VERSION = re.compile(r'("gameVersion"\s*:\s*")[^"]*(")')


def stamp_game_version(path: Path, version: str) -> bool:
    """Registra na rota a versão do jogo contra a qual ela foi validada."""
    if version == "?":
        return False
    before = path.read_text(encoding="utf-8")
    after = GAME_VERSION.sub(lambda m: m.group(1) + version + m.group(2), before, count=1)
    if after == before:
        return False
    path.write_text(after, encoding="utf-8")
    return True


def build_prompt(report: str) -> str:
    return f"""Você está no repositório poe2-overlay. Revise a rota dos guias com base neste relatório de atualização.

{report}

Regras (leia HANDOFF.md e pipeline/README.md antes):
- Edite só data/route.json e pipeline/state/facts/act-N.json. Não mexa em data/areas.json (já foi atualizado pelo script).
- Pesquise na web (poe2wiki, Maxroll, poe2db; ≥2 domínios por passo com URL) só o que mudou: áreas novas, removidas ou renomeadas, e o que o validador apontou. Reescreva com palavras próprias; não copie frases das fontes.
- Toda URL citada num passo precisa estar em pipeline/state/facts/act-N.json. Não mexa em gameVersion nem em generatedAt: o script cuida deles.
- Não troque a ordem nem reescreva o que não mudou. Mantenha os textos em português do Brasil e as marcações {{area:..}}, {{boss:..}} etc.
- Valide com `uv run --project pipeline poe2route validate` (online) até não haver erros; o aviso "sem tabela de recompensas na wiki" nos Atos 5–6 é esperado.
- NÃO faça commit nem push. Termine com um resumo curto do que mudou e do que não deu para confirmar."""


def main() -> int:
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument("--check-only", action="store_true", help="só atualiza areas.json, valida e relata; não mexe na rota")
    ap.add_argument("--no-claude", action="store_true", help="não chama o Claude Code, mesmo havendo mudanças")
    ap.add_argument("--model", help="modelo do Claude Code (padrão: o configurado)")
    args = ap.parse_args()

    if shutil.which("uv") is None:
        print("erro: uv não encontrado no PATH", file=sys.stderr)
        return 2
    route = load(DATA / "route.json")
    if route is None:
        print("erro: data/route.json não encontrado", file=sys.stderr)
        return 2
    old_areas = load(DATA / "areas.json")
    route_before = (DATA / "route.json").read_text(encoding="utf-8")

    print("1/3 Baixando os dados do jogo (RePoE)...")
    code, out = run(UV + ["areas"])
    print(out)
    if code != 0:
        return 2
    m = re.search(r"Versão do jogo: (\S+)", out)
    version = m.group(1) if m else "?"
    area_changes = diff_areas(old_areas, load(DATA / "areas.json"))

    print("2/3 Validando a rota online (wiki, Maxroll, poe2db)...")
    code, vout = run(UV + ["validate"])
    if code == 2:
        print(vout, file=sys.stderr)
        return 2
    probs = problems(vout)

    version_changed = version != route.get("gameVersion")
    # Só a versão do jogo mudar (patch sem áreas novas e sem erros) é aviso, não motivo para chamar o Claude.
    needs_review = bool(area_changes) or bool(probs) or code != 0
    lines = [f"# Relatório de atualização dos guias",
             f"- Versão do jogo (RePoE): {version}; na rota: {route.get('gameVersion')}"
             + (" → MUDOU" if version_changed else ""),
             f"- Mudanças em areas.json: {len(area_changes)}"]
    lines += [f"  {c}" for c in area_changes[:80]]
    lines += [f"- Validação online: {'erros' if code else 'sem erros'}; pontos a rever: {len(probs)}"]
    lines += [f"  {p}" for p in probs]
    lines += ["- Fontes de layouts (janela de mapa em espera):"] + [f"  {l}" for l in layout_report()]
    report = "\n".join(lines)
    out_dir = ROOT / "pipeline" / "out"
    out_dir.mkdir(parents=True, exist_ok=True)
    (out_dir / "update-report.md").write_text(report + "\n", encoding="utf-8")
    print("\n" + report + "\n(relatório em pipeline/out/update-report.md)")

    if not needs_review:
        if version_changed:
            print(f"\nA versão do jogo mudou para {version}, mas nenhuma área mudou e a validação está limpa.")
            if args.check_only:
                print("Rode sem --check-only para registrar a nova versão em data/route.json.")
            elif stamp_game_version(DATA / "route.json", version):
                stamp_generated_at(DATA / "route.json", route_before)
                print("Nova versão registrada em data/route.json. Falta só o commit e o push.")
        else:
            print("\nNada mudou: os guias estão em dia.")
        return 0
    if args.check_only or args.no_claude:
        print("\nHá o que revisar; rode sem --check-only/--no-claude para o Claude Code propor as edições.")
        return 1 if code else 0
    if shutil.which("claude") is None:
        print("\nerro: `claude` não encontrado no PATH; revise o relatório à mão.", file=sys.stderr)
        return 1 if code else 2

    print("3/3 Chamando o Claude Code para revisar a rota (pode levar vários minutos)...")
    env = {k: v for k, v in os.environ.items() if k != "ANTHROPIC_API_KEY"}  # usa o plano, nunca a API paga
    cmd = ["claude", "-p", build_prompt(report), "--allowedTools", CLAUDE_TOOLS,
           "--permission-mode", "acceptEdits"]
    if args.model:
        cmd += ["--model", args.model]
    subprocess.run(cmd, cwd=ROOT, env=env)

    print("\nRevalidando a rota...")
    code, vout = run(UV + ["validate"])
    print(vout or "sem mensagens")
    # Com erros, a rota ainda não vale para a versão nova.
    if code == 0 and stamp_game_version(DATA / "route.json", version):
        print(f"gameVersion atualizado para {version} em data/route.json.")
    if stamp_generated_at(DATA / "route.json", route_before):
        print("generatedAt atualizado em data/route.json.")
    print("\nMudanças (nada foi commitado):")
    print(run(["git", "diff", "--stat", "--", "data", "pipeline/state"])[1] or "nenhuma")
    print("Revise com `git diff` e, se estiver certo, faça commit e push.")
    return 1 if code else 0


if __name__ == "__main__":
    sys.exit(main())
