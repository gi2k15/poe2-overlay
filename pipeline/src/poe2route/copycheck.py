"""Detector de cópia literal: n-gramas de palavras compartilhados com o corpus."""
import re

from .markup import MARKUP_RE

_NON_WORD = re.compile(r"[^\w]|_", re.UNICODE)


def words(text: str) -> list[str]:
    text = MARKUP_RE.sub(lambda m: m.group(2), text).lower()
    return _NON_WORD.sub(" ", text).split()


def _grams(ws: list[str], n: int) -> list[tuple[str, ...]]:
    return [tuple(ws[i : i + n]) for i in range(len(ws) - n + 1)]


def find_copies(
    texts: list[tuple[str, str]], corpus: dict[str, str], n: int = 8
) -> list[tuple[str, str, str]]:
    index = {name: set(_grams(words(doc), n)) for name, doc in corpus.items()}
    hits: list[tuple[str, str, str]] = []
    for where, text in texts:
        grams = _grams(words(text), n)
        for name, doc_grams in index.items():
            for g in grams:
                if g in doc_grams:
                    hits.append((where, name, " ".join(g)))
                    break
    return hits
