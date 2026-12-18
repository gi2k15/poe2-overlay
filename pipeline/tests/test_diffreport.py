from poe2route.config import load_config
from poe2route.diffreport import RunSummary, act_lines, diff_act, is_large, render_pr_body
from poe2route.validate import Issue

cfg = load_config()


def act_with(texts, tips=()):
    return {
        "act": 1,
        "zones": [
            {
                "areaId": "1_1",
                "steps": [{"text": t} for t in texts],
                "tips": [{"text": t} for t in tips],
            }
        ],
    }


def summary(**kw):
    return RunSummary(game_version="0.4.0", **kw)


def test_act_lines_format():
    assert act_lines(act_with(["a"], ["t"])) == ["1_1 #1: a", "1_1 #1: dica: t"]
    assert act_lines(None) == []


def test_diff_counts():
    d = diff_act(act_with(["a", "b"]), act_with(["a", "c"]), 1)
    assert (d.added, d.removed, d.previous_total) == (1, 1, 2)


def test_first_generation_is_large():
    assert is_large([diff_act(None, act_with(["a"]), 1)], cfg)


def test_small_change_not_large():
    assert not is_large([diff_act(act_with(list("abcdefghij")), act_with(list("abcdefghiX")), 1)], cfg)


def test_ratio_triggers_large():
    assert is_large([diff_act(act_with(list("abcd")), act_with(list("abXY")), 1)], cfg)


def test_total_lines_triggers_large():
    old = act_with([f"o{i}" for i in range(100)])
    new = act_with([f"n{i}" for i in range(100)])
    big = diff_act(old, new, 1)
    assert is_large([big], cfg)
    assert is_large([diff_act(act_with(list("abcdefghij")), act_with(list("abcdefghiX")), 1)] * 1, cfg) is False


def test_pr_body_sections():
    body = render_pr_body(summary(failed={3: "max_tokens"}, deferred=[5, 6]), [diff_act(None, act_with(["a"]), 1)], True)
    assert "[!WARNING]" in body and "Ato 3: max_tokens" in body and "Atos adiados pelo teto: 5, 6" in body and "```diff" in body


def test_pr_body_details():
    s = summary(
        regenerated=[1],
        cost_total=1.234,
        cost_per_act={1: 1.234},
        searches=4,
        dropped_facts={1: 2},
        warnings=[Issue("warning", 1, "w", "algo estranho")],
    )
    body = render_pr_body(s, [diff_act(act_with(["a"]), act_with(["b"]), 1)], False)
    assert body.startswith("## Rota gerada para a versão 0.4.0")
    assert "[!WARNING]" not in body
    assert "US$ 1.23" in body and "4" in body and "algo estranho" in body
    assert "<summary>Ato 1: +1 −1</summary>" in body
    assert "sources" in body.strip().splitlines()[-1]
