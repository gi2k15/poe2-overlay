"""CLI: poe2route areas | validate.

Códigos de saída: 0 sucesso; 1 erros de validação (ou rota ausente); 2 falha de coleta
ou argumentos inválidos.
"""
from __future__ import annotations

import argparse
import json
import sys
from collections import Counter

from . import paths
from .areas import WORLD_URL, areas_command, build_areas, coverage_groups
from .config import load_config
from .fetch import FetchError, Fetcher
from .snapshot import collect_bundles
from .sources import load_sources
from .validate import has_errors, validate_route

SAMPLE = "exemplo-manual"


def _fetcher(root, cfg) -> Fetcher:
    return Fetcher(paths.cache_dir(root) / "http", cfg.user_agent)


def _build_fetcher(root, cfg) -> Fetcher:
    """Os testes substituem esta função por um Fetcher com MockTransport."""
    return _fetcher(root, cfg)


def load_facts(root, acts) -> dict[int, list[dict]]:
    out: dict[int, list[dict]] = {}
    for n in acts:
        p = paths.state_dir(root) / "facts" / f"act-{n}.json"
        if p.exists():
            out[n] = json.loads(p.read_text(encoding="utf-8"))
    return out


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
    sources = load_sources(root / "pipeline" / "sources.yaml")
    groups = None
    rewards: dict = {n: None for n in range(1, 7)}
    corpus = None
    if args.offline:
        rows = json.loads((paths.data_dir(root) / "areas.json").read_text(encoding="utf-8"))
        print("aviso: --offline; cobertura, recompensas e cópia literal não verificadas", file=sys.stderr)
    else:
        fetcher = _build_fetcher(root, cfg)
        try:
            world = fetcher.get_json(WORLD_URL)
            bundles = collect_bundles(fetcher, sources, world)
        except FetchError as e:
            print(f"erro de coleta: {e}", file=sys.stderr)
            return 2
        rows = build_areas(world)
        groups = coverage_groups(world)
        rewards = {n: b.rewards for n, b in bundles.items()}
        corpus = {n: b.corpus for n, b in bundles.items()}
    facts = load_facts(root, range(1, 7))
    issues = validate_route(route, rows, groups, rewards, facts, sources, corpus)
    for i in issues:
        print(f"{i.level} [{i.where}] {i.message}")
    return 1 if has_errors(issues) else 0


def main(argv: list[str] | None = None) -> int:
    ap = argparse.ArgumentParser(prog="poe2route", description="Utilitários determinísticos da rota do PoE2")
    sub = ap.add_subparsers(dest="cmd", required=True)
    a = sub.add_parser("areas", help="baixa o RePoE e grava data/areas.json")
    a.add_argument("--dry-run", action="store_true", help="não grava nada")
    v = sub.add_parser("validate", help="valida data/route.json")
    v.add_argument("--offline", action="store_true", help="usa só data/areas.json")
    v.add_argument("--acts", help="atos separados por vírgula, ex.: 1,2")
    args = ap.parse_args(argv)
    if args.cmd == "areas":
        return _areas(args)
    try:
        acts = {int(x) for x in args.acts.split(",") if x.strip()} if args.acts else set()
    except ValueError:
        ap.error(f"--acts inválido: {args.acts!r}; use inteiros separados por vírgula, ex.: 1,2")
    return _validate(args, acts)
