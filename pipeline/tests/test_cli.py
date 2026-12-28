import json
import shutil
from pathlib import Path

import httpx
import pytest

from poe2route.check import CheckState
from poe2route.cli import main
from poe2route.fetch import Fetcher
from poe2route.issue import render_body
from poe2route.source_dates import load_seen

FIX = Path(__file__).parent / "fixtures"
REPO = Path(__file__).resolve().parents[2]
WORLD = json.loads((FIX / "world_areas.min.json").read_text(encoding="utf-8"))


URL = "https://www.poe2wiki.net/wiki/Act_1"
MAXROLL = "https://maxroll.gg/poe2/getting-started/path-of-exile-2-campaign-guide"
DATA_1 = "2026-12-01T00:00:00Z"
DATA_2 = "2026-12-20T00:00:00Z"


def make_fetcher(root, fail=False, date=DATA_1, asked=None, github=None, urls=None):
    quest = (FIX / "wiki_quest.txt").read_text(encoding="utf-8")
    rewards = (FIX / "wiki_rewards.txt").read_text(encoding="utf-8")
    dom = (FIX / "domistae_act.html").read_text(encoding="utf-8")

    def handler(req: httpx.Request) -> httpx.Response:
        url = str(req.url)
        if urls is not None:
            urls.append(url)
        if req.url.host == "api.github.com":
            return github or httpx.Response(403)
        if fail:
            return httpx.Response(500, text="erro")
        if "raw.githubusercontent.com" in url:
            return httpx.Response(200, text=dom)
        if url.endswith("world_areas.json"):
            return httpx.Response(200, json=WORLD)
        if "repoe-fork.github.io" in url:
            return httpx.Response(200, text="<html><title>RePoE - PoE2 version 1.0.0.5.2</title></html>")
        if req.url.host == "maxroll.gg":
            if asked is not None:
                asked.append(url)
            return httpx.Response(200, text=f'<meta property="article:modified_time" content="{date}"/>')
        if req.url.params.get("action") == "query":
            titles = req.url.params["titles"].split("|")
            if asked is not None:
                asked.extend(titles)
            pages = [{"title": t, "revisions": [{"timestamp": date}]} for t in titles]
            return httpx.Response(200, json={"query": {"pages": pages}})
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


def cite_wiki(route):
    route["acts"][0]["zones"][0]["steps"][0]["sources"].append(URL)


def test_sources_prints_never_reviewed_then_changed(env, monkeypatch, capsys):
    import poe2route.cli as cli
    put_route(env, cite_wiki)
    assert main(["sources"]) == 0
    assert f"mudou {URL}: nunca revisada → {DATA_1}" in capsys.readouterr().out
    assert main(["sources", "--mark-seen"]) == 0
    capsys.readouterr()
    assert main(["sources"]) == 0
    assert "mudou" not in capsys.readouterr().out
    monkeypatch.setattr(cli, "_build_fetcher", lambda r, c: make_fetcher(r, date=DATA_2))
    assert main(["sources"]) == 0
    assert f"mudou {URL}: {DATA_1} → {DATA_2}" in capsys.readouterr().out


def test_mark_seen_from_snapshot_keeps_dates_read_before_the_review(env, monkeypatch):
    import poe2route.cli as cli
    put_route(env, cite_wiki)
    snap = env / "pipeline/out/antes.json"
    assert main(["sources", "--out", str(snap)]) == 0
    assert json.loads(snap.read_text(encoding="utf-8"))[URL] == DATA_1
    new = "https://www.poe2wiki.net/wiki/Pagina_Nova"
    facts = env / "pipeline/state/facts"
    facts.mkdir(parents=True)
    (facts / "act-1.json").write_text(json.dumps([{"urls": [new]}]))
    asked = []
    monkeypatch.setattr(cli, "_build_fetcher", lambda r, c: make_fetcher(r, date=DATA_2, asked=asked))
    assert main(["sources", "--mark-seen", "--from", str(snap)]) == 0
    seen = load_seen(env / "pipeline/state/sources-seen.json")
    assert seen[URL] == DATA_1 and seen[new] == DATA_2
    assert asked == ["Pagina Nova"]


