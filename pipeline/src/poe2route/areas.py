"""areas.json e grupos de cobertura a partir do world_areas do RePoE."""
import json
import re
from dataclasses import dataclass
from pathlib import Path

from .fetch import FetchError, Fetcher

REPOE_INDEX_URL = "https://repoe-fork.github.io/poe2/"
WORLD_URL = "https://repoe-fork.github.io/poe2/world_areas.json"

_TITLE_RE = re.compile(r"<title>RePoE - PoE2 version ([^<]+?)</title>")


def game_version(index_html: str) -> str:
    m = _TITLE_RE.search(index_html)
    if not m:
        raise ValueError("versão do jogo não encontrada no índice do RePoE")
    return m.group(1)


def included(row: dict) -> bool:
    act = row["act"]
    if not 1 <= act <= 6:
        return False
    name = row.get("name") or ""
    if not name or name.startswith("[DNT"):
        return False
    id_ = row["id"]
    if id_.endswith("_WorldMap") or id_.startswith("Hideout") or id_.startswith("MapHideout"):
        return False
    return re.match(rf"G{act}_", id_) is not None or row.get("parent_town") == f"G{act}_town"


def natural_key(id: str) -> list[tuple[int, int | str]]:
    return [(0, int(p)) if p.isdigit() else (1, p) for p in re.findall(r"\d+|\D+", id)]


def build_areas(world: dict[str, dict]) -> list[dict]:
    rows = [r for r in world.values() if included(r)]
    rows.sort(key=lambda r: (r["act"], natural_key(r["id"])))
    return [
        {"id": r["id"], "name": r["name"], "act": r["act"], "level": r["area_level"],
         "isTown": r["is_town"], "hasWaypoint": r["has_waypoint"]}
        for r in rows
    ]


@dataclass
class AreaGroup:
    act: int
    name: str
    canonical: str
    members: list[str]


def coverage_groups(world: dict) -> dict[int, list[AreaGroup]]:
    buckets: dict[tuple[int, str, int], list[dict]] = {}
    for r in world.values():
        if not included(r) or r["is_town"] or not re.match(r"(G[1-6]_|Conquerors_)", r["id"]):
            continue
        buckets.setdefault((r["act"], r["name"], r["area_level"]), []).append(r)
    out: dict[int, list[AreaGroup]] = {}
    for (act, name, _lvl), rows in buckets.items():
        wp = [r["id"] for r in rows if r["has_waypoint"]]
        pool = wp if len(wp) == 1 else [r["id"] for r in rows]
        canonical = min(pool, key=lambda i: (len(i), i))
        others = sorted((r["id"] for r in rows if r["id"] != canonical), key=natural_key)
        out.setdefault(act, []).append(AreaGroup(act, name, canonical, [canonical, *others]))
    for groups in out.values():
        groups.sort(key=lambda g: natural_key(g.canonical))
    return out


def dump_json(data) -> str:
    return json.dumps(data, indent=2, ensure_ascii=False) + "\n"


def diff_areas(old: list[dict] | None, new: list[dict]) -> list[str]:
    """Diferenças legíveis entre duas versões do areas.json."""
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


def areas_command(fetcher: Fetcher, areas_path: Path, dry_run: bool) -> tuple[str, list[dict]]:
    """Baixa o RePoE, grava areas.json (salvo em dry-run) e devolve (versão, linhas)."""
    world = fetcher.get_json(WORLD_URL)
    try:
        version = game_version(fetcher.get_text(REPOE_INDEX_URL))
    except ValueError as e:
        raise FetchError(f"índice do RePoE inesperado: {e}") from e
    rows = build_areas(world)
    if not dry_run:
        areas_path.parent.mkdir(parents=True, exist_ok=True)
        areas_path.write_text(dump_json(rows), encoding="utf-8")
    return version, rows
