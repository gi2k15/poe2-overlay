import json
import shutil
from pathlib import Path

import httpx
import pytest

from poe2route.areas import build_areas, dump_json
from poe2route.check import (
    CheckResult,
    CheckState,
    all_clear,
    merge_state,
    needs_notice,
    run_checks,
)
from poe2route.fetch import Fetcher

FIX = Path(__file__).parent / "fixtures"
REPO = Path(__file__).resolve().parents[2]
WORLD = json.loads((FIX / "world_areas.min.json").read_text(encoding="utf-8"))
REWARDS = (FIX / "wiki_rewards.txt").read_text(encoding="utf-8")

WIKI_URL = "https://www.poe2wiki.net/wiki/Act_1"
MAXROLL = "https://maxroll.gg/poe2/getting-started/path-of-exile-2-campaign-guide"
TS = "2026-12-01T00:00:00Z"
OK = CheckResult([])
DOWN = CheckResult([], "HTTP 503")
NAMES = {"areas", "rota", "poe2wiki.net", "maxroll.gg"}


def test_failure_counts_and_warns_only_on_the_third():
    s = None
    for expected in (False, False, True):
        s = merge_state(s, {"maxroll.gg": DOWN})
        assert needs_notice(s) is expected
    assert s.failures == {"maxroll.gg": 3}
    assert s.errors == {"maxroll.gg": "HTTP 503"} and not all_clear(s)


def test_success_resets_the_counter():
    s = merge_state(merge_state(None, {"areas": DOWN}), {"areas": OK})
    assert s.failures == {} and s.errors == {} and all_clear(s)


def test_failure_keeps_previous_findings():
    s = merge_state(None, {"poe2wiki.net": CheckResult(["mudou X"])})
    s = merge_state(s, {"poe2wiki.net": DOWN})
    assert s.findings == {"poe2wiki.net": ["mudou X"]} and needs_notice(s) and not all_clear(s)


def test_success_replaces_findings():
    s = merge_state(None, {"areas": CheckResult(["+ X"])})
    assert all_clear(merge_state(s, {"areas": OK}))
    assert s.findings == {"areas": ["+ X"]}  # o estado anterior não é alterado


def test_state_roundtrip_and_garbage():
    s = merge_state(None, {"areas": CheckResult(["área nova"]), "rota": DOWN})
    assert CheckState.from_json(s.to_json()) == s
    for bad in ("{", "[]", "{}", '{"findings": [], "failures": {}, "errors": {}}',
                '{"findings": {}, "failures": {"a": "1"}, "errors": {}}'):
        assert CheckState.from_json(bad) is None


@pytest.fixture
def root(tmp_path):
    root = tmp_path / "repo"
    (root / "pipeline/state/facts").mkdir(parents=True)
    (root / "data").mkdir()
    shutil.copytree(REPO / "contract", root / "contract")
    shutil.copy(REPO / "pipeline/sources.yaml", root / "pipeline/sources.yaml")
    shutil.copy(FIX / "route_valid.json", root / "data/route.json")
    (root / "data/areas.json").write_text(dump_json(build_areas(WORLD)), encoding="utf-8")
    for n in (1, 2):
        facts = json.loads((FIX / f"facts_act{n}.json").read_text(encoding="utf-8"))
        if n == 1:
            facts.append({"urls": [WIKI_URL, MAXROLL]})
        (root / f"pipeline/state/facts/act-{n}.json").write_text(json.dumps(facts), encoding="utf-8")
    seen = {WIKI_URL: TS, MAXROLL: TS}
    (root / "pipeline/state/sources-seen.json").write_text(json.dumps(seen), encoding="utf-8")
    return root


def make_fetcher(root, world=WORLD, rewards=REWARDS, wiki_down=False, date=TS):
    quest = (FIX / "wiki_quest.txt").read_text(encoding="utf-8")
    dom = (FIX / "domistae_act.html").read_text(encoding="utf-8")

    def handler(req: httpx.Request) -> httpx.Response:
        url = str(req.url)
        if "raw.githubusercontent.com" in url:
            return httpx.Response(200, text=dom)
        if url.endswith("world_areas.json"):
            return httpx.Response(200, json=world)
        assert "repoe-fork" not in url, "a conferência não consulta o índice do RePoE"
        if req.url.host == "maxroll.gg":
            return httpx.Response(200, text=f'<meta property="article:modified_time" content="{date}"/>')
        if wiki_down:
            return httpx.Response(403)
        if req.url.params.get("action") == "query":
            titles = req.url.params["titles"].split("|")
            pages = [{"title": t, "revisions": [{"timestamp": date}]} for t in titles]
            return httpx.Response(200, json={"query": {"pages": pages}})
        page = req.url.params["page"]
        text = {"Quest": quest, "List of quest rewards": rewards}.get(page, f"Texto de {page}")
        return httpx.Response(200, json={"parse": {"wikitext": {"*": text}}})

    return Fetcher(root / "pipeline/.cache/http", "t", transport=httpx.MockTransport(handler), sleep=lambda s: None)


def test_nothing_changed(root):
    results = run_checks(root, make_fetcher(root))
    assert results == {name: CheckResult([]) for name in NAMES}


def test_new_area_is_a_finding(root):
    world = {**WORLD, "G1_99": {**WORLD["G1_2"], "id": "G1_99", "name": "Nova"}}
    results = run_checks(root, make_fetcher(root, world=world))
    assert "+ G1_99 (Nova, ato 1)" in results["areas"].findings
    assert any(f.startswith("error [ato 1]") and "G1_99" in f for f in results["rota"].findings)


def test_changed_page_is_a_finding(root):
    results = run_checks(root, make_fetcher(root, date="2026-12-20T00:00:00Z"))
    for domain, url in (("poe2wiki.net", WIKI_URL), ("maxroll.gg", MAXROLL)):
        assert results[domain].findings == [f"mudou {url}: {TS} → 2026-12-20T00:00:00Z"]


def test_game_version_alone_is_not_a_finding(root):
    # outra versão só existe no índice do RePoE, que o handler recusa consultar
    path = root / "data/route.json"
    route = json.loads(path.read_text(encoding="utf-8"))
    path.write_text(json.dumps({**route, "gameVersion": "9.9"}), encoding="utf-8")
    assert all(r == CheckResult([]) for r in run_checks(root, make_fetcher(root)).values())


@pytest.mark.parametrize("world", [{}, [], {"x": "página de bloqueio"}])
def test_empty_or_odd_repoe_is_failure(root, world):
    results = run_checks(root, make_fetcher(root, world=world))
    for name in ("areas", "rota"):
        assert results[name].error and results[name].findings == []
    assert results["maxroll.gg"] == OK


def test_wiki_down_marks_route_and_wiki_as_failed(root):
    results = run_checks(root, make_fetcher(root, wiki_down=True))
    assert results["rota"].error and results["poe2wiki.net"].error
    assert results["areas"] == OK and results["maxroll.gg"] == OK


def test_missing_reward_table_in_act_1_is_a_finding(root):
    rewards = REWARDS.replace("===Act 1===", "===Outra===")
    findings = run_checks(root, make_fetcher(root, rewards=rewards))["rota"].findings
    assert len(findings) == 1 and "Ato 1 sem tabela de recompensas" in findings[0]
