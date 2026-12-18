"""Marcações de texto ({tipo:conteúdo}); espelha app/src/markup.ts."""
import re

MARKUP_KINDS = ("buff", "quest", "area", "boss", "trial", "opcional", "dica")
MARKUP_RE = re.compile(r"\{(buff|quest|area|boss|trial|opcional|dica):([^{}]+)\}")


def invalid_markup(text: str) -> list[str]:
    """Trechos com chaves fora de marcações válidas (vazio = ok)."""
    rest = MARKUP_RE.sub("", text)
    if "{" not in rest and "}" not in rest:
        return []
    bad = re.findall(r"\{[^{}]*\}?|\}", rest)
    return bad or [rest]


def tagged(text: str, kind: str) -> list[str]:
    return [m.group(2) for m in MARKUP_RE.finditer(text) if m.group(1) == kind]
