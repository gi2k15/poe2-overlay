import copy
import json
from pathlib import Path

import pytest

from poe2route import paths
from poe2route.markup import tagged
from poe2route.reward_migration import OWN_STEP, buff_markups, migrate, reward_text

FIX = Path(__file__).parent / "fixtures"


def load(name):
    return json.loads((FIX / name).read_text(encoding="utf-8"))


def st(kind, text="t", sources=("u1",), **extra):
    return {"text": text, "kind": kind, "optional": False, "sources": list(sources), **extra}


def route_with(steps, area="G1_1"):
    return {"acts": [{"act": 1, "zones": [{"areaId": area, "skippable": False, "steps": steps}]}]}


def steps_of(route):
    return route["acts"][0]["zones"][0]["steps"]


BOSS = st("boss", "Mate {boss:X}.")
MOVE = st("move", "Vá.")
WAYPOINT = st("waypoint", "Ative.")


def buff(text="Ganhe {buff:x} (permanente).", sources=("u1", "u2")):
    return st("buff", text, sources)


def test_reward_text():
    assert reward_text("Ganhe {buff:+30 de Spirit} (permanente).") == "{buff:+30 de Spirit} (permanente)"
    assert reward_text("Escolha uma recompensa permanente: {buff:a ou b}.") == "à escolha, permanente: {buff:a ou b}"
    assert reward_text("Outro {buff:a}") == "Outro {buff:a}"


def test_buff_merges_into_previous_with_sources_union():
    out = migrate(route_with([BOSS, buff(), MOVE]))
    steps = steps_of(out)
    assert [s["kind"] for s in steps] == ["boss", "move"]
    assert steps[0]["reward"] == "{buff:x} (permanente)" and steps[0]["sources"] == ["u1", "u2"]
    assert list(steps[0]).index("reward") == 1


def test_two_buffs_join_with_semicolon():
    steps = steps_of(migrate(route_with([BOSS, buff("Ganhe {buff:a}."), buff("Ganhe {buff:b}.")])))
    assert len(steps) == 1
    assert steps[0]["reward"] == "{buff:a}; {buff:b}"


def test_first_step_buff_merges_into_next():
    steps = steps_of(migrate(route_with([buff(), BOSS])))
    assert [s["kind"] for s in steps] == ["boss"]
    assert steps[0]["reward"] == "{buff:x} (permanente)"
    assert steps[0]["sources"] == ["u1", "u2"]


def test_waypoint_host_becomes_own_quest_step():
    steps = steps_of(migrate(route_with([WAYPOINT, buff()], area="G3_16")))
    assert [s["kind"] for s in steps] == ["waypoint", "quest"]
    assert (steps[1]["text"], steps[1]["reward"]) == OWN_STEP["G3_16"]


def test_waypoint_host_without_decision_raises():
    with pytest.raises(ValueError, match="G9_9"):
        migrate(route_with([WAYPOINT, buff()], area="G9_9"))


def test_migrate_is_idempotent_and_pure():
    r = route_with([BOSS, buff()])
    before = copy.deepcopy(r)
    assert migrate(migrate(r)) == migrate(r) and r == before


def test_buff_markups_reads_text_and_reward():
    r = route_with([st("boss", "a {buff:t}"), st("boss", "b", reward="{buff:r}")])
    assert [b["buff"] for b in buff_markups(r)] == ["{buff:t}", "{buff:r}"]


def real_route():
    return json.loads((paths.repo_root() / "data/route.json").read_text(encoding="utf-8"))


def test_every_old_buff_is_in_a_reward():
    route = real_route()
    rewards = {
        (a["act"], v["areaId"], "{buff:" + x + "}")
        for a in route["acts"] for v in a["zones"] for s in v["steps"]
        for x in tagged(s.get("reward", ""), "buff")
    }
    old = load("buffs_before_reward.json")
    assert len(old) == 20
    for b in old:
        assert (b["act"], b["areaId"], b["buff"]) in rewards, b


def test_no_buff_kind_or_buff_in_step_text():
    for a in real_route()["acts"]:
        for v in a["zones"]:
            for s in v["steps"]:
                assert s["kind"] != "buff"
                assert "{buff:" not in s["text"]
