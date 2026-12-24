import json

import pytest

from poe2route.check import CheckState
from poe2route.issue import LABEL, TITLE, Existing, decide, render_body, sync

PENDING = CheckState({"areas": ["+ G1_9 (Nova, ato 1)"]}, {}, {})
CLEAR = CheckState({}, {}, {})
ONE_FAILURE = CheckState({}, {"maxroll.gg": 1}, {"maxroll.gg": "HTTP 403"})


@pytest.mark.parametrize("state,existing,action", [
    (PENDING, None, "create"),
    (PENDING, Existing(7, False, "x"), "reopen"),
    (PENDING, Existing(7, True, "outro texto"), "update"),
    (PENDING, Existing(7, True, render_body(PENDING).replace("\n", "\r\n") + "\n"), "none"),
    (CLEAR, Existing(7, True, "x"), "close"),
    (CLEAR, Existing(7, False, "x"), "none"),
    (CLEAR, None, "none"),
    (ONE_FAILURE, Existing(7, True, "x"), "none"),  # não fecha sem ter conseguido conferir
    (ONE_FAILURE, None, "none"),
])
def test_decide(state, existing, action):
    assert decide(state, existing) == action


def test_body_has_changes_command_and_no_live_mentions():
    s = CheckState({"areas": ["+ G1_9 (@alguem ``` x, ato 1)"]}, {}, {})
    b = render_body(s)
    assert "scripts/update-guides" in b
    assert b.count("```") == 2  # tudo dentro de um bloco de código, que o texto não fecha
    assert b.index("```") < b.index("@alguem") < b.rindex("```")


def test_body_explains_repeated_failures():
    b = render_body(CheckState({}, {"maxroll.gg": 3}, {"maxroll.gg": "HTTP 403"}))
    assert "maxroll.gg" in b and "3" in b and "HTTP 403" in b


def test_body_does_not_change_while_the_same_source_keeps_failing():
    bodies = {
        render_body(CheckState({}, {"maxroll.gg": n}, {"maxroll.gg": "HTTP 403"})) for n in (3, 4, 30)
    }
    assert len(bodies) == 1


def test_body_is_bounded():
    big = CheckState(
        {name: ["x" * 500] * 5000 for name in ("areas", "rota", "poe2wiki.net", "maxroll.gg")},
        {}, {},
    )
    b = render_body(big)
    assert len(b) < 60000 and "e mais 4920" in b


class FakeGh:
    def __init__(self, issues=()):
        self.issues = list(issues)
        self.calls: list[list[str]] = []

    def __call__(self, args: list[str]) -> str:
        self.calls.append(args)
        return json.dumps(self.issues) if args[:2] == ["issue", "list"] else ""


def test_create_assigns_and_labels():
    gh = FakeGh()
    assert sync(PENDING, "gi2k15", gh) == "create"
    assert gh.calls[0] == [
        "issue", "list", "--label", LABEL, "--state", "all", "--limit", "1",
        "--json", "number,state,body",
    ]
    assert gh.calls[1][:3] == ["label", "create", LABEL] and "--force" in gh.calls[1]
    assert gh.calls[-1] == [
        "issue", "create", "--title", TITLE, "--body", render_body(PENDING),
        "--label", LABEL, "--assignee", "gi2k15",
    ]


@pytest.mark.parametrize("state,issue_state,action,writes", [
    (PENDING, "CLOSED", "reopen", [
        ["issue", "edit", "7", "--body", render_body(PENDING)],
        ["issue", "reopen", "7"],
    ]),
    (PENDING, "OPEN", "update", [["issue", "edit", "7", "--body", render_body(PENDING)]]),
    (CLEAR, "OPEN", "close", [["issue", "close", "7"]]),
    (CLEAR, "CLOSED", "none", []),
])
def test_sync_on_existing_issue(state, issue_state, action, writes):
    gh = FakeGh([{"number": 7, "state": issue_state, "body": "x"}])
    assert sync(state, "gi2k15", gh) == action
    assert gh.calls[1:] == writes