def test_sources_network_failure_exits_2_and_writes_nothing_seen(env, monkeypatch, capsys):
    import poe2route.cli as cli
    put_route(env, cite_wiki)
    monkeypatch.setattr(cli, "_build_fetcher", lambda r, c: make_fetcher(r, fail=True))
    assert main(["sources", "--mark-seen"]) == 2
    assert "falha poe2wiki.net:" in capsys.readouterr().out
    assert not (env / "pipeline/state/sources-seen.json").exists()


def test_sources_from_requires_mark_seen_and_existing_file(env, capsys):
    put_route(env, cite_wiki)
    with pytest.raises(SystemExit) as e:
        main(["sources", "--from", "x.json"])
    assert e.value.code == 2
    assert main(["sources", "--mark-seen", "--from", str(env / "nao.json")]) == 2
    assert "nao.json" in capsys.readouterr().err


def test_mark_seen_from_partial_snapshot_keeps_old_date_of_unread_url(env, monkeypatch):
    import poe2route.cli as cli
    put_route(env, cite_wiki)
    facts = env / "pipeline/state/facts"
    facts.mkdir(parents=True)
    (facts / "act-1.json").write_text(json.dumps([{"urls": [MAXROLL]}]))
    assert main(["sources", "--mark-seen"]) == 0

    def wiki_down(r, c):
        ok = make_fetcher(r, date=DATA_2)

        def handler(req):
            if req.url.host == "maxroll.gg":
                return httpx.Response(200, text=f'<meta property="article:modified_time" content="{DATA_2}"/>')
            return httpx.Response(403)

        return Fetcher(ok.cache_dir, "t", transport=httpx.MockTransport(handler), sleep=lambda s: None)

    monkeypatch.setattr(cli, "_build_fetcher", wiki_down)
    snap = env / "pipeline/out/antes.json"
    assert main(["sources", "--out", str(snap)]) == 2
    asked = []
    monkeypatch.setattr(cli, "_build_fetcher", lambda r, c: make_fetcher(r, date=DATA_2, asked=asked))
    assert main(["sources", "--mark-seen", "--from", str(snap)]) == 0
    seen = load_seen(env / "pipeline/state/sources-seen.json")
    assert seen[URL] == DATA_1 and seen[MAXROLL] == DATA_2
    assert asked == []


@pytest.mark.parametrize("content", ["{quebrado", "[]"])
@pytest.mark.parametrize("broken", ["seen", "from"])
def test_sources_invalid_json_exits_2_without_overwriting(env, capsys, broken, content):
    put_route(env, cite_wiki)
    seen = env / "pipeline/state/sources-seen.json"
    seen.parent.mkdir(parents=True, exist_ok=True)
    args = ["sources", "--mark-seen"]
    if broken == "seen":
        bad = seen
    else:
        bad = env / "antes.json"
        args += ["--from", str(bad)]
    bad.write_text(content)
    assert main(args) == 2
    err = capsys.readouterr().err
    assert "erro:" in err and bad.name in err and "JSON" in err
    assert bad.read_text() == content
    assert broken == "seen" or not seen.exists()


def test_check_network_down_counts_failures_and_exits_0(env, monkeypatch, capsys):
    import poe2route.cli as cli
    put_route(env, cite_wiki)
    monkeypatch.setattr(cli, "_build_fetcher", lambda r, c: make_fetcher(r, fail=True))
    monkeypatch.setattr(cli, "_gh", lambda args: pytest.fail("sem --issue não toca no GitHub"))
    state = env / "estado/state.json"
    assert main(["check", "--state", str(state)]) == 0
    assert main(["check", "--state", str(state)]) == 0
    saved = json.loads(state.read_text(encoding="utf-8"))
    assert saved["failures"]["poe2wiki.net"] == 2 and saved["findings"] == {}
    assert set(saved["failures"].values()) == {2}
    assert "falha poe2wiki.net" in capsys.readouterr().out


