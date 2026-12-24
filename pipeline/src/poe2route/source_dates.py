"""Datas de edição das páginas citadas pela rota e o registro do que já foi revisado.

Falha de rede nunca conta como mudança: a URL não lida fica sem data e o domínio
vai para `failures`.
"""
from __future__ import annotations

import json
import re
from dataclasses import dataclass
from pathlib import Path
from urllib.parse import unquote

from .fetch import FetchError, Fetcher
from .validate import domain_of_url
from .wiki import WIKI_API

WIKI = "poe2wiki.net"
MAXROLL = "maxroll.gg"
WATCHED = (WIKI, MAXROLL)
GONE = "ausente"
TITLES_PER_CALL = 50
MODIFIED_META = re.compile(r'<meta property="article:modified_time" content="([^"]+)"')


class SeenError(Exception):
    pass


@dataclass
class SourceDates:
    dates: dict[str, str]  # URL -> data
    failures: dict[str, str]  # domínio -> mensagem


@dataclass(frozen=True)
class SourceChange:
    url: str
    before: str | None
    after: str


def watched_urls(route: dict, facts: dict[int, list[dict]]) -> list[str]:
    cited = {
        s
        for act in route["acts"]
        for zone in act["zones"]
        for item in [*zone["steps"], *zone.get("tips", [])]
        for s in item["sources"]
    }
    cited.update(u for rows in facts.values() for f in rows for u in f["urls"])
    # ids do registro (ex.: "repoe") não têm domínio e caem fora junto com o poe2db
    return sorted(u for u in cited if domain_of_url(u) in WATCHED)


def _title(url: str) -> str:
    return unquote(url.partition("/wiki/")[2].split("#")[0]).replace("_", " ")


def _wiki_dates(fetcher: Fetcher, urls: list[str], out: SourceDates) -> None:
    by_title: dict[str, list[str]] = {}
    for url in urls:
        by_title.setdefault(_title(url), []).append(url)
    titles = list(by_title)
    for i in range(0, len(titles), TITLES_PER_CALL):
        batch = titles[i:i + TITLES_PER_CALL]
        data = fetcher.get_json(WIKI_API, {
            "action": "query", "prop": "revisions", "rvprop": "timestamp",
            "titles": "|".join(batch), "redirects": 1, "format": "json", "formatversion": 2,
        })
        try:
            query = data["query"]
            pages = {p["title"]: p for p in query["pages"]}
            normalized = {r["from"]: r["to"] for r in query.get("normalized", [])}
            redirects = {r["from"]: r["to"] for r in query.get("redirects", [])}
        except (KeyError, TypeError, AttributeError) as exc:
            raise FetchError(f"{WIKI_API}: resposta sem query.pages") from exc
        for title in batch:
            final = normalized.get(title, title)
            followed: set[str] = set()
            while final in redirects and final not in followed:
                followed.add(final)
                final = redirects[final]
            page = pages.get(final, {})
            if page.get("missing"):
                date = GONE
            else:
                date = (page.get("revisions") or [{}])[0].get("timestamp")
            if not date:
                out.failures[WIKI] = f"sem data de edição para a página {title}"
                continue
            out.dates.update({url: date for url in by_title[title]})


def _maxroll_dates(fetcher: Fetcher, urls: list[str], out: SourceDates) -> None:
    for url in urls:
        found = MODIFIED_META.search(fetcher.get_text(url))
        if found:
            out.dates[url] = found.group(1)
        else:
            out.failures[MAXROLL] = f"{url}: página sem a data de edição do artigo"


def fetch_source_dates(fetcher: Fetcher, urls: list[str]) -> SourceDates:
    out = SourceDates({}, {})
    for domain, read in ((WIKI, _wiki_dates), (MAXROLL, _maxroll_dates)):
        wanted = [u for u in urls if domain_of_url(u) == domain]
        try:
            read(fetcher, wanted, out)
        except FetchError as e:
            # o resto do domínio não é tentado: se bloqueou, não insistir
            out.failures[domain] = str(e)
    return out


def changed_sources(seen: dict[str, str], now: dict[str, str]) -> list[SourceChange]:
    return [
        SourceChange(url, seen.get(url), date)
        for url, date in sorted(now.items())
        if seen.get(url) != date
    ]


def load_seen(path: Path) -> dict[str, str]:
    if not path.exists():
        return {}
    try:
        data = json.loads(path.read_text(encoding="utf-8"))
    except ValueError as exc:
        raise SeenError(f"{path}: JSON inválido ({exc})") from exc
    if not isinstance(data, dict):
        raise SeenError(f"{path}: JSON inválido (esperado um objeto {{url: data}})")
    return data


def write_dates(path: Path, dates: dict[str, str]) -> None:
    path.parent.mkdir(parents=True, exist_ok=True)
    tmp = path.with_name(path.name + ".tmp")
    tmp.write_text(
        json.dumps(dates, ensure_ascii=False, indent=2, sort_keys=True) + "\n", encoding="utf-8"
    )
    tmp.replace(path)


def mark_seen(path: Path, urls: list[str], dates: dict[str, str]) -> None:
    """Registra as URLs citadas; a que não foi lida agora mantém a data anterior."""
    seen = load_seen(path)
    new = {u: dates.get(u, seen.get(u)) for u in urls if u in dates or u in seen}
    if new or path.exists():
        write_dates(path, new)
