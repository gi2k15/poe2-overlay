"""Leituras compartilhadas pelos comandos que consultam a rede."""
from __future__ import annotations

import json
from pathlib import Path

from . import paths
from .areas import build_areas, coverage_groups
from .fetch import Fetcher
from .snapshot import collect_bundles
from .sources import load_sources
from .validate import Issue, validate_route


def load_facts(root, acts) -> dict[int, list[dict]]:
    out: dict[int, list[dict]] = {}
    for n in acts:
        p = paths.state_dir(root) / "facts" / f"act-{n}.json"
        if p.exists():
            out[n] = json.loads(p.read_text(encoding="utf-8"))
    return out


def validate_online(root: Path, fetcher: Fetcher, route: dict, world: dict) -> list[Issue]:
    """Valida a rota contra o RePoE já baixado e a wiki; levanta FetchError se a coleta falhar."""
    sources = load_sources(root / "pipeline" / "sources.yaml")
    bundles = collect_bundles(fetcher, sources, world)
    return validate_route(
        route,
        build_areas(world),
        coverage_groups(world),
        {n: b.rewards for n, b in bundles.items()},
        load_facts(root, range(1, 7)),
        sources,
        {n: b.corpus for n, b in bundles.items()},
    )