def test_check_with_issue_syncs_on_the_third_failure(env, monkeypatch, capsys):
    import poe2route.cli as cli
    put_route(env, cite_wiki)
    monkeypatch.setattr(cli, "_build_fetcher", lambda r, c: make_fetcher(r, fail=True))
    calls = []

    def gh(args):
        calls.append(args[:2])
        return "[]"

    monkeypatch.setattr(cli, "_gh", gh)
    state = env / "estado/state.json"
    state.parent.mkdir()
    state.write_text("{quebrado")  # estado inválido: recomeça do zero
    args = ["check", "--state", str(state), "--issue", "--assignee", "gi2k15"]
    assert main(args) == 0 and main(args) == 0
    assert ["issue", "create"] not in calls
    assert main(args) == 0
    assert calls[-1] == ["issue", "create"]
    assert "aviso: estado anterior inválido" in capsys.readouterr().err


def test_check_issue_requires_assignee(env, capsys):
    with pytest.raises(SystemExit) as e:
        main(["check", "--state", "x.json", "--issue"])
    assert e.value.code == 2 and "--assignee" in capsys.readouterr().err


def test_check_network_down_keeps_pending_finding_and_issue(env, monkeypatch):
    import poe2route.cli as cli
    put_route(env, cite_wiki)
    monkeypatch.setattr(cli, "_build_fetcher", lambda r, c: make_fetcher(r, fail=True))
    finding = f"mudou {URL}: {DATA_1} → {DATA_2}"
    prev = CheckState({"poe2wiki.net": [finding]}, {}, {})
    state = env / "estado/state.json"
    state.parent.mkdir()
    state.write_text(prev.to_json(), encoding="utf-8")
    issue = {"number": 7, "state": "OPEN", "body": render_body(prev)}
    calls = []

    def gh(args):
        calls.append(args)
        if args[:2] == ["issue", "edit"]:
            issue["body"] = args[-1]
        return json.dumps([issue]) if args[:2] == ["issue", "list"] else ""

    monkeypatch.setattr(cli, "_gh", gh)
    args = ["check", "--state", str(state), "--issue", "--assignee", "gi2k15"]
    assert main(args) == 0
    saved = CheckState.from_json(state.read_text(encoding="utf-8"))
    assert saved.findings == prev.findings and saved.failures["poe2wiki.net"] == 1
    assert [c[:2] for c in calls] == [["issue", "list"]]  # nem fecha nem reescreve
    assert main(args) == 0 and main(args) == 0  # na terceira, o corpo ganha as falhas
    assert [c[:2] for c in calls if c[1] != "list"] == [["issue", "edit"]]
    assert finding in issue["body"]


def add_layouts(route):
    route["layouts"] = {
        "sources": {"pol2": {
            "repo": "a/b", "commit": "0" * 40, "basePath": "x",
            "credit": "c", "license": "MIT", "outdated": True,
        }},
        "areas": {"G1_2": {"source": "pol2", "images": ["sumiu.png"]}},
    }


def use_github(monkeypatch, response, urls=None):
    import poe2route.cli as cli
    monkeypatch.setattr(cli, "_build_fetcher", lambda r, c: make_fetcher(r, github=response, urls=urls))


def test_validate_online_reports_missing_layout_file(env, monkeypatch, capsys):
    put_route(env, add_layouts)
    use_github(monkeypatch, httpx.Response(200, json={"tree": []}))
    assert main(["validate"]) == 1
    assert "x/sumiu.png" in capsys.readouterr().out


def test_validate_online_github_down_only_warns(env, monkeypatch, capsys):
    put_route(env)
    use_github(monkeypatch, httpx.Response(403))
    without = main(["validate"])
    capsys.readouterr()
    put_route(env, add_layouts)
    assert main(["validate"]) == without
    assert "árvore de layouts não conferida" in capsys.readouterr().out


@pytest.mark.parametrize("broken", [
    lambda layouts: layouts.pop("areas"),
    lambda layouts: layouts["areas"]["G1_2"].pop("images"),
])
def test_validate_online_prints_schema_errors_for_broken_layouts(env, capsys, broken):
    def mutate(route):
        add_layouts(route)
        broken(route["layouts"])
    put_route(env, mutate)
    assert main(["validate"]) == 1
    assert "schema: " in capsys.readouterr().out


def test_check_never_asks_for_the_layout_tree(env, monkeypatch):
    put_route(env, add_layouts)
    urls = []
    use_github(monkeypatch, httpx.Response(403), urls)
    assert main(["check", "--state", str(env / "estado/state.json")]) == 0
    assert urls and not [u for u in urls if "/git/trees/" in u]
