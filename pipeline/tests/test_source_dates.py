import json

import httpx
import pytest

from poe2route.fetch import Fetcher
from poe2route.source_dates import (
    GONE,
    SourceChange,
    changed_sources,
    fetch_source_dates,
    load_seen,
    mark_seen,
    watched_urls,
)

W = "https://www.poe2wiki.net/wiki/"
M = "https://maxroll.gg/poe2/getting-started/path-of-exile-2-campaign-guide"
TS = "2026-12-12T07:53:14Z"
M_TS = "2026-12-12T04:48:58+00:00"
HTML = (
    '<script>{"post_modified_unix":1796694270,"dateModified":"2020-01-01T00:00:00+00:00"}</script>'
    f'<meta property="article:modified_time" content="{M_TS}"/>'
)


def make(tmp_path, handler):
    return Fetcher(tmp_path, "t", transport=httpx.MockTransport(handler), sleep=lambda s: None)


def page(title, ts=TS):
    return {"title": title, "revisions": [{"timestamp": ts}]}


def wiki(query):
    return httpx.Response(200, json={"query": query})


def test_watched_urls_are_unique_and_skip_poe2db_and_repoe():
    route = {"acts": [{"zones": [{"steps": [{"sources": [W + "Act_1", "repoe", "https://poe2db.tw/us/Act_1"]}]}]}]}
    facts = {1: [{"urls": [W + "Act_1", M]}]}
    assert watched_urls(route, facts) == sorted([W + "Act_1", M])


def test_watched_urls_include_tips():
    route = {"acts": [{"zones": [{"steps": [], "tips": [{"sources": [W + "Keth"]}]}]}]}
    assert watched_urls(route, {}) == [W + "Keth"]


def test_wiki_dates_map_back_through_normalized_and_redirects(tmp_path):
    def handler(req):
        assert req.url.params["titles"] == "Act 1"
        assert req.url.params["redirects"] == "1"
        return wiki({
            "normalized": [{"from": "Act 1", "to": "Act 1"}],
            "redirects": [{"from": "Act 1", "to": "Act I"}],
            "pages": [page("Act I")],
        })

    r = fetch_source_dates(make(tmp_path, handler), [W + "Act_1"])
    assert r.dates == {W + "Act_1": TS} and r.failures == {}


def test_wiki_title_drops_fragment_and_unquotes(tmp_path):
    def handler(req):
        assert req.url.params["titles"] == "L'im the Impaler"
        return wiki({"pages": [page("L'im the Impaler")]})

    url = W + "L%27im_the_Impaler#Drops"
    assert fetch_source_dates(make(tmp_path, handler), [url]).dates == {url: TS}


def test_wiki_asks_at_most_50_titles_per_call(tmp_path):
    sizes = []

    def handler(req):
        titles = req.url.params["titles"].split("|")
        sizes.append(len(titles))
        return wiki({"pages": [page(t) for t in titles]})

    urls = [f"{W}P{i}" for i in range(63)]
    r = fetch_source_dates(make(tmp_path, handler), urls)
    assert sizes == [50, 13] and len(r.dates) == 63 and r.failures == {}


def test_removed_wiki_page_is_a_change_not_a_failure(tmp_path):
    f = make(tmp_path, lambda req: wiki({"pages": [{"title": "Act 1", "missing": True}]}))
    r = fetch_source_dates(f, [W + "Act_1"])
    assert r.dates == {W + "Act_1": GONE} and r.failures == {}


def test_page_without_revisions_nor_missing_is_failure(tmp_path):
    f = make(tmp_path, lambda req: wiki({"pages": [{"title": "Act 1"}]}))
    r = fetch_source_dates(f, [W + "Act_1"])
    assert r.dates == {} and set(r.failures) == {"poe2wiki.net"}


def test_maxroll_uses_only_the_article_meta(tmp_path):
    f = make(tmp_path, lambda req: httpx.Response(200, text=HTML))
    r = fetch_source_dates(f, [M])
    assert r.dates == {M: M_TS} and r.failures == {}


@pytest.mark.parametrize("resp", [
    httpx.Response(403),
    httpx.Response(200, text="<html>Just a moment...</html>"),
    httpx.Response(200, json=[]),
])
def test_blocked_or_useless_answer_is_failure(tmp_path, resp):
    r = fetch_source_dates(make(tmp_path, lambda req: resp), [W + "Act_1", M])
    assert r.dates == {} and set(r.failures) == {"poe2wiki.net", "maxroll.gg"}


def test_one_host_down_keeps_the_other(tmp_path):
    def handler(req):
        if req.url.host == "maxroll.gg":
            return httpx.Response(200, text=HTML)
        return httpx.Response(403)

    r = fetch_source_dates(make(tmp_path, handler), [W + "Act_1", M])
    assert M in r.dates and set(r.failures) == {"poe2wiki.net"}
    assert "403" in r.failures["poe2wiki.net"]


def test_changed_sources():
    seen = {"a": "1", "b": "1", "velha": "1"}
    assert changed_sources(seen, {"a": "1", "b": "2", "c": "3"}) == [
        SourceChange("b", "1", "2"), SourceChange("c", None, "3")]


def test_mark_seen_keeps_old_date_when_unread_and_drops_uncited(tmp_path):
    p = tmp_path / "sources-seen.json"
    p.write_text(json.dumps({"a": "1", "velha": "1"}))
    mark_seen(p, ["a", "b"], {"b": "2"})
    assert load_seen(p) == {"a": "1", "b": "2"}
    assert p.read_text(encoding="utf-8") == '{\n  "a": "1",\n  "b": "2"\n}\n'
    assert list(tmp_path.iterdir()) == [p]


def test_mark_seen_without_any_date_does_not_create_file(tmp_path):
    p = tmp_path / "sources-seen.json"
    mark_seen(p, ["a"], {})
    assert not p.exists()


def test_revision_without_timestamp_is_failure(tmp_path):
    f = make(tmp_path, lambda req: wiki({"pages": [{"title": "Act 1", "revisions": [{}]}]}))
    r = fetch_source_dates(f, [W + "Act_1"])
    assert r.dates == {} and set(r.failures) == {"poe2wiki.net"}
