"""CLI: poe2route areas | validate | sources | check.

Códigos de saída: 0 sucesso; 1 erros de validação (ou rota ausente); 2 falha de coleta
ou argumentos inválidos.
"""
from __future__ import annotations

import argparse
import json
import subprocess
import sys
from collections import Counter
from pathlib import Path

from . import paths
from .areas import WORLD_URL, areas_command
from .check import CheckState, all_clear, merge_state, needs_notice, run_checks
from .config import load_config
from .fetch import FetchError, Fetcher
from .issue import render_body, sync
from .layouts import layout_tree_issues
from .online import load_facts, validate_online
from .source_dates import (
    SeenError,
    changed_sources,
    fetch_source_dates,
    load_seen,
    mark_seen,
    watched_urls,
    write_dates,
)
from .sources import load_sources
from .validate import has_errors, validate_route

SAMPLE = "exemplo-manual"


def _fetcher(root, cfg) -> Fetcher:
    return Fetcher(paths.cache_dir(root) / "http", cfg.user_agent)


def _build_fetcher(root, cfg) -> Fetcher:
    """Os testes substituem esta função por um Fetcher com MockTransport."""
    return _fetcher(root, cfg)


def _gh(args: list[str]) -> str:
    """Os testes substituem esta função; o stderr do gh segue direto para o log."""
    return subprocess.run(["gh", *args], check=True, stdout=subprocess.PIPE, encoding="utf-8").stdout


def _areas(args) -> int:
    root = paths.repo_root()
    cfg = load_config(root / "pipeline" / "config.yaml")
    try:
        version, rows = areas_command(
            _build_fetcher(root, cfg), paths.data_dir(root) / "areas.json", args.dry_run
        )
    except FetchError as e:
        print(f"erro de coleta: {e}", file=sys.stderr)
        return 2
    print(f"Versão do jogo: {version}")
    for act, n in sorted(Counter(r["act"] for r in rows).items()):
        print(f"Ato {act}: {n} áreas")
    print("Dry-run: nada foi gravado." if args.dry_run else "data/areas.json gravado.")
    return 0


def _validate(args, acts: set[int]) -> int:
    root = paths.repo_root()
    cfg = load_config(root / "pipeline" / "config.yaml")
    route_path = paths.data_dir(root) / "route.json"
    if not route_path.exists():
        print(f"erro: {route_path} não encontrado", file=sys.stderr)
        return 1
    route = json.loads(route_path.read_text(encoding="utf-8"))
    if route.get("generatedAt") == SAMPLE:
        print("rota de exemplo; nada a validar")
        return 0
    if acts:
        route = {
            **route,
            "acts": [a for a in route["acts"] if a["act"] in acts],
            "excluded": [e for e in route.get("excluded", []) if e["act"] in acts],
        }
        if not route["excluded"]:
            del route["excluded"]
    if args.offline:
        sources = load_sources(root / "pipeline" / "sources.yaml")
        rows = json.loads((paths.data_dir(root) / "areas.json").read_text(encoding="utf-8"))
        print("aviso: --offline; cobertura, recompensas e cópia literal não verificadas", file=sys.stderr)
        rewards: dict = {n: None for n in range(1, 7)}
        issues = validate_route(route, rows, None, rewards, load_facts(root, range(1, 7)), sources, None)
    else:
        fetcher = _build_fetcher(root, cfg)
        try:
            issues = validate_online(root, fetcher, route, fetcher.get_json(WORLD_URL))
        except FetchError as e:
            print(f"erro de coleta: {e}", file=sys.stderr)
            return 2
        # fora do try: falha do GitHub é aviso, não erro de coleta
        # com erro de schema, layouts pode estar incompleto
        if not any(i.message.startswith("schema: ") for i in issues):
            issues += layout_tree_issues(fetcher, route)
    for i in issues:
        print(f"{i.level} [{i.where}] {i.message}")
    return 1 if has_errors(issues) else 0


