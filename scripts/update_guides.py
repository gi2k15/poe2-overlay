#!/usr/bin/env python3
"""Atualiza os guias: confere a data de edição das páginas citadas, baixa os dados do jogo, valida
a rota online e, se algo mudou (inclusive uma dessas páginas), pede ao Claude Code (local, plano
Pro, sem API paga) para revisar data/route.json. Quando a rota termina válida (menos com
--check-only), registra as datas lidas no começo em pipeline/state/sources-seen.json.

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

from poe2route.areas import diff_areas
from poe2route.validate import EXPECTED_WARNING

ROOT = Path(__file__).resolve().parent.parent
DATA = ROOT / "data"
UV = ["uv", "run", "--project", str(ROOT / "pipeline"), "poe2route"]
CLAUDE_TOOLS = ",".join([
    "Read", "Edit", "Write", "Grep", "Glob", "WebFetch", "WebSearch",
    "Bash(uv run --project pipeline poe2route:*)", "Bash(uv run --project pipeline pytest:*)",
    "Bash(git diff:*)", "Bash(git status:*)",
])


# Fontes dos layouts de zona: id em route.json → branch com as imagens (None = o padrão do repositório).
LAYOUT_SOURCES: dict[str, str | None] = {"pol2": None, "exile-ui": "layouts_2"}


def last_image_commit(repo: str, path: str, ref: str | None, get=None) -> tuple[str, str] | None:
    """(sha, data AAAA-MM-DD) do último commit que mexeu em `path` a partir de `ref`, ou None se falhar."""
    url = f"https://api.github.com/repos/{repo}/commits?per_page=1&path={path.replace(' ', '%20')}"
    if ref:
        url += f"&sha={ref}"
    try:
        if get is None:
            req = urllib.request.Request(url, headers={"User-Agent": "poe2-overlay-update-guides"})
            with urllib.request.urlopen(req, timeout=20) as r:
                data = json.load(r)
        else:
            data = get(url)
        return data[0]["sha"], data[0]["commit"]["committer"]["date"][:10]
    except Exception:
        return None


def layout_report(layouts: dict | None, get=None) -> list[str]:
    """Avisa se alguma fonte tem imagens mais novas que o commit fixado na rota."""
    if layouts is None:
        return ["a rota não tem layouts"]
    out = []
    for name, source in layouts["sources"].items():
        repo, path, commit = source["repo"], source["basePath"], source["commit"]
        head = last_image_commit(repo, path, LAYOUT_SOURCES.get(name), get)
        pinned = last_image_commit(repo, path, commit, get)
        if head is None or pinned is None:
            out.append(f"{repo}: não deu para consultar")
        elif head[0] == pinned[0]:
            out.append(f"{repo}: sem imagens novas")
        else:
            out.append(f"{repo}: imagens mais novas ({head[1]}) que o commit fixo {commit[:7]}")
    return out


def run(cmd: list[str]) -> tuple[int, str]:
    p = subprocess.run(cmd, cwd=ROOT, capture_output=True, text=True)
    return p.returncode, (p.stdout + p.stderr).strip()


def source_report(code: int, out: str) -> tuple[list[str], list[str]]:
    """Separa a saída de `poe2route sources` em fontes mudadas e consultas que falharam."""
    changed = [l for l in out.splitlines() if l.startswith("mudou ")]
    failed = [l.removeprefix("falha ") for l in out.splitlines() if l.startswith("falha ")]
    if code != 0 and not failed:
        failed = [out or f"código {code}"]
    return changed, [f"não deu para consultar {f}" for f in failed]


PENDING = "As fontes mudadas continuam pendentes de revisão (não foram registradas como vistas)."


def mark_sources_seen(dates: Path) -> None:
    """Registra como revisadas as datas lidas antes da revisão."""
    code, out = run(UV + ["sources", "--mark-seen", "--from", str(dates)])
    if code == 0:
        print("Fontes registradas como revisadas em pipeline/state/sources-seen.json.")
    else:
        print(f"aviso: registro das fontes incompleto:\n{out}", file=sys.stderr)


def load(path: Path):
    return json.loads(path.read_text(encoding="utf-8")) if path.exists() else None


def problems(validate_out: str) -> list[str]:
    return [l for l in validate_out.splitlines()
            if re.match(r"(error|warning) ", l) and not EXPECTED_WARNING.search(l)]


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
- Edite só data/route.json e pipeline/state/facts/act-N.json. Não mexa em data/areas.json (já foi atualizado pelo script) nem em pipeline/state/sources-seen.json (o script cuida dele).
- Não mexa em "layouts".
- Nas páginas listadas em "Fontes mudadas", reveja só os passos que as citam.
- Pesquise na web (poe2wiki, Maxroll, poe2db; ≥2 domínios por passo com URL) só o que mudou: áreas novas, removidas ou renomeadas, páginas em "Fontes mudadas" e o que o validador apontou. Reescreva com palavras próprias; não copie frases das fontes.
- Passos com "optional": true já aparecem com "(OPCIONAL)" na tela: não escreva neles "opcional", "se quiser" nem parecido.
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

    out_dir = ROOT / "pipeline" / "out"
    out_dir.mkdir(parents=True, exist_ok=True)
    # Datas lidas antes de tudo: uma edição feita durante a revisão aparece na próxima conferência.
    sources_now = out_dir / "sources-now.json"
    sources_now.unlink(missing_ok=True)  # nunca registrar datas de uma execução anterior
    print("Conferindo as datas das páginas citadas (wiki e Maxroll)...")
    changed, failed = source_report(*run(UV + ["sources", "--out", str(sources_now)]))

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
    needs_review = bool(area_changes) or bool(probs) or bool(changed) or code != 0
    lines = [f"# Relatório de atualização dos guias",
             f"- Versão do jogo (RePoE): {version}; na rota: {route.get('gameVersion')}"
             + (" → MUDOU" if version_changed else ""),
             f"- Mudanças em areas.json: {len(area_changes)}"]
    lines += [f"  {c}" for c in area_changes[:80]]
    lines += [f"- Validação online: {'erros' if code else 'sem erros'}; pontos a rever: {len(probs)}"]
    lines += [f"  {p}" for p in probs]
    count = str(len(changed))
    if failed:
        count = f"{count} (consulta incompleta)" if changed else "não deu para consultar tudo"
    lines += [f"- Fontes mudadas desde a última revisão: {count}"]
    lines += [f"  {l}" for l in changed + failed]
    lines += ["- Fontes de layouts (janela de mapa):"] + [f"  {l}" for l in layout_report(route.get("layouts"))]
    report = "\n".join(lines)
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
        elif not failed:
            print("\nNada mudou: os guias estão em dia.")
        if failed:
            print("\nNão deu para consultar as fontes: não dá para dizer se as páginas citadas mudaram.")
        if not args.check_only:
            mark_sources_seen(sources_now)
        return 0
    if args.check_only or args.no_claude:
        print("\nHá o que revisar; rode sem --check-only/--no-claude para o Claude Code propor as edições.")
        if args.no_claude and not args.check_only and code == 0:
            mark_sources_seen(sources_now)
        return 1 if code else 0
    if shutil.which("claude") is None:
        print("\nerro: `claude` não encontrado no PATH; revise o relatório à mão.", file=sys.stderr)
        if changed:
            print(PENDING, file=sys.stderr)
        elif code == 0:
            mark_sources_seen(sources_now)
        return 1 if code else 2

    print("3/3 Chamando o Claude Code para revisar a rota (pode levar vários minutos)...")
    env = {k: v for k, v in os.environ.items() if k != "ANTHROPIC_API_KEY"}  # usa o plano, nunca a API paga
    cmd = ["claude", "-p", build_prompt(report), "--allowedTools", CLAUDE_TOOLS,
           "--permission-mode", "acceptEdits"]
    if args.model:
        cmd += ["--model", args.model]
    claude_code = subprocess.run(cmd, cwd=ROOT, env=env).returncode

    print("\nRevalidando a rota...")
    code, vout = run(UV + ["validate"])
    print(vout or "sem mensagens")
    # Com erros, a rota ainda não vale para a versão nova.
    if code == 0 and stamp_game_version(DATA / "route.json", version):
        print(f"gameVersion atualizado para {version} em data/route.json.")
    if stamp_generated_at(DATA / "route.json", route_before):
        print("generatedAt atualizado em data/route.json.")
    if claude_code != 0 and changed:
        print(f"erro: o Claude Code saiu com código {claude_code}.\n{PENDING}", file=sys.stderr)
    elif code == 0:
        mark_sources_seen(sources_now)
    print("\nMudanças (nada foi commitado):")
    print(run(["git", "diff", "--stat", "--", "data", "pipeline/state"])[1] or "nenhuma")
    print("Revise com `git diff` e, se estiver certo, faça commit e push.")
    return 1 if code else 0


if __name__ == "__main__":
    sys.exit(main())
