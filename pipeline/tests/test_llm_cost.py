import inspect

import pytest

from poe2route import llm
from poe2route.config import load_config
from poe2route.cost import BudgetExceeded, CostMeter
from poe2route.llm import FakeClient

from helpers import text_resp

cfg = load_config()


def test_cost_add_sonnet():
    m = CostMeter(cfg)
    c = m.add("claude-sonnet-5-5", {"input_tokens": 1_000_000, "output_tokens": 100_000,
                                    "server_tool_use": {"web_search_requests": 10}}, act=1)
    assert c == pytest.approx(2.0 + 1.0 + 0.10)
    assert m.per_act[1] == pytest.approx(3.10) and m.searches == 10


def test_unknown_model_price():
    with pytest.raises(KeyError, match="config.yaml"):
        CostMeter(cfg).add("claude-x", {"input_tokens": 1, "output_tokens": 1})


def test_budget_blocks_next_act():
    m = CostMeter(cfg)
    m.add("claude-sonnet-5-5", {"input_tokens": 2_200_000, "output_tokens": 0}, act=1)
    assert m.total == pytest.approx(4.4)
    assert not m.can_start_act()


def test_check_raises_at_budget():
    m = CostMeter(cfg)
    m.check()
    m.add("claude-sonnet-5-5", {"input_tokens": 2_500_000, "output_tokens": 0})
    with pytest.raises(BudgetExceeded):
        m.check()


def test_cache_tokens_priced():
    m = CostMeter(cfg)
    c = m.add("claude-sonnet-5-5", {"input_tokens": 0, "cache_creation_input_tokens": 1_000_000,
                                    "cache_read_input_tokens": 1_000_000, "output_tokens": 0})
    assert c == pytest.approx(2.0 + 0.10)


def test_fake_client_records_and_exhausts():
    f = FakeClient([text_resp("x", stop="end_turn")])
    r = f.create(model="m", messages=[])
    assert f.calls[0]["model"] == "m" and r.content[0]["text"] == "x"
    with pytest.raises(AssertionError):
        f.create()


def test_anthropic_client_reads_key_from_env_only():
    assert "api_key=" not in inspect.getsource(llm)


def test_price_by_longest_prefix():
    m = CostMeter(cfg)
    c = m.add("claude-sonnet-5-5-20261201", {"input_tokens": 1_000_000, "output_tokens": 0})
    assert c == pytest.approx(2.0)


def test_unknown_model_raises_price_error():
    from poe2route.cost import PriceError
    with pytest.raises(PriceError, match="claude-x"):
        CostMeter(cfg).add("claude-x", {"input_tokens": 1})
    assert issubclass(PriceError, KeyError)
