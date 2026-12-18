import json
import shutil
from pathlib import Path

import httpx
import pytest

from poe2route.cli import main
from poe2route.fetch import Fetcher

FIX = Path(__file__).parent / "fixtures"
REPO = Path(__file__).resolve().parents[2]
WORLD = json.loads((FIX / "world_areas.min.json").read_text(encoding="utf-8"))


def make_fetcher(root, fail=False):
    quest = (FIX / "wiki_quest.txt").read_text(encoding="utf-8")
    rewards = (FIX / "wiki_rewards.txt").read_text(encoding="utf-8")
    dom = (FIX / "domistae_act.html").read_text(encoding="utf-8")

    def handler(req: httpx.Request) -> httpx.Response:
        url = str(req.url)
        if fail:
            return httpx.Response(500, text="erro")
        if "raw.githubusercontent.com" in url:
            return httpx.Response(200, text=dom)
        if url.endswith("world_areas.json"):
            return httpx.Response(200, json=WORLD)
        if "repoe-fork.github.io" in url:
            return httpx.Response(200, text="<html><title>RePoE - PoE2 version 1.0.0.5.2</title></html>")
        page = req.url.params["page"]
        text = {"Quest": quest, "List of quest rewards": rewards}.get(page, f"Texto de {page}")
        return httpx.Response(200, json={"parse": {"wikitext": {"*": text}}})

    return Fetcher(root / "pipeline/.cache/http", "t", transport=httpx.MockTransport(handler), sleep=lambda s: None)


@pytest.fixture
def env(tmp_path, monkeypatch):
    import poe2route.cli as cli
    root = tmp_path / "repo"
    (root / "pipeline").mkdir(parents=True)
    shutil.copytree(REPO / "contract", root / "contract")
    shutil.copytree(REPO / "data", root / "data")
    for f in ("config.yaml", "sources.yaml"):
        shutil.copy(REPO / "pipeline" / f, root / "pipeline" / f)
    monkeypatch.setenv("POE2ROUTE_ROOT", str(root))
    monkeypatch.setattr(cli, "_build_fetcher", lambda r, c: make_fetcher(r))
    return root


def put_route(root, mutate=None):
    route = json.loads((FIX / "route_valid.json").read_text())
    if mutate:
        mutate(route)
    (root / "data/route.json").write_text(json.dumps(route, ensure_ascii=False))


def test_areas_writes_file_and_prints(env, capsys):
    assert main(["areas"]) == 0
    out = capsys.readouterr().out
    assert "1.0.0.5.2" in out and "Ato 1:" in out
    text = (env / "data/areas.json").read_text(encoding="utf-8")
    assert text.endswith("]\n") and json.loads(text)[0]["act"] == 1


def test_areas_dry_run_writes_nothing(env):
    before = (env / "data/areas.json").read_bytes()
    assert main(["areas", "--dry-run"]) == 0
    assert (env / "data/areas.json").read_bytes() == before


def test_areas_fetch_error_exits_2(env, monkeypatch, capsys):
    import poe2route.cli as cli
    monkeypatch.setattr(cli, "_build_fetcher", lambda r, c: make_fetcher(r, fail=True))
    assert main(["areas"]) == 2
    assert "erro de coleta" in capsys.readouterr().err


def test_areas_bad_index_exits_2(env, monkeypatch, capsys):
    import poe2route.cli as cli

    def handler(req):
        if str(req.url).endswith(".json"):
            return httpx.Response(200, json=WORLD)
        return httpx.Response(200, text="<html></html>")
    f = Fetcher(env / "pipeline/.cache/http", "t", transport=httpx.MockTransport(handler), sleep=lambda s: None)
    monkeypatch.setattr(cli, "_build_fetcher", lambda r, c: f)
    assert main(["areas"]) == 2
    assert "RePoE" in capsys.readouterr().err


def test_acts_not_integer_is_clean_error(env, capsys):
    with pytest.raises(SystemExit) as e:
        main(["validate", "--acts", "x"])
    assert e.value.code == 2 and "--acts" in capsys.readouterr().err


def test_validate_without_route_exits_1(env, capsys):
    (env / "data/route.json").unlink()
    assert main(["validate"]) == 1
    assert "route.json" in capsys.readouterr().err


def test_validate_sample_route_is_noop(env, capsys):
    shutil.copy(REPO / "app/src-tauri/tests/fixtures/route-sample.json", env / "data/route.json")
    assert main(["validate", "--offline"]) == 0
    assert "rota de exemplo" in capsys.readouterr().out


def bad_text(route):
    route["acts"][0]["zones"][0]["steps"][0]["text"] = "Vá para {area:Lugar Inexistente}."


def test_validate_offline_reports_errors(env):
    put_route(env, bad_text)
    assert main(["validate", "--offline"]) == 1


def test_validate_online_uses_fetcher_and_reports_errors(env, capsys):
    put_route(env, bad_text)
    assert main(["validate"]) == 1
    assert "Lugar Inexistente" in capsys.readouterr().out


def test_validate_online_fetch_error_exits_2(env, monkeypatch):
    import poe2route.cli as cli
    put_route(env)
    monkeypatch.setattr(cli, "_build_fetcher", lambda r, c: make_fetcher(r, fail=True))
    assert main(["validate"]) == 2


def test_validate_acts_filter_skips_broken_act(env):
    def mutate(route):
        bad_text(route)
    put_route(env, mutate)
    assert main(["validate", "--offline", "--acts", "2"]) != 2
    assert main(["validate", "--offline", "--acts", "1"]) == 1
