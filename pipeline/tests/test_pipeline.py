import dataclasses
import json
import shutil
from pathlib import Path

import httpx
import pytest

from poe2route.cli import main
from poe2route.config import load_config
from poe2route.fetch import FetchError, Fetcher
from poe2route.llm import FakeClient
from poe2route.pipeline import run_pipeline
from poe2route.prompts import PROMPT_VERSION
from poe2route.snapshot import collect_bundles, part_hashes
from poe2route.sources import load_sources
from poe2route.state import ActState, load_state, save_state

from helpers import fact, record_resp, search_block_resp, text_resp

FIX = Path(__file__).parent / "fixtures"
REPO = Path(__file__).resolve().parents[2]
WORLD = json.loads((FIX / "world_areas.min.json").read_text(encoding="utf-8"))
ROUTE_VALID = json.loads((FIX / "route_valid.json").read_text(encoding="utf-8"))
URLS = {1: ["https://a.example/x", "https://b.example/y"], 2: ["https://b.example/y", "https://c.example/z"]}
NOW = "2026-12-17T00:00:00Z"


def draft_for(act):
    a = next(x for x in ROUTE_VALID["acts"] if x["act"] == act)
    return {"zones": a["zones"], "excluded": []}


def fake_for_act(act, writer_stop="end_turn"):
    urls = URLS[act]
    return [
        search_block_resp(urls, stop="pause_turn"),
        record_resp([fact("Fato um inventado.", urls), fact("Fato dois inventado.", urls)], stop="tool_use"),
        text_resp("fim", stop="end_turn"),
        text_resp(json.dumps(draft_for(act)), stop=writer_stop),
    ]


def fake_for_act1():
    return FakeClient(fake_for_act(1))


def make_fetcher(root, fail_wiki=False):
    quest = (FIX / "wiki_quest.txt").read_text(encoding="utf-8")
    rewards = (FIX / "wiki_rewards.txt").read_text(encoding="utf-8")
    dom = (FIX / "domistae_act.html").read_text(encoding="utf-8")

    def handler(req: httpx.Request) -> httpx.Response:
        url = str(req.url)
        if "raw.githubusercontent.com" in url:
            return httpx.Response(200, text=dom)
        if url.endswith("world_areas.json"):
            return httpx.Response(200, json=WORLD)
        if "repoe-fork.github.io" in url:
            return httpx.Response(200, text="<html><title>RePoE - PoE2 version 1.0.0.5.2</title></html>")
        if fail_wiki:
            return httpx.Response(500, text="erro")
        page = req.url.params["page"]
        text = {"Quest": quest, "List of quest rewards": rewards}.get(page, f"Texto de {page}")
        return httpx.Response(200, json={"parse": {"wikitext": {"*": text}}})

    return Fetcher(root / "pipeline/.cache/http", "t", transport=httpx.MockTransport(handler), sleep=lambda s: None)


@pytest.fixture
def env(tmp_path, monkeypatch):
    root = tmp_path / "repo"
    (root / "pipeline").mkdir(parents=True)
    shutil.copytree(REPO / "contract", root / "contract")
    shutil.copytree(REPO / "data", root / "data")
    for f in ("config.yaml", "sources.yaml"):
        shutil.copy(REPO / "pipeline" / f, root / "pipeline" / f)
    monkeypatch.setenv("POE2ROUTE_ROOT", str(root))
    return root


def cfg_of(root):
    return load_config(root / "pipeline/config.yaml")


def run(root, fetcher, client, acts=frozenset(), force=False, dry=False, now=NOW, cfg=None):
    return run_pipeline(root, cfg or cfg_of(root), fetcher, client, set(acts), force, dry, now)


def seed_state(root, fetcher, acts):
    bundles = collect_bundles(fetcher, load_sources(root / "pipeline/sources.yaml"), WORLD)
    path = root / "pipeline/state/state.json"
    st = load_state(path)
    for a in acts:
        st.acts[a] = ActState(part_hashes(bundles[a]), PROMPT_VERSION, NOW, "claude-sonnet-5-5")
    save_state(st, path)


def snapshot_dirs(root):
    out = {}
    for d in ("data", "pipeline/state", "pipeline/out"):
        for p in sorted((root / d).rglob("*")) if (root / d).exists() else []:
            if p.is_file():
                out[str(p.relative_to(root))] = p.read_bytes()
    return out


def test_end_to_end_first_run_writes_everything(env):
    f = make_fetcher(env)
    res = run(env, f, fake_for_act1(), {1})
    assert res.changed and res.large and not res.errors
    route = json.loads((env / "data/route.json").read_text())
    assert route["acts"][0]["act"] == 1 and route["gameVersion"] == "1.0.0.5.2"
    assert route["generatedAt"] == NOW
    assert (env / "pipeline/state/facts/act-1.json").exists()
    assert load_state(env / "pipeline/state/state.json").acts[1].hashes
    assert (env / "pipeline/out/pr-body.md").exists() and (env / "pipeline/out/report.md").exists()
    assert json.loads((env / "pipeline/out/meta.json").read_text())["changed"] is True


