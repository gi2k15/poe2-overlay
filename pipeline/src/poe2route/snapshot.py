"""Pacote de fontes por ato e hashes por parte."""
import hashlib
import json
import re
from dataclasses import dataclass, field

from .areas import included, natural_key
from .fetch import Fetcher
from .htmltext import html_to_text
from .rewards import Reward, parse_rewards
from .sources import Source
from .wiki import fetch_wikitext, quest_section, rewards_section, strip_wikitext

DOMISTAE_URL = (
    "https://raw.githubusercontent.com/domistae/poe2-leveling/main/poe2_act{n}_guide.html"
)
ACTS = range(1, 7)
_FIELDS = ("id", "name", "area_level", "is_town", "has_waypoint", "parent_town", "connections")


@dataclass
class ActBundle:
    act: int
    parts: dict[str, str] = field(default_factory=dict)
    rewards: list[Reward] | None = None
    corpus: dict[str, str] = field(default_factory=dict)


def normalize(text: str) -> str:
    return re.sub(r"\s+", " ", text).strip()


def repoe_part(world: dict, act: int) -> str:
    rows = [r for r in world.values() if included(r) and r["act"] == act]
    rows.sort(key=lambda r: natural_key(r["id"]))
    data = [{k: r.get(k) for k in _FIELDS} for r in rows]
    return json.dumps(data, sort_keys=True, separators=(",", ":"), ensure_ascii=False)


def collect_bundles(
    fetcher: Fetcher, sources: dict[str, Source], world: dict
) -> dict[int, ActBundle]:
    quest_page = fetch_wikitext(fetcher, "Quest")
    rewards_page = fetch_wikitext(fetcher, "List of quest rewards")
    domistae_acts = set(sources["domistae"].acts) if "domistae" in sources else set()
    bundles: dict[int, ActBundle] = {}
    for n in ACTS:
        b = ActBundle(act=n)
        b.parts["repoe"] = repoe_part(world, n)
        b.parts["wiki_act"] = normalize(fetch_wikitext(fetcher, f"Act {n}"))
        q = quest_section(quest_page, n)
        if q is not None:
            b.parts["wiki_quests"] = normalize(q)
        r = rewards_section(rewards_page, n)
        if r is not None:
            b.parts["wiki_rewards"] = normalize(r)
            b.rewards = parse_rewards(r, n)
        if n in domistae_acts:
            b.parts["domistae"] = html_to_text(fetcher.get_text(DOMISTAE_URL.format(n=n)))
        for key, part in b.parts.items():
            if key == "domistae":
                b.corpus[key] = part
            elif key != "repoe":
                b.corpus[key] = strip_wikitext(part)
        bundles[n] = b
    return bundles


def part_hashes(bundle: ActBundle) -> dict[str, str]:
    return {k: hashlib.sha256(v.encode("utf-8")).hexdigest() for k, v in bundle.parts.items()}
