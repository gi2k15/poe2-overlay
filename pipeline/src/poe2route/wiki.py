import re

from poe2route.fetch import FetchError, Fetcher

WIKI_API = "https://www.poe2wiki.net/api.php"


def fetch_wikitext(fetcher: Fetcher, page: str) -> str:
    data = fetcher.get_json(
        WIKI_API,
        {"action": "parse", "page": page, "prop": "wikitext", "format": "json"},
    )
    if not isinstance(data, dict) or "error" in data:
        raise FetchError(f"wiki: erro ao ler a página {page!r}: {data!r:.200}")
    try:
        return data["parse"]["wikitext"]["*"]
    except (KeyError, TypeError) as e:
        raise FetchError(f"wiki: resposta inesperada para a página {page!r}") from e


def quest_section(text: str, act: int) -> str | None:
    m = re.search(
        rf"<section begin=act{act} />(.*?)<section end=act{act} />", text, re.DOTALL
    )
    return m.group(1) if m else None


def rewards_section(text: str, act: int) -> str | None:
    m = re.search(rf"^===\s*Act {act}\s*===[ \t]*$", text, re.MULTILINE)
    if not m:
        return None
    rest = text[m.end():]
    nxt = re.search(r"^={2,3}[^=\n].*$", rest, re.MULTILINE)
    return rest[: nxt.start()] if nxt else rest


def _remove_templates(text: str) -> str:
    out: list[str] = []
    depth = 0
    i = 0
    while i < len(text):
        two = text[i : i + 2]
        if two == "{{":
            depth += 1
            i += 2
        elif two == "}}" and depth:
            depth -= 1
            i += 2
        else:
            if not depth:
                out.append(text[i])
            i += 1
    return "".join(out)


def strip_wikitext(text: str) -> str:
    text = _remove_templates(text)
    text = re.sub(r"\[\[(?:[^\]|]*\|)?([^\]]*)\]\]", r"\1", text)
    text = re.sub(r"<[^>]+>", " ", text)
    text = text.replace("'''", "").replace("''", "")
    text = re.sub(r"^\s*(\{\||\|-|\|\}).*$", " ", text, flags=re.MULTILINE)
    text = re.sub(r"^\s*!", " ", text, flags=re.MULTILINE)
    text = text.replace("||", " ")
    return re.sub(r"\s+", " ", text).strip()
