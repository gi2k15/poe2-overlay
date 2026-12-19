import copy
import json
from pathlib import Path

from poe2route.areas import build_areas, coverage_groups
from poe2route.rewards import parse_rewards
from poe2route.sources import load_sources
from poe2route.validate import Issue, has_errors, source_domains, validate_route
from poe2route.wiki import rewards_section

FIX = Path(__file__).parent / "fixtures"


def load(name):
    return json.loads((FIX / name).read_text(encoding="utf-8"))


WORLD = load("world_areas.min.json")
ROWS = [
    {"id": r["id"], "name": r["name"], "act": r["act"], "level": r["area_level"],
     "isTown": r["is_town"], "hasWaypoint": r["has_waypoint"]}
    for r in WORLD.values() if r["act"] in range(1, 7) and r["name"]
]
GROUPS = coverage_groups(WORLD)
WIKI = (FIX / "wiki_rewards.txt").read_text(encoding="utf-8")
REWARDS = {a: parse_rewards(rewards_section(WIKI, a), a) for a in (1, 2)}
FACTS = {1: load("facts_act1.json"), 2: load("facts_act2.json")}
REGISTRY = load_sources()
valid = load("route_valid.json")


def run(route, rewards=REWARDS, corpus=None, groups=GROUPS):
    corpus = {} if corpus is None else corpus
    return validate_route(route, ROWS, groups, rewards, FACTS, REGISTRY, corpus)


def drop(route, path):
    r = copy.deepcopy(route)
    keys = path.split(".")
    node = r
    for k in keys[:-1]:
        node = node[int(k)] if isinstance(node, list) else node[k]
    del node[keys[-1]]
    return r


def set_area(route, a, v, area_id):
    r = copy.deepcopy(route)
    r["acts"][a]["zones"][v]["areaId"] = area_id
    return r


def remove_visit(route, a, area_id):
    r = copy.deepcopy(route)
    r["acts"][a]["zones"] = [z for z in r["acts"][a]["zones"] if z["areaId"] != area_id]
    return r


def set_step(route, a, v, s, **fields):
    r = copy.deepcopy(route)
    r["acts"][a]["zones"][v]["steps"][s].update(fields)
    return r


def set_text(route, a, v, s, text):
    return set_step(route, a, v, s, text=text)


def errors_with(issues, needle):
    return any(i.level == "error" and (needle in i.message or needle in i.where) for i in issues)


def test_valid_route_has_no_errors():
    assert not has_errors(run(valid))


def test_schema_error_short_circuits():
    issues = run(drop(valid, "acts.0.zones.0.steps"))
    assert issues and all("steps" in i.message or "steps" in i.where for i in issues)


def test_unknown_area_id():
    assert errors_with(run(set_area(valid, 0, 0, "G1_99")), "G1_99")


def test_unknown_alt_area_id():
    r = copy.deepcopy(valid)
    r["acts"][1]["zones"][0]["altAreaIds"] = ["G2_77"]
    assert errors_with(run(r), "G2_77")


def test_area_from_other_act():
    assert errors_with(run(set_area(valid, 0, 0, "G2_3")), "pertence ao ato 2")


def test_partial_route_only_checks_present_acts():
    r = copy.deepcopy(valid)
    r["acts"] = r["acts"][:1]
    assert not has_errors(run(r))


def test_acts_must_be_unique_and_ascending():
    r = copy.deepcopy(valid)
    r["acts"].reverse()
    assert errors_with(run(r), "ordem crescente")
    r = copy.deepcopy(valid)
    r["acts"][1]["act"] = 1
    assert errors_with(run(r), "duplicado")


def test_town_as_visit_is_error():
    assert errors_with(run(set_area(valid, 0, 0, "G1_town")), "cidade")


def test_missing_coverage_group():
    assert errors_with(run(remove_visit(valid, 0, "Conquerors_ForestCamp")), "Conquerors_ForestCamp")


def test_excluded_with_reason_satisfies_coverage():
    r = remove_visit(valid, 0, "Conquerors_ForestCamp")
    r["excluded"] = [{"act": 1, "areaId": "Conquerors_ForestCamp", "reason": "conteúdo opcional"}]
    assert not has_errors(run(r))


def test_alt_area_id_counts_for_coverage():
    r = copy.deepcopy(valid)
    z = r["acts"][1]["zones"][0]
    z["areaId"], z["altAreaIds"] = "G2_3a", ["G2_3s"]
    assert not has_errors(run(r))
    z["areaId"], z["altAreaIds"] = "G2_3", []
    assert not has_errors(run(r))
    z["areaId"], z["altAreaIds"] = "G2_town", []
    assert errors_with(run(r), "G2_3")


def test_coverage_not_checked_without_groups():
    issues = run(valid, groups=None)
    assert not has_errors(issues)
    assert sum("cobertura não conferida" in i.message for i in issues) == 1


def test_unknown_area_name_in_markup():
    assert errors_with(run(set_text(valid, 0, 0, 0, "Vá para {area:Lugar Inventado}")), "Lugar Inventado")


def test_invalid_markup_kind():
    assert errors_with(run(set_text(valid, 0, 0, 0, "{foo:bar}")), "{foo:bar}")


def test_invalid_markup_in_tip():
    r = copy.deepcopy(valid)
    r["acts"][0]["zones"][1]["tips"][0]["text"] = "Dica {quebrada"
    assert errors_with(run(r), "{quebrada")


