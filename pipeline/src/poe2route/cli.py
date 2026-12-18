"""CLI: poe2route run | validate.

Códigos de saída de `run`: 0 sucesso; 1 erros de validação; 2 falha de coleta;
3 houve atos com falha e nada mudou (sem PR), para o job ficar vermelho.
"""
from __future__ import annotations

import argparse
import json
import os
import sys
from datetime import UTC, datetime

from . import paths
from .areas import build_areas, coverage_groups
from .config import load_config
from .fetch import FetchError, Fetcher
from .llm import AnthropicClient
from .pipeline import SAMPLE, WORLD_URL, load_facts, run_pipeline
from .rewards import parse_rewards
from .sources import load_sources
from .validate import has_errors, validate_route
from .wiki import WIKI_API, rewards_section


def _fetcher(root, cfg) -> Fetcher:
    return Fetcher(paths.cache_dir(root) / "http", cfg.user_agent)


def _build_deps(root, cfg, dry_run: bool):
    """Fetcher e cliente do Claude; os testes substituem esta função."""
    client = None if dry_run else AnthropicClient(cfg.refusal_fallback)
    return _fetcher(root, cfg), client


def _run(args, acts: set[int]) -> int:
    root = paths.repo_root()
    cfg = load_config(root / "pipeline" / "config.yaml")
    fetcher, client = _build_deps(root, cfg, args.dry_run)
    now = datetime.now(UTC).isoformat(timespec="seconds").replace("+00:00", "Z")
    try:
        res = run_pipeline(root, cfg, fetcher, client, acts, args.force, args.dry_run, now)
    except FetchError as e:
        print(f"erro de coleta: {e}", file=sys.stderr)
        return 2
    if args.dry_run:
        print("Atos a regenerar: " + (", ".join(map(str, res.summary.regenerated)) or "nenhum"))
        print("Dry-run: nada foi gravado.")
        return 0
    print((paths.out_dir(root) / "pr-body.md").read_text(encoding="utf-8"))
    for e in res.errors:
        print(f"erro [{e.where}] {e.message}", file=sys.stderr)
    gh = os.environ.get("GITHUB_OUTPUT")
    if gh:
        with open(gh, "a", encoding="utf-8") as f:
            f.write(f"changed={str(res.changed).lower()}\nlarge={str(res.large).lower()}\n")
    if res.errors:
        return 1
    if res.summary.failed and not res.changed:
        atos = ", ".join(str(a) for a in sorted(res.summary.failed))
        print(f"falha em {len(res.summary.failed)} ato(s) ({atos}) e nenhuma mudança gerada; veja pipeline/out/pr-body.md",
              file=sys.stderr)
        return 3
    return 0


def _cached_json(fetcher: Fetcher, url: str, params: dict | None = None):
    text = fetcher.cached_text(url, params)
    return json.loads(text) if text else None


def _validate(args) -> int:
    root = paths.repo_root()
    cfg = load_config(root / "pipeline" / "config.yaml")
    fetcher = _fetcher(root, cfg)
    route_path = paths.data_dir(root) / "route.json"
    if not route_path.exists():
        print(f"erro: {route_path} não encontrado; rode `poe2route run` primeiro", file=sys.stderr)
        return 1
    route = json.loads(route_path.read_text(encoding="utf-8"))
    if route.get("generatedAt") == SAMPLE:
        print("rota de exemplo; nada a validar")
        return 0
    sources = load_sources(root / "pipeline" / "sources.yaml")
    world = _cached_json(fetcher, WORLD_URL)
    groups = coverage_groups(world) if world else None
    rewards: dict = {n: None for n in range(1, 7)}
    if args.offline or not world:
        if not world:
            print("aviso: sem cache da coleta; usando data/areas.json", file=sys.stderr)
        rows = json.loads((paths.data_dir(root) / "areas.json").read_text(encoding="utf-8"))
    else:
        rows = build_areas(world)
        page = _cached_json(fetcher, WIKI_API, {
            "action": "parse", "page": "List of quest rewards", "prop": "wikitext", "format": "json",
        })
        if page:
            text = page["parse"]["wikitext"]["*"]
            for n in range(1, 7):
                sec = rewards_section(text, n)
                rewards[n] = parse_rewards(sec, n) if sec is not None else None
    facts = load_facts(root, range(1, 7))
    issues = validate_route(route, rows, groups, rewards, facts, sources, None)
    for i in issues:
        print(f"{i.level} [{i.where}] {i.message}")
    return 1 if has_errors(issues) else 0


def main(argv: list[str] | None = None) -> int:
    ap = argparse.ArgumentParser(prog="poe2route", description="Pipeline da rota de campanha do PoE2")
    sub = ap.add_subparsers(dest="cmd", required=True)
    r = sub.add_parser("run", help="gera ou atualiza a rota")
    r.add_argument("--acts", help="atos separados por vírgula, ex.: 1,3")
    r.add_argument("--force", action="store_true", help="regenera todos os atos")
    r.add_argument("--dry-run", action="store_true", help="só lista os atos a regenerar")
    v = sub.add_parser("validate", help="valida data/route.json")
    v.add_argument("--offline", action="store_true", help="usa data/areas.json em vez do cache")
    args = ap.parse_args(argv)
    if args.cmd == "validate":
        return _validate(args)
    try:
        acts = {int(x) for x in args.acts.split(",") if x.strip()} if args.acts else set()
    except ValueError:
        ap.error(f"--acts inválido: {args.acts!r}; use inteiros separados por vírgula, ex.: 1,3")
    return _run(args, acts)
