import httpx
import pytest

from poe2route.fetch import FetchError, Fetcher

UA = "poe2-overlay-pipeline/0.1 (+https://github.com/gi2k15/poe2-overlay)"


def make(tmp_path, handler):
    return Fetcher(tmp_path, UA, transport=httpx.MockTransport(handler), sleep=lambda s: None)


def test_get_text_caches_and_sends_user_agent(tmp_path):
    seen_ua = []

    def handler(request):
        seen_ua.append(request.headers["User-Agent"])
        return httpx.Response(200, text="ok")

    f = make(tmp_path, handler)
    assert f.cached_text("https://x.test/a") is None
    assert f.get_text("https://x.test/a") == "ok"
    assert seen_ua == [UA]
    assert f.cached_text("https://x.test/a") == "ok"


def test_get_text_retries_5xx_then_succeeds(tmp_path):
    calls = 0

    def handler(request):
        nonlocal calls
        calls += 1
        return httpx.Response(200, text="ok") if calls == 3 else httpx.Response(503)

    assert make(tmp_path, handler).get_text("https://x.test/a") == "ok"
    assert calls == 3


def test_get_text_timeout_exhausts_retries(tmp_path):
    calls = 0

    def handler(request):
        nonlocal calls
        calls += 1
        raise httpx.ReadTimeout("lento", request=request)

    with pytest.raises(FetchError):
        make(tmp_path, handler).get_text("https://x.test/a")
    assert calls == 3


def test_get_text_404_raises(tmp_path):
    f = make(tmp_path, lambda r: httpx.Response(404))
    with pytest.raises(FetchError):
        f.get_text("https://x.test/missing")


def test_get_json(tmp_path):
    f = make(tmp_path, lambda r: httpx.Response(200, json={"a": 1}))
    assert f.get_json("https://x.test/j", {"q": 1}) == {"a": 1}


def test_get_json_invalid_raises_and_clears_cache(tmp_path):
    f = make(tmp_path, lambda r: httpx.Response(200, text="<html>não é json"))
    with pytest.raises(FetchError, match="JSON"):
        f.get_json("https://x.test/j")
    assert f.cached_text("https://x.test/j") is None
