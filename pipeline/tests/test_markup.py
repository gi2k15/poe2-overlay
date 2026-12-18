import re

from poe2route.markup import MARKUP_KINDS, invalid_markup, tagged
from poe2route.paths import repo_root


def test_kinds_match_frontend():
    ts = (repo_root() / "app/src/markup.ts").read_text()
    m = re.search(r"\\\{\(([a-z|]+)\):", ts)
    assert m, "não achei o regex MARKUP em app/src/markup.ts; atualize este teste junto com o markup.ts"
    assert tuple(m.group(1).split("|")) == MARKUP_KINDS


def test_invalid_markup():
    assert invalid_markup("Mate {boss:X} e {foo:Y}") == ["{foo:Y}"]
    assert invalid_markup("{area:A} ok") == []
    assert invalid_markup("{boss:sem fim") != []


def test_tagged():
    assert tagged("Vá a {area:Clearfell} e {area:Mud Burrow}", "area") == ["Clearfell", "Mud Burrow"]