def _sources(args) -> int:
    root = paths.repo_root()
    cfg = load_config(root / "pipeline" / "config.yaml")
    route_path = paths.data_dir(root) / "route.json"
    if not route_path.exists():
        print(f"erro: {route_path} não encontrado", file=sys.stderr)
        return 1
    if args.from_file and not args.from_file.is_file():
        print(f"erro: {args.from_file} não encontrado", file=sys.stderr)
        return 2
    seen_path = paths.state_dir(root) / "sources-seen.json"
    try:
        seen = load_seen(seen_path)
        snapshot = load_seen(args.from_file) if args.from_file else {}
    except SeenError as e:
        print(f"erro: {e}", file=sys.stderr)
        return 2
    route = json.loads(route_path.read_text(encoding="utf-8"))
    urls = watched_urls(route, load_facts(root, range(1, 7)))
    # com --from, vale a data lida antes da revisão; só se consulta o que nunca foi lido, para
    # não marcar como vista uma edição que ninguém revisou
    skip = {*snapshot, *seen} if args.from_file else set()
    result = fetch_source_dates(_build_fetcher(root, cfg), [u for u in urls if u not in skip])
    dates = {**result.dates, **{u: snapshot[u] for u in urls if u in snapshot}}
    for c in changed_sources(seen, dates):
        print(f"mudou {c.url}: {c.before or 'nunca revisada'} → {c.after}")
    for domain, message in sorted(result.failures.items()):
        print(f"falha {domain}: {message}")
    if args.out:
        write_dates(args.out, dates)
    if args.mark_seen:
        mark_seen(seen_path, urls, dates)
    return 2 if result.failures else 0


def _check(args) -> int:
    root = paths.repo_root()
    cfg = load_config(root / "pipeline" / "config.yaml")
    prev = None
    if args.state.exists():
        prev = CheckState.from_json(args.state.read_text(encoding="utf-8", errors="replace"))
        if prev is None:
            print(f"aviso: estado anterior inválido em {args.state}; recomeçando", file=sys.stderr)
    state = merge_state(prev, run_checks(root, _build_fetcher(root, cfg)))
    args.state.parent.mkdir(parents=True, exist_ok=True)
    args.state.write_text(state.to_json(), encoding="utf-8")
    if needs_notice(state):
        print(render_body(state))
    elif all_clear(state):
        print("Guias em dia: nada a revisar.")
    for name, count in sorted(state.failures.items()):
        print(f"falha {name} ({count}x seguidas): {state.errors[name]}")
    if args.issue:
        print(f"issue: {sync(state, args.assignee, _gh)}")
    return 0


def main(argv: list[str] | None = None) -> int:
    ap = argparse.ArgumentParser(prog="poe2route", description="Utilitários determinísticos da rota do PoE2")
    sub = ap.add_subparsers(dest="cmd", required=True)
    a = sub.add_parser("areas", help="baixa o RePoE e grava data/areas.json")
    a.add_argument("--dry-run", action="store_true", help="não grava nada")
    v = sub.add_parser("validate", help="valida data/route.json")
    v.add_argument("--offline", action="store_true", help="usa só data/areas.json")
    v.add_argument("--acts", help="atos separados por vírgula, ex.: 1,2")
    s = sub.add_parser("sources", help="confere as datas de edição das páginas citadas pela rota")
    s.add_argument("--out", type=Path, help="grava as datas lidas neste arquivo")
    s.add_argument("--mark-seen", action="store_true", help="registra as datas como revisadas")
    s.add_argument("--from", dest="from_file", type=Path, help="com --mark-seen, usa as datas gravadas por --out")
    c = sub.add_parser("check", help="confere as fontes dos guias e, com --issue, avisa o autor")
    c.add_argument("--state", type=Path, required=True, help="estado entre execuções (lido e regravado)")
    c.add_argument("--issue", action="store_true", help="sincroniza a issue de aviso no GitHub")
    c.add_argument("--assignee", help="login que recebe a issue")
    args = ap.parse_args(argv)
    if args.cmd == "check":
        if args.issue and not args.assignee:
            ap.error("--issue exige --assignee")
        return _check(args)
    if args.cmd == "areas":
        return _areas(args)
    if args.cmd == "sources":
        if args.from_file and not args.mark_seen:
            ap.error("--from só vale junto com --mark-seen")
        return _sources(args)
    try:
        acts = {int(x) for x in args.acts.split(",") if x.strip()} if args.acts else set()
    except ValueError:
        ap.error(f"--acts inválido: {args.acts!r}; use inteiros separados por vírgula, ex.: 1,2")
    return _validate(args, acts)
