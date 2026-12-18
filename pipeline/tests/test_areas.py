import json
from pathlib import Path

from poe2route.areas import build_areas, coverage_groups, game_version, natural_key


def load_fixture():
    return json.loads((Path(__file__).parent / "fixtures" / "world_areas.min.json").read_text(encoding="utf-8"))


def test_build_areas_filters_and_maps_fields():
    rows = build_areas(load_fixture())
    assert [r["id"] for r in rows] == ["Conquerors_ForestCamp", "ExpeditionSubArea_Kalguur_Act1", "G1_1", "G1_2", "G1_town",
                                        "Abyss_Hub", "G2_3", "G2_3a", "G2_3s", "G2_town", "Sanctum_1_Foyer_1"]
    town = next(r for r in rows if r["id"] == "G1_town")
    assert town == {"id": "G1_town", "name": "Clearfell Encampment", "act": 1, "level": 15, "isTown": True, "hasWaypoint": True}


def test_excluded_kinds():
    ids = {r["id"] for r in build_areas(load_fixture())}
    for bad in ["G1_WorldMap", "Conquerors_Village_Defence2", "Conquerors_TownMapEzomyte", "Abyss_Depths1",
                "HideoutShoreline", "MapHideoutShoreline_Claimable", "G4_6"]:
        assert bad not in ids


def test_coverage_groups_merge_variants():
    g = coverage_groups(load_fixture())
    assert [(x.canonical, x.members) for x in g[1]] == [("Conquerors_ForestCamp", ["Conquerors_ForestCamp"]), ("G1_1", ["G1_1"]), ("G1_2", ["G1_2"])]
    assert [(x.canonical, x.members) for x in g[2]] == [("G2_3", ["G2_3", "G2_3a", "G2_3s"])]


def test_natural_key_order():
    assert sorted(["G1_town", "G1_10", "G1_2", "G1_1"], key=natural_key) == ["G1_1", "G1_2", "G1_10", "G1_town"]


def test_game_version():
    assert game_version("<html><title>RePoE - PoE2 version 1.0.0.5.2</title>") == "1.0.0.5.2"
