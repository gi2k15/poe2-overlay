import importlib.util
from pathlib import Path

import pytest

_spec = importlib.util.spec_from_file_location(
    "update_guides", Path(__file__).resolve().parents[2] / "scripts" / "update_guides.py"
)
ug = importlib.util.module_from_spec(_spec)
_spec.loader.exec_module(ug)


def area(i, name="A", act=1, **kw):
    return {"id": i, "name": name, "act": act, "level": 1, "isTown": False, "hasWaypoint": False, **kw}


def test_diff_areas_added_removed_changed():
    old = [area("G1_1"), area("G1_2", "Old"), area("G1_3")]
    new = [area("G1_1"), area("G1_2", "New", level=5), area("G1_4", "Fresh")]
    d = ug.diff_areas(old, new)
    assert "+ G1_4 (Fresh, ato 1)" in d
    assert "- G1_3 (A, ato 1)" in d
    assert any(x.startswith("~ G1_2") and "'Old' → 'New'" in x and "level: 1 → 5" in x for x in d)
    assert len(d) == 3


def test_diff_areas_identical_is_empty():
    assert ug.diff_areas([area("G1_1")], [area("G1_1")]) == []


def test_problems_ignores_expected_reward_warning():
    out = "warning [ato 5] Ato 5 sem tabela de recompensas na wiki; recompensas não conferidas\n" \
          "error [ato 2] área G2_99 não existe em areas.json\nwarning [ato 3] algo novo"
    assert ug.problems(out) == ["error [ato 2] área G2_99 não existe em areas.json", "warning [ato 3] algo novo"]


def test_prompt_forbids_commit_and_api_files():
    p = ug.build_prompt("rel")
    assert "NÃO faça commit" in p and "data/areas.json" in p and "rel" in p


def test_problems_ignores_unchecked_layout_tree():
    assert ug.problems("warning [layouts] árvore de layouts não conferida: x") == []


def test_layout_report_compares_with_the_pinned_commit():
    pinned = "4fb0749" + "0" * 33
    layouts = {"sources": {
        "pol2": {"repo": "a/pol", "commit": pinned, "basePath": "assets/Layout Images/poe2"},
        "exile-ui": {"repo": "b/exile", "commit": "2" * 40, "basePath": "zones 2"},
    }}
    urls = []

    def commit(sha, date):
        return [{"sha": sha, "commit": {"committer": {"date": date + "T10:00:00Z"}}}]

    def getter(pol2_head):
        def get(url):
            urls.append(url)
            if "/a/pol/" in url:
                return commit("old", "2026-05-28") if pinned in url else pol2_head
            return commit("same", "2026-06-01")
        return get

    out = ug.layout_report(layouts, getter(commit("old", "2026-05-28")))
    assert len(out) == 2 and all("sem imagens novas" in l for l in out)
    assert any("path=zones%202" in u and "sha=layouts_2" in u for u in urls)
    assert "https://api.github.com/repos/a/pol/commits?per_page=1&path=assets/Layout%20Images/poe2" in urls

    out = ug.layout_report(layouts, getter(commit("new", "2026-12-20")))
    assert "mais novas" in out[0] and "2026-12-20" in out[0] and "4fb0749" in out[0]
    assert "sem imagens novas" in out[1]

    def down(url):
        raise OSError("sem rede")

    assert all("não deu para consultar" in l for l in ug.layout_report(layouts, down))
    assert ug.layout_report(None) == ["a rota não tem layouts"]


def test_prompt_forbids_touching_layouts():
    assert 'Não mexa em "layouts".' in ug.build_prompt("rel")


ROUTE = '{\n  "gameVersion": "1",\n  "generatedAt": "2026-12-18T00:00:00Z",\n  "acts": []\n}\n'


def test_stamp_generated_at_when_route_changed(tmp_path):
    p = tmp_path / "route.json"
    p.write_text(ROUTE.replace('"acts": []', '"acts": [1]'), encoding="utf-8")
    assert ug.stamp_generated_at(p, ROUTE, now="2026-12-19T10:00:00Z")
    assert p.read_text(encoding="utf-8") == ROUTE.replace('"acts": []', '"acts": [1]').replace(
        "2026-12-18T00:00:00Z", "2026-12-19T10:00:00Z"
    )


