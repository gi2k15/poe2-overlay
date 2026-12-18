"""Resolução de fontes e montagem incremental da rota."""
from __future__ import annotations

import copy
import re

from .areas import AreaGroup
from .research import Fact
from .writer import WriterError

_FACT_ID = re.compile(r"F\d+-\d+$")


def resolve_sources(draft: dict, facts: list[Fact], registry) -> dict:
    by_id = {f.id: f for f in facts}

    def resolve(items: list[str]) -> list[str]:
        out: list[str] = []
        for s in items:
            if _FACT_ID.match(s):
                if s not in by_id:
                    raise WriterError(f"id de fato inexistente: {s}")
                new = by_id[s].urls
            else:
                new = [s]
            out += [u for u in new if u not in out]
        return out

    res = copy.deepcopy(draft)
    for z in res["zones"]:
        for item in [*z.get("steps", []), *z.get("tips", [])]:
            item["sources"] = resolve(item["sources"])
    return res


def add_alt_ids(zones: list[dict], groups: list[AreaGroup]) -> list[dict]:
    canon: dict[str, AreaGroup] = {m: g for g in groups if len(g.members) > 1 for m in g.members}
    out = []
    for z in zones:
        z = dict(z)
        g = canon.get(z["areaId"])
        if g is not None:
            z["areaId"] = g.canonical
            z["altAreaIds"] = [m for m in g.members if m != g.canonical]
        out.append(z)
    return out


def assemble_route(
    previous: dict | None,
    new_acts: dict[int, dict],
    registry,
    game_version: str,
    generated_at: str,
) -> dict:
    if previous is not None and previous.get("generatedAt") == "exemplo-manual":
        previous = None
    acts: dict[int, dict] = {}
    excluded: list[dict] = []
    if previous:
        for a in previous.get("acts", []):
            acts[a["act"]] = a
        excluded = [e for e in previous.get("excluded", []) if e["act"] in acts and e["act"] not in new_acts]
    for n, a in new_acts.items():
        acts[n] = {"act": n, "zones": a["zones"]}
        excluded += [{"act": n, **e} for e in a.get("excluded", [])]

    ordered = [acts[n] for n in sorted(acts)]
    cited: set[str] = set()
    has_url = False
    for a in ordered:
        for z in a["zones"]:
            for item in [*z.get("steps", []), *z.get("tips", [])]:
                for s in item["sources"]:
                    if s in registry:
                        cited.add(s)
                    elif s.startswith(("http://", "https://")):
                        has_url = True
    if has_url:
        cited.add("web")
    route = {
        "gameVersion": game_version,
        "generatedAt": generated_at,
        "sources": [
            {"id": s.id, "name": s.name, "url": s.url, "license": s.license}
            for s in registry.values() if s.id in cited
        ],
        "acts": ordered,
    }
    if excluded:
        route["excluded"] = sorted(excluded, key=lambda e: (e["act"], e["areaId"]))
    return route