def test_single_source_quest_step_is_error():
    assert errors_with(run(set_step(valid, 0, 1, 0, kind="quest", sources=["https://a.example/x"])), "fontes")


def test_two_urls_same_domain_count_once():
    s = ["https://a.example/x", "https://www.a.example/y"]
    assert errors_with(run(set_step(valid, 0, 1, 0, kind="quest", sources=s)), "fontes")


def test_repoe_alone_ok_for_move():
    assert not has_errors(run(set_step(valid, 0, 0, 0, kind="move", sources=["repoe"])))


def test_repoe_alone_not_ok_for_quest():
    assert errors_with(run(set_step(valid, 0, 0, 0, kind="quest", sources=["repoe"])), "fontes")


def test_tip_needs_two_domains_even_with_repoe():
    r = copy.deepcopy(valid)
    r["acts"][0]["zones"][1]["tips"][0]["sources"] = ["repoe"]
    assert errors_with(run(r), "fontes")


def test_unknown_source_id():
    assert errors_with(run(set_step(valid, 0, 0, 0, sources=["repoe", "fonte_x"])), "fonte_x")


def test_url_not_in_facts():
    assert errors_with(run(set_step(valid, 0, 1, 0, sources=["wiki", "https://inventado.example/z"])), "inventado.example")


def test_missing_reward_buff():
    assert errors_with(run(drop(valid, "acts.0.zones.1.steps.0.reward")), "Clearfell")


def test_missing_rewards_table_is_warning():
    issues = run(valid, rewards={1: None, 2: None})
    assert not has_errors(issues)
    assert any(i.level == "warning" and "recompensas" in i.message for i in issues)


def test_copy_detected():
    text = "the player must make their way through the foul underground"
    corpus = {1: {"wiki_act": text + " slums"}}
    issues = run(set_text(valid, 0, 1, 1, text), corpus=corpus)
    assert errors_with(issues, "wiki_act")


def test_no_corpus_is_warning():
    assert any(i.level == "warning" and "cópia" in i.message for i in run(valid, corpus=None))


def test_issue_carries_act():
    errs = [i for i in run(set_area(valid, 0, 0, "G1_99")) if i.level == "error"]
    assert errs and all(i.act == 1 for i in errs)


def test_source_domains():
    s = source_domains(
        ["repoe", "https://www.Poe2Wiki.net/x", "https://github.com/foo/bar/blob/m/x",
         "https://raw.githubusercontent.com/foo/bar/m/x", "desconhecido"],
        REGISTRY,
    )
    assert s == {"repoe-fork.github.io", "poe2wiki.net", "github.com/foo", "github.com/foo"}
    assert Issue("error", None, "x", "y").act is None


def test_ids_only_sources_without_url_is_error():
    r = set_step(valid, 0, 1, 0, kind="boss", sources=["wiki", "repoe"])
    assert errors_with(run(r), "ao menos uma fonte com URL")


def test_tip_ids_only_without_url_is_error():
    r = copy.deepcopy(valid)
    r["acts"][0]["zones"][1]["tips"][0]["sources"] = ["wiki", "repoe"]
    assert errors_with(run(r), "ao menos uma fonte com URL")


def test_move_with_repoe_does_not_need_url():
    assert not errors_with(run(set_step(valid, 0, 0, 0, kind="waypoint", sources=["repoe"])), "URL")


def test_domistae_must_cover_the_act():
    import dataclasses
    reg = {**REGISTRY, "domistae": dataclasses.replace(REGISTRY["domistae"], acts=[2])}
    r = set_step(valid, 0, 1, 0, kind="quest", sources=["domistae", "https://a.example/x"])
    issues = validate_route(r, ROWS, GROUPS, REWARDS, FACTS, reg, {})
    assert errors_with(issues, "domistae não cobre o ato 1")
    r2 = set_step(valid, 0, 1, 0, kind="quest", sources=["domistae", "https://a.example/x"])
    assert not errors_with(run(r2), "não cobre")


def test_reward_satisfies_reward_rule():
    r = set_step(valid, 0, 1, 0, text="Mate o chefe.", kind="boss",
                 reward="{buff:+10% resistência a frio}")
    assert not has_errors(run(r))


def test_invalid_markup_in_reward():
    r = set_step(valid, 0, 1, 0, reward="{xyz:a}")
    assert errors_with(run(r), "marcação inválida")


def test_unknown_area_in_reward():
    r = set_step(valid, 0, 1, 0, reward="{area:Lugar Nenhum}")
    assert errors_with(run(r), "Lugar Nenhum")


def test_reward_on_move_requires_url_and_two_domains():
    r = set_step(valid, 0, 0, 0, reward="{buff:x}")
    assert errors_with(run(r), "ao menos uma fonte com URL")


def test_empty_reward_is_schema_error():
    assert any("schema" in i.message for i in run(set_step(valid, 0, 1, 0, reward="")))


def test_buff_markup_in_step_text_is_error():
    assert errors_with(run(set_text(valid, 0, 1, 1, "Pegue {buff:x}.")), "use o campo reward")


def test_buff_kind_is_schema_error():
    assert any("schema" in i.message for i in run(set_step(valid, 0, 1, 0, kind="buff")))