def test_stamp_generated_at_unchanged_route_is_untouched(tmp_path):
    p = tmp_path / "route.json"
    p.write_text(ROUTE, encoding="utf-8")
    assert not ug.stamp_generated_at(p, ROUTE, now="2026-12-19T10:00:00Z")
    assert p.read_text(encoding="utf-8") == ROUTE


def test_stamp_generated_at_ignores_only_date_change(tmp_path):
    p = tmp_path / "route.json"
    p.write_text(ROUTE.replace("2026-12-18", "2026-12-17"), encoding="utf-8")
    assert not ug.stamp_generated_at(p, ROUTE, now="2026-12-19T10:00:00Z")


def test_stamp_game_version_changes_only_that_field(tmp_path):
    p = tmp_path / "route.json"
    p.write_text(ROUTE, encoding="utf-8")
    assert ug.stamp_game_version(p, "1.0.1.2.2")
    assert p.read_text(encoding="utf-8") == ROUTE.replace('"gameVersion": "1"', '"gameVersion": "1.0.1.2.2"')
    assert not ug.stamp_game_version(p, "1.0.1.2.2")


def test_stamp_game_version_ignores_unknown_version(tmp_path):
    p = tmp_path / "route.json"
    p.write_text(ROUTE, encoding="utf-8")
    assert not ug.stamp_game_version(p, "?")
    assert p.read_text(encoding="utf-8") == ROUTE


def _run_main(monkeypatch, tmp_path, *args, validate_code=0, sources_out="", sources_code=0, calls=None,
              claude_code=0, which=lambda name: name):
    data = tmp_path / "data"
    data.mkdir()
    (data / "route.json").write_text(ROUTE, encoding="utf-8")
    (data / "areas.json").write_text("[]", encoding="utf-8")
    monkeypatch.setattr(ug, "ROOT", tmp_path)
    monkeypatch.setattr(ug, "DATA", data)
    monkeypatch.setattr(ug, "layout_report", lambda *a: [])
    monkeypatch.setattr(ug.shutil, "which", which)
    calls = [] if calls is None else calls

    def run(cmd):
        calls.append(cmd)
        if "sources" in cmd:
            return sources_code, sources_out
        return (0, "Versão do jogo: 2") if cmd[-1] == "areas" else (validate_code, "")

    monkeypatch.setattr(ug, "run", run)
    # nunca chama o `claude` de verdade
    def claude(cmd, **kw):
        calls.append(cmd)
        return ug.subprocess.CompletedProcess(cmd, claude_code)

    monkeypatch.setattr(ug.subprocess, "run", claude)
    monkeypatch.setattr(ug.sys, "argv", ["update-guides", *args])
    ug.main()
    return (data / "route.json").read_text(encoding="utf-8")


def test_clean_patch_registers_the_new_version(monkeypatch, tmp_path):
    after = _run_main(monkeypatch, tmp_path)
    assert '"gameVersion": "2"' in after
    assert "2026-12-18T00:00:00Z" not in after


def test_check_only_does_not_touch_the_route(monkeypatch, tmp_path):
    assert _run_main(monkeypatch, tmp_path, "--check-only") == ROUTE


def test_route_with_errors_keeps_the_old_version(monkeypatch, tmp_path):
    assert _run_main(monkeypatch, tmp_path, "--no-claude", validate_code=1) == ROUTE


CHANGED = "mudou https://www.poe2wiki.net/wiki/Act_1: a → b"


def _marks(calls):
    return [c for c in calls if "--mark-seen" in c]


def _claude(calls):
    return [c for c in calls if c[0] == "claude"]


def _report(tmp_path):
    return (tmp_path / "pipeline" / "out" / "update-report.md").read_text(encoding="utf-8")