def test_second_run_without_changes_calls_nothing(env):
    f = make_fetcher(env)
    run(env, f, fake_for_act1(), {1})
    seed_state(env, f, {2, 3, 4, 5, 6})
    fake2 = FakeClient([])
    res = run(env, f, fake2, set(), now="2026-12-18T00:00:00Z")
    assert not res.changed and fake2.calls == []
    assert json.loads((env / "pipeline/out/meta.json").read_text())["changed"] is False


def test_fetch_failure_aborts_before_llm(env):
    before = (env / "data/route.json").read_bytes()
    fake = FakeClient([])
    with pytest.raises(FetchError):
        run(env, make_fetcher(env, fail_wiki=True), fake, {1})
    assert fake.calls == []
    assert (env / "data/route.json").read_bytes() == before
    assert not (env / "pipeline/state").exists() and not (env / "pipeline/out").exists()


def test_failed_act_keeps_previous_version(env):
    before = (env / "data/route.json").read_bytes()
    fake = FakeClient(fake_for_act(1, writer_stop="max_tokens"))
    res = run(env, make_fetcher(env), fake, {1})
    assert list(res.summary.failed) == [1] and "max_tokens" in res.summary.failed[1]
    assert (env / "data/route.json").read_bytes() == before
    assert 1 not in load_state(env / "pipeline/state/state.json").acts
    body = (env / "pipeline/out/pr-body.md").read_text(encoding="utf-8")
    assert "max_tokens" in body


def test_malformed_draft_fails_only_that_act(env):
    before = (env / "data/route.json").read_bytes()
    urls = URLS[1]
    fake = FakeClient([
        search_block_resp(urls, stop="pause_turn"),
        record_resp([fact("Fato um inventado.", urls), fact("Fato dois inventado.", urls)], stop="tool_use"),
        text_resp("fim", stop="end_turn"),
        text_resp("{}", stop="end_turn"),
    ])
    res = run(env, make_fetcher(env), fake, {1})
    assert 1 in res.summary.failed and "rascunho malformado" in res.summary.failed[1]
    assert (env / "data/route.json").read_bytes() == before


def test_cli_acts_not_integer_is_clean_error(env, capsys):
    with pytest.raises(SystemExit) as e:
        main(["run", "--acts", "x"])
    assert e.value.code == 2
    assert "--acts" in capsys.readouterr().err


def test_cli_validate_without_route_exits_1(env, capsys):
    (env / "data/route.json").unlink()
    assert main(["validate"]) == 1
    assert "route.json" in capsys.readouterr().err


def test_cli_run_fetch_error_exits_2(env, monkeypatch, capsys):
    import poe2route.cli as cli
    monkeypatch.setattr(cli, "_build_deps", lambda root, cfg, dry: (make_fetcher(root, fail_wiki=True), FakeClient([])))
    assert main(["run", "--acts", "1"]) == 2
    assert "erro de coleta" in capsys.readouterr().err


def test_cli_run_success_writes_github_output(env, monkeypatch, tmp_path, capsys):
    import poe2route.cli as cli
    gh = tmp_path / "gh_output"
    monkeypatch.setenv("GITHUB_OUTPUT", str(gh))
    monkeypatch.setattr(cli, "_build_deps", lambda root, cfg, dry: (make_fetcher(root), fake_for_act1()))
    assert main(["run", "--acts", "1"]) == 0
    text = gh.read_text()
    assert "changed=true" in text and "large=true" in text


def test_old_act_failing_new_rules_is_warning(env):
    f = make_fetcher(env)
    run(env, f, fake_for_act1(), {1})
    seed_state(env, f, {3, 4, 5, 6})
    p = env / "data/route.json"
    route = json.loads(p.read_text())
    route["acts"][0]["zones"][0]["steps"][0]["text"] = "Vá para {area:Lugar Inexistente}."
    p.write_text(json.dumps(route, ensure_ascii=False, indent=2) + "\n")
    res = run(env, f, FakeClient(fake_for_act(2)), {2}, now="2026-12-18T00:00:00Z")
    assert not res.errors
    assert any(w.act == 1 and "Lugar Inexistente" in w.message for w in res.summary.warnings)
    assert [a["act"] for a in json.loads(p.read_text())["acts"]] == [1, 2]


def test_budget_defers_remaining_acts(env):
    before = (env / "data/route.json").read_bytes()
    cfg = dataclasses.replace(cfg_of(env), budget_usd_per_run=0.5, estimated_usd_per_act=0.8)
    fake = FakeClient([])
    res = run(env, make_fetcher(env), fake, {1, 2}, cfg=cfg)
    assert res.summary.deferred == [1, 2] and fake.calls == []
    assert (env / "data/route.json").read_bytes() == before


def test_dry_run_writes_nothing(env):
    before = snapshot_dirs(env)
    res = run(env, make_fetcher(env), None, {1}, dry=True)
    assert res.summary.regenerated == [1]
    assert snapshot_dirs(env) == before


def test_cli_validate_sample_route_is_noop(env, capsys):
    assert main(["validate", "--offline"]) == 0
    assert "rota de exemplo" in capsys.readouterr().out


def test_cli_validate_reports_errors(env, capsys):
    route = json.loads((FIX / "route_valid.json").read_text())
    route["acts"][0]["zones"][0]["steps"][0]["text"] = "Vá para {area:Lugar Inexistente}."
    (env / "data/route.json").write_text(json.dumps(route, ensure_ascii=False))
    assert main(["validate", "--offline"]) == 1
