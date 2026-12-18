import json
from collections import Counter
from pathlib import Path

import httpx

from poe2route.fetch import Fetcher
from poe2route.snapshot import ActBundle, collect_bundles, normalize, part_hashes, repoe_part
from poe2route.sources import Source

FIX = Path(__file__).parent / "fixtures"
W = json.loads((FIX / "world_areas.min.json").read_text(encoding="utf-8"))


def _fetcher(tmp_path, calls):
    quest = (FIX / "wiki_quest.txt").read_text(encoding="utf-8")
    rewards = (FIX / "wiki_rewards.txt").read_text(encoding="utf-8")
    dom = (FIX / "domistae_act.html").read_text(encoding="utf-8")

    def handler(req: httpx.Request) -> httpx.Response:
        if "raw.githubusercontent.com" in str(req.url):
            calls["dom:" + req.url.path] += 1
            return httpx.Response(200, text=dom)
        page = req.url.params["page"]
        calls[page] += 1
        text = {"Quest": quest, "List of quest rewards": rewards}.get(page, f"Texto de {page}")
        return httpx.Response(200, json={"parse": {"wikitext": {"*": text}}})

    return Fetcher(tmp_path, "t", transport=httpx.MockTransport(handler), sleep=lambda s: None)


SRC = {"domistae": Source("domistae", "d", "u", "MIT", "github_raw", "x", acts=[1, 2, 3, 4])}


def test_repoe_part_is_canonical():
    assert repoe_part(W, 1) == repoe_part(dict(reversed(list(W.items()))), 1)


def test_whitespace_only_change_keeps_hash():
    b1 = ActBundle(1, {"wiki_act": "a b c"})
    b2 = ActBundle(1, {"wiki_act": normalize("  a   b\n c ")})
    assert part_hashes(b1) == part_hashes(b2)


def test_collect_bundles_fetches_each_wiki_page_once(tmp_path):
    calls = Counter()
    bundles = collect_bundles(_fetcher(tmp_path, calls), SRC, W)
    assert calls["Quest"] == 1 and calls["List of quest rewards"] == 1
    assert all(calls[f"Act {n}"] == 1 for n in range(1, 7))
    b = bundles[1]
    assert b.rewards is not None and "wiki_quests" in b.corpus
    assert bundles[3].rewards is None and "wiki_rewards" not in bundles[3].parts
    assert "repoe" not in b.corpus


def test_domistae_only_for_listed_acts(tmp_path):
    bundles = collect_bundles(_fetcher(tmp_path, Counter()), SRC, W)
    assert "domistae" in bundles[1].parts and "domistae" not in bundles[5].parts
    assert bundles[1].corpus["domistae"] == bundles[1].parts["domistae"]
