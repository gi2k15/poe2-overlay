import json

import pytest

from poe2route.areas import AreaGroup
from poe2route.assemble import add_alt_ids, assemble_route, resolve_sources
from poe2route.config import load_config
from poe2route.cost import CostMeter
from poe2route.llm import FakeClient
from poe2route.research import Fact
from poe2route.rewards import Reward
from poe2route.sources import load_sources
from poe2route.writer import ACT_DRAFT_SCHEMA, WriterError, write_act

from helpers import text_resp

cfg = load_config()
reg = load_sources()
groups = [AreaGroup(act=1, name="Clearfell", canonical="G1_1", members=["G1_1"])]
groups2 = [AreaGroup(act=2, name="Mawdun", canonical="G2_3", members=["G2_3", "G2_3a", "G2_3s"])]
rows = [{"id": "G1_1", "name": "Clearfell", "act": 1, "level": 1, "isTown": False, "hasWaypoint": True}]
rewards = [Reward(act=1, area_name="Clearfell", objective="Kill X", reward="Y")]
facts = [
    Fact(id="F1-1", statement="s1", kind="quest", area="Clearfell", urls=["https://a.com/1", "https://b.com/2"]),
    Fact(id="F1-2", statement="s2", kind="boss", area="", urls=["https://b.com/2", "https://c.com/3"]),
]


def draft_with(sources):
    return {
        "zones": [{"areaId": "G1_1", "skippable": False,
                   "steps": [{"text": "Vá", "kind": "move", "optional": False, "sources": sources}],
                   "tips": []}],
        "excluded": [],
    }


draft = draft_with(["F1-1", "repoe"])


def step0(z):
    return z["zones"][0]["steps"][0]


def call(resp_):
    fake = FakeClient([resp_])
    return fake, write_act(fake, cfg, CostMeter(cfg), 1, groups, rows, rewards, facts, None)


def test_write_act_request_and_parse():
    fake, out = call(text_resp(json.dumps(draft), stop="end_turn"))
    assert out == draft
    p = fake.calls[0]
    assert p["output_config"]["format"]["type"] == "json_schema" and "tools" not in p
    assert '"approvedAct": null' in p["messages"][0]["content"]
    assert p["output_config"]["effort"] == cfg.effort["writer"]
    assert "http" not in p["messages"][0]["content"]


def test_write_act_max_tokens_raises():
    with pytest.raises(WriterError, match="max_tokens"):
        call(text_resp("{", stop="max_tokens"))


def test_write_act_bad_json_raises():
    with pytest.raises(WriterError):
        call(text_resp("não é json", stop="end_turn"))


def test_draft_schema_is_structured_output_safe():
    def walk(s):
        if s.get("type") == "object":
            assert s.get("additionalProperties") is False and set(s["required"]) == set(s["properties"])
        for v in s.get("properties", {}).values():
            walk(v)
        if "items" in s:
            walk(s["items"])
    walk(ACT_DRAFT_SCHEMA)


def test_resolve_sources():
    z = resolve_sources(draft_with(["F1-1", "repoe", "F1-1"]), facts, reg)
    assert step0(z)["sources"] == ["https://a.com/1", "https://b.com/2", "repoe"]


def test_unknown_fact_id_raises():
    with pytest.raises(WriterError, match="F1-99"):
        resolve_sources(draft_with(["F1-99"]), facts, reg)


def test_add_alt_ids():
    z = add_alt_ids([{"areaId": "G2_3"}, {"areaId": "G9"}], groups2)
    assert z[0]["altAreaIds"] == ["G2_3a", "G2_3s"] and "altAreaIds" not in z[1]


def act(n, sources=("repoe",)):
    return {"act": n, "zones": [{"areaId": f"G{n}_1", "skippable": False, "steps": [
        {"text": "x", "kind": "move", "optional": False, "sources": list(sources)}]}]}


new_act2 = {"zones": act(2, ["wiki"])["zones"], "excluded": []}


def test_assemble_keeps_unchanged_acts_and_drops_sample():
    prev = {"generatedAt": "2026-12-01T00:00:00Z", "acts": [act(1), act(2)]}
    r = assemble_route(prev, {2: new_act2}, reg, "1.0.0.5.2", "2026-12-17T00:00:00Z")
    assert r["acts"][0] == act(1) and r["acts"][1]["zones"] == new_act2["zones"]
    assert r["gameVersion"] == "1.0.0.5.2" and r["generatedAt"] == "2026-12-17T00:00:00Z"
    assert "excluded" not in r
    r2 = assemble_route({"generatedAt": "exemplo-manual", "acts": [act(1)]}, {2: new_act2}, reg, "v", "t")
    assert r2["acts"] == [{"act": 2, "zones": new_act2["zones"]}]


def test_assemble_orders_acts():
    r = assemble_route({"generatedAt": "x", "acts": [act(3)]}, {2: new_act2, 1: new_act2}, reg, "v", "t")
    assert [a["act"] for a in r["acts"]] == [1, 2, 3]


def test_assemble_sources_registry_order():
    r = assemble_route(None, {1: {"zones": act(1, ["wiki", "repoe", "https://a.com/1"])["zones"], "excluded": []}},
                       reg, "v", "t")
    assert [s["id"] for s in r["sources"]] == ["repoe", "wiki", "web"]
    assert set(r["sources"][0]) == {"id", "name", "url", "license"}


def test_assemble_excluded_has_act():
    ex = [{"areaId": "Conquerors_ForestCamp", "reason": "opcional"}]
    r = assemble_route(None, {1: {"zones": act(1)["zones"], "excluded": ex}}, reg, "v", "t")
    assert r["excluded"] == [{"act": 1, "areaId": "Conquerors_ForestCamp", "reason": "opcional"}]


def test_assemble_keeps_excluded_of_copied_acts():
    prev = {"generatedAt": "x", "acts": [act(1)], "excluded": [
        {"act": 1, "areaId": "X", "reason": "r"}, {"act": 2, "areaId": "Old", "reason": "r"}]}
    r = assemble_route(prev, {2: new_act2}, reg, "v", "t")
    assert {"act": 1, "areaId": "X", "reason": "r"} in r["excluded"]
    assert all(e["areaId"] != "Old" for e in r["excluded"])


def test_resolve_sources_keeps_urls_verbatim():
    z = resolve_sources(draft_with(["https://old.example/a", "F1-1", "wiki"]), facts, reg)
    assert step0(z)["sources"] == ["https://old.example/a", "https://a.com/1", "https://b.com/2", "wiki"]


def test_add_alt_ids_normalizes_non_canonical_area():
    z = add_alt_ids([{"areaId": "G2_3a"}], groups2)
    assert z[0]["areaId"] == "G2_3" and z[0]["altAreaIds"] == ["G2_3a", "G2_3s"]
