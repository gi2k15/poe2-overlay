from poe2route.config import load_config
from poe2route.paths import pipeline_dir
from poe2route.sources import load_sources


def test_config_defaults():
    c = load_config()
    assert c.models["research"] == "claude-sonnet-5-5" and c.budget_usd_per_run == 5.0
    assert c.web_search["tool_type"] == "web_search_20250305"
    assert "domistae.github.io" in c.web_search["blocked_domains"]


def test_sources_have_license_and_domain():
    s = load_sources()
    assert list(s) == ["repoe", "wiki", "domistae", "web"]
    assert all(src.license for src in s.values())
    assert s["wiki"].license == "CC BY-NC-SA 3.0" and s["domistae"].acts == [1, 2, 3, 4]


def test_no_secret_in_repo_config():
    d = pipeline_dir()
    text = (d / "config.yaml").read_text() + (d / "sources.yaml").read_text()
    assert "sk-ant" not in text and "api_key" not in text.lower()
