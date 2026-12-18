"""areas.json e grupos de cobertura a partir do world_areas do RePoE."""
import re
from dataclasses import dataclass

REPOE_INDEX_URL = "https://repoe-fork.github.io/poe2/"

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
