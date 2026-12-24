"""Conferência das fontes e estado guardado entre execuções.

Falha de consulta nunca conta como mudança: a fonte fica com os achados anteriores e
só vira aviso depois de FAILURES_TO_WARN conferências seguidas sem resposta útil.
"""
from __future__ import annotations

import json
from dataclasses import asdict, dataclass
from pathlib import Path

from . import paths
from .areas import WORLD_URL, build_areas, diff_areas
from .fetch import FetchError, Fetcher
from .online import load_facts, validate_online
from .source_dates import WATCHED, changed_sources, fetch_source_dates, load_seen, watched_urls
from .validate import EXPECTED_WARNING, domain_of_url

FAILURES_TO_WARN = 3


@dataclass
class CheckResult:
    findings: list[str]
    error: str | None = None


@dataclass
class CheckState:
    findings: dict[str, list[str]]
    failures: dict[str, int]
    errors: dict[str, str]

    def to_json(self) -> str:
        return json.dumps(asdict(self), ensure_ascii=False, indent=2, sort_keys=True) + "\n"

    @classmethod
    def from_json(cls, text: str) -> CheckState | None:
        """None se o texto não for um estado válido."""
        try:
            data = json.loads(text)
            state = cls(data["findings"], data["failures"], data["errors"])
            valid = (
                all(
                    isinstance(v, list) and all(isinstance(s, str) for s in v)
                    for v in state.findings.values()
                )
                and all(isinstance(v, int) for v in state.failures.values())
                and all(isinstance(v, str) for v in state.errors.values())
            )
        except (ValueError, KeyError, TypeError, AttributeError):
            return None
        return state if valid else None


def _check_areas_and_route(root: Path, fetcher: Fetcher, route: dict) -> dict[str, CheckResult]:
    try:
        world = fetcher.get_json(WORLD_URL)
        try:
            rows = build_areas(world)
        except (KeyError, TypeError, AttributeError, ValueError) as e:
            raise FetchError(f"{WORLD_URL}: conteúdo inesperado ({e!r})") from e
        if not rows:
            raise FetchError(f"{WORLD_URL}: nenhuma área na resposta")
    except FetchError as e:
        return {name: CheckResult([], str(e)) for name in ("areas", "rota")}

    path = paths.data_dir(root) / "areas.json"
    old = json.loads(path.read_text(encoding="utf-8")) if path.exists() else None
    areas = CheckResult(diff_areas(old, rows))

    try:
        issues = validate_online(root, fetcher, route, world)
    except FetchError as e:
        return {"areas": areas, "rota": CheckResult([], str(e))}
    findings = [
        f"{i.level} [{i.where}] {i.message}"
        for i in issues
        if not EXPECTED_WARNING.search(i.message)
    ]
    return {"areas": areas, "rota": CheckResult(findings)}


def _check_pages(root: Path, fetcher: Fetcher, route: dict) -> dict[str, CheckResult]:
    seen = load_seen(paths.state_dir(root) / "sources-seen.json")
    result = fetch_source_dates(fetcher, watched_urls(route, load_facts(root, range(1, 7))))
    changes = changed_sources(seen, result.dates)
    return {
        domain: CheckResult(
            [
                f"mudou {c.url}: {c.before or 'nunca revisada'} → {c.after}"
                for c in changes
                if domain_of_url(c.url) == domain
            ],
            result.failures.get(domain),
        )
        for domain in WATCHED
    }


def run_checks(root: Path, fetcher: Fetcher) -> dict[str, CheckResult]:
    route = json.loads((paths.data_dir(root) / "route.json").read_text(encoding="utf-8"))
    return {
        **_check_areas_and_route(root, fetcher, route),
        **_check_pages(root, fetcher, route),
    }


def merge_state(prev: CheckState | None, results: dict[str, CheckResult]) -> CheckState:
    findings = dict(prev.findings) if prev else {}
    failures = dict(prev.failures) if prev else {}
    errors = dict(prev.errors) if prev else {}
    for name, result in results.items():
        if result.error is not None:
            failures[name] = failures.get(name, 0) + 1
            errors[name] = result.error
            continue
        failures.pop(name, None)
        errors.pop(name, None)
        if result.findings:
            findings[name] = list(result.findings)
        else:
            findings.pop(name, None)
    return CheckState(findings, failures, errors)


def needs_notice(state: CheckState) -> bool:
    return bool(state.findings) or any(n >= FAILURES_TO_WARN for n in state.failures.values())


def all_clear(state: CheckState) -> bool:
    return not state.findings and not state.failures
