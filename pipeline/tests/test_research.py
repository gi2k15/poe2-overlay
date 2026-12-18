import pytest

from poe2route.areas import AreaGroup
from poe2route.config import load_config
from poe2route.cost import BudgetExceeded, CostMeter
from poe2route.llm import FakeClient
from poe2route.prompts import PROMPT_VERSION, RESEARCH_SYSTEM, WRITER_SYSTEM
from poe2route.research import RECORD_FACTS_TOOL, normalize_url, research_act
from poe2route.snapshot import ActBundle
from poe2route.rewards import Reward

from helpers import fact, record_resp, search_block_resp, text_resp, resp

cfg = load_config()
bundle = ActBundle(act=1, parts={"wiki_quests": "Quest text"},
                   rewards=[Reward(act=1, area_name="Clearfell", objective="Kill X", reward="Y")])
groups = [AreaGroup(act=1, name="Clearfell", canonical="G1_1", members=["G1_1"])]
names = {"G1_1": "Clearfell"}
A, B = "https://a.com/1", "https://b.com/2"


def run(responses, approved=None, meter=None):
    fake = FakeClient(responses)
    r = research_act(fake, cfg, meter or CostMeter(cfg), 1, bundle, groups, names, approved)
    return fake, r


def test_collects_facts_across_pause_and_tool_use():
    fake, r = run([search_block_resp([A, B], stop="pause_turn"),
                   record_resp([fact("Mate X em {area:Clearfell}", [A, B])], stop="tool_use"),
                   text_resp("fim", stop="end_turn")])
    assert [f.id for f in r.facts] == ["F1-1"] and r.dropped == 0 and len(fake.calls) == 3
    assert fake.calls[2]["messages"][-1]["content"][0]["type"] == "tool_result"


def test_unseen_urls_are_dropped():
    _, r = run([search_block_resp([A, B], stop="pause_turn"),
                record_resp([fact("x", [A, "https://c.com/9"])], stop="tool_use"),
                text_resp("fim", stop="end_turn")])
    assert r.facts == [] and r.dropped == 1


def test_same_domain_twice_is_dropped():
    _, r = run([search_block_resp([A, "https://a.com/3"], stop="pause_turn"),
                record_resp([fact("x", [A, "https://a.com/3"])], stop="tool_use"),
                text_resp("fim", stop="end_turn")])
    assert r.facts == [] and r.dropped == 1


def test_search_error_object_is_ignored():
    err = resp([{"type": "web_search_tool_result", "tool_use_id": "s",
                 "content": {"type": "web_search_tool_result_error", "error_code": "max_uses_exceeded"}}],
               "end_turn")
    _, r = run([err])
    assert r.facts == [] and r.seen_urls == set()


def test_stops_at_max_turns():
    fake, _ = run([search_block_resp([A], stop="pause_turn") for _ in range(8)])
    assert len(fake.calls) == cfg.max_research_turns


def test_request_shape():
    fake, _ = run([text_resp("fim", stop="end_turn")], approved={"zones": []})
    c = fake.calls[0]
    assert c["tools"][0]["type"] == "web_search_20250305"
    assert c["tools"][0]["blocked_domains"] == ["domistae.github.io"]
    assert c["tools"][1]["strict"] is True and c["tools"][1] is RECORD_FACTS_TOOL
    assert "format" not in c["output_config"] and c["output_config"]["effort"] == cfg.effort["research"]
    assert c["system"] == RESEARCH_SYSTEM
    msg = c["messages"][0]["content"]
    assert "Clearfell" in msg and "Quest text" in msg and "não repita buscas desnecessárias" in msg


def test_budget_exceeded_propagates():
    m = CostMeter(cfg)
    m.total = cfg.budget_usd_per_run
    fake = FakeClient([text_resp("x", stop="end_turn")])
    with pytest.raises(BudgetExceeded):
        research_act(fake, cfg, m, 1, bundle, groups, names, None)
    assert fake.calls == []


def test_normalize_url_and_prompts():
    assert normalize_url("HTTPS://A.com/x/#frag") == "https://a.com/x"
    assert PROMPT_VERSION == "1" and "record_facts" in RESEARCH_SYSTEM and "1.0" in RESEARCH_SYSTEM
    assert "approvedAct" in WRITER_SYSTEM
    s = RECORD_FACTS_TOOL["input_schema"]
    assert s["additionalProperties"] is False
    assert s["properties"]["facts"]["items"]["additionalProperties"] is False
