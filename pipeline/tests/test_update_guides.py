import importlib.util
from pathlib import Path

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
