from poe2route.areas import AreaGroup
from poe2route.assemble import add_alt_ids, assemble_route
from poe2route.sources import load_sources

reg = load_sources()
groups = [AreaGroup(act=1, name="Clearfell", canonical="G1_1", members=["G1_1"])]
groups2 = [AreaGroup(act=2, name="Mawdun", canonical="G2_3", members=["G2_3", "G2_3a", "G2_3s"])]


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


def test_add_alt_ids_normalizes_non_canonical_area():
    z = add_alt_ids([{"areaId": "G2_3a"}], groups2)
    assert z[0]["areaId"] == "G2_3" and z[0]["altAreaIds"] == ["G2_3a", "G2_3s"]
