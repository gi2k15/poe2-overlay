import json

from poe2route import paths
from poe2route.layouts import NO_LAYOUT, layout_issues

SOURCE = {
    "repo": "a/b", "commit": "0" * 40, "basePath": "x",
    "credit": "c", "license": "MIT", "outdated": True,
}


def row(area_id, act):
    return {"id": area_id, "act": act}


def make_route(visits_by_act, areas=None):
    route = {"acts": [{"act": n, "zones": v} for n, v in visits_by_act.items()]}
    if areas is not None:
        route["layouts"] = {"sources": {"pol2": SOURCE}, "areas": areas}
    return route


def entry(source="pol2"):
    return {"source": source, "images": ["a.png"]}


def test_route_without_field_is_silent():
    assert layout_issues(make_route({1: [{"areaId": "G1_2"}]}), [row("G1_2", 1)]) == []


def test_unknown_area_is_error():
    issues = layout_issues(make_route({}, {"G9_9": entry()}), [])
    assert [i.level for i in issues] == ["error"]
    assert "G9_9" in issues[0].message


def test_unknown_source_is_error():
    issues = layout_issues(make_route({}, {"G1_2": entry("x")}), [row("G1_2", 1)])
    assert [i.level for i in issues] == ["error"]


def test_missing_layout_warns_in_acts_1_to_4_only():
    assert NO_LAYOUT == {"G1_1", "G2_6", "G4_5_1"}
    visits = {
        1: [{"areaId": "G1_1"}, {"areaId": "G1_2"}, {"areaId": "G1_2"}],
        2: [{"areaId": "G2_6"}],
        4: [{"areaId": "G4_5_1"}],
        5: [{"areaId": "P1_1"}],
    }
    issues = layout_issues(make_route(visits, {}), [])
    assert [(i.level, i.act, i.message) for i in issues] == [
        ("warning", 1, "zona sem mapa em layouts: G1_2")
    ]


def test_alt_area_key_counts():
    route = make_route(
        {4: [{"areaId": "G4_8a", "altAreaIds": ["G4_8b"]}]}, {"G4_8b": entry()}
    )
    assert layout_issues(route, [row("G4_8b", 4)]) == []


def test_real_data():
    data = paths.repo_root() / "data"
    route = json.loads((data / "route.json").read_text(encoding="utf-8"))
    rows = json.loads((data / "areas.json").read_text(encoding="utf-8"))
    assert layout_issues(route, rows) == []

    areas = route["layouts"]["areas"]
    assert len(areas) == 59
    assert sum(len(a["images"]) for a in areas.values()) == 83
    used = [a["source"] for a in areas.values()]
    assert (used.count("pol2"), used.count("exile-ui")) == (55, 4)
    assert areas["G2_12"]["images"] == [
        "G2_12_1 The Dreadnought/Dreadnought_1.png",
        "G2_12_2 Drednought Vanguard/Dreadnought_Vanguard_1.png",
    ]
    for a in areas.values():
        assert not any("Legend.png" in p for p in a["images"])
        # os recortes (_Tile) ficam sempre no fim da lista
        tiles = [p.endswith("_Tile.png") for p in a["images"]]
        assert tiles == sorted(tiles)