def test_source_dates_are_read_first(monkeypatch, tmp_path):
    calls = []
    _run_main(monkeypatch, tmp_path, calls=calls)
    now = str(tmp_path / "pipeline" / "out" / "sources-now.json")
    assert calls[0][-3:] == ["sources", "--out", now]


def test_changed_source_is_reported_and_reviewed(monkeypatch, tmp_path):
    calls = []
    _run_main(monkeypatch, tmp_path, sources_out=CHANGED, calls=calls)
    report = _report(tmp_path)
    assert "Fontes mudadas desde a última revisão" in report and CHANGED in report
    assert len(_claude(calls)) == 1
    assert CHANGED in _claude(calls)[0][2]


def test_prompt_limits_review_of_changed_sources():
    p = ug.build_prompt("rel")
    assert "Fontes mudadas" in p and "pipeline/state/sources-seen.json" in p


def test_valid_route_marks_sources_seen(monkeypatch, tmp_path):
    calls = []
    _run_main(monkeypatch, tmp_path, calls=calls)
    now = str(tmp_path / "pipeline" / "out" / "sources-now.json")
    assert [c[-4:] for c in _marks(calls)] == [["sources", "--mark-seen", "--from", now]]


def test_review_by_claude_marks_sources_seen(monkeypatch, tmp_path):
    calls = []
    _run_main(monkeypatch, tmp_path, sources_out=CHANGED, calls=calls)
    assert len(_marks(calls)) == 1
    assert calls.index(_marks(calls)[0]) > calls.index(_claude(calls)[0])


def test_invalid_route_does_not_mark(monkeypatch, tmp_path):
    calls = []
    _run_main(monkeypatch, tmp_path, validate_code=1, calls=calls)
    assert _claude(calls) and not _marks(calls)


def test_check_only_does_not_mark(monkeypatch, tmp_path):
    for i, out in enumerate(("", CHANGED)):
        calls = []
        (tmp_path / str(i)).mkdir()
        _run_main(monkeypatch, tmp_path / str(i), "--check-only", sources_out=out, calls=calls)
        assert not _marks(calls)


def test_no_claude_marks_when_valid(monkeypatch, tmp_path):
    calls = []
    _run_main(monkeypatch, tmp_path, "--no-claude", sources_out=CHANGED, calls=calls)
    assert len(_marks(calls)) == 1 and not _claude(calls)


def test_source_failure_does_not_stop_the_update(monkeypatch, tmp_path):
    calls = []
    after = _run_main(monkeypatch, tmp_path, sources_out="falha maxroll.gg: HTTP 503",
                      sources_code=2, calls=calls)
    assert "não deu para consultar maxroll.gg: HTTP 503" in _report(tmp_path)
    assert '"gameVersion": "2"' in after
    assert not _claude(calls)


def test_missing_claude_keeps_changed_sources_pending(monkeypatch, tmp_path, capsys):
    calls = []
    _run_main(monkeypatch, tmp_path, sources_out=CHANGED, calls=calls,
              which=lambda name: None if name == "claude" else name)
    assert not _marks(calls)
    assert "continuam pendentes" in capsys.readouterr().err


def test_failed_claude_keeps_changed_sources_pending(monkeypatch, tmp_path, capsys):
    calls = []
    _run_main(monkeypatch, tmp_path, sources_out=CHANGED, calls=calls, claude_code=1)
    assert _claude(calls) and not _marks(calls)
    assert "continuam pendentes" in capsys.readouterr().err


@pytest.mark.parametrize("route_version", ["1", "2"])  # com e sem mudança de versão do jogo
def test_source_failure_is_not_reported_as_up_to_date(monkeypatch, tmp_path, capsys, route_version):
    monkeypatch.setitem(globals(), "ROUTE", ROUTE.replace('"gameVersion": "1"', f'"gameVersion": "{route_version}"'))
    _run_main(monkeypatch, tmp_path, sources_out="falha maxroll.gg: HTTP 503", sources_code=2)
    out = capsys.readouterr().out
    assert "os guias estão em dia" not in out
    assert "Fontes mudadas desde a última revisão: 0" not in out
    assert "Não deu para consultar as fontes" in out
