from pathlib import Path

import httpx
import pytest

from poe2route.fetch import FetchError, Fetcher
from poe2route.htmltext import html_to_text
from poe2route.rewards import Reward, parse_rewards
from poe2route.wiki import (
    fetch_wikitext,
    quest_section,
    rewards_section,
    strip_wikitext,
)

FIX = Path(__file__).parent / "fixtures"


def load(name):
    return (FIX / name).read_text(encoding="utf-8")


def test_quest_section():
    assert "Missão Inventada" in quest_section(load("wiki_quest.txt"), 1)
    assert quest_section(load("wiki_quest.txt"), 5) is None


def test_rewards_section_bounds():
    s = rewards_section(load("wiki_rewards.txt"), 2)
    assert "===Act 1===" not in s and "Legacy" not in s
    assert "Halani" in s


def test_rewards_section_missing_returns_none():
    assert rewards_section(load("wiki_rewards.txt"), 5) is None


def test_parse_rewards():
    r = parse_rewards(rewards_section(load("wiki_rewards.txt"), 1), 1)
    assert r[0] == Reward(1, "Clearfell", "Kill Boss Inventado", "+10% to Cold Resistance")
    assert "; " in r[1].reward and len(r) == 2


def test_strip_wikitext():
    assert strip_wikitext("[[Clearfell|Vila]] {{c|x|{{y}}}} <br> ''a''") == "Vila a"


def test_html_to_text():
    assert html_to_text(load("domistae_act.html")) == "Clearfell Texto inventado de teste."


def make(tmp_path, handler):
    return Fetcher(tmp_path, "ua", transport=httpx.MockTransport(handler), sleep=lambda s: None)


def test_fetch_wikitext_ok(tmp_path):
    def handler(request):
        assert request.url.params["page"] == "Quest"
        return httpx.Response(200, json={"parse": {"wikitext": {"*": "abc"}}})

    assert fetch_wikitext(make(tmp_path, handler), "Quest") == "abc"


def test_fetch_wikitext_error_raises(tmp_path):
    def handler(request):
        return httpx.Response(200, json={"error": {"code": "missingtitle"}})

    with pytest.raises(FetchError):
        fetch_wikitext(make(tmp_path, handler), "Nada")
