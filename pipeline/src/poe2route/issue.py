"""A issue única que avisa o autor: o corpo é o estado atual da conferência.

O corpo não leva data, hora nem contador que cresce, para só mudar quando houver novidade.
"""
from __future__ import annotations

import json
from collections.abc import Callable
from dataclasses import dataclass
from typing import Literal

from .check import FAILURES_TO_WARN, CheckState, all_clear, needs_notice

LABEL = "guias-em-dia"
TITLE = "Guias: há o que revisar"
LABEL_DESCRIPTION = "Aviso automático da conferência dos guias"

MAX_PER_SOURCE = 80
MAX_LINE = 170

Action = Literal["none", "create", "update", "reopen", "close"]
Gh = Callable[[list[str]], str]


@dataclass(frozen=True)
class Existing:
    number: int
    is_open: bool
    body: str


def _line(text: str) -> str:
    """Uma linha curta que não consegue fechar o bloco de código."""
    text = " ".join(text.replace("`", "'").splitlines())
    return text if len(text) <= MAX_LINE else text[: MAX_LINE - 1] + "…"


def render_body(state: CheckState) -> str:
    # os achados e os erros vêm de fora: ficam num bloco de código, onde @menção não notifica
    block: list[str] = []
    for name, findings in sorted(state.findings.items()):
        block.append(f"[{name}]")
        block += [_line(f) for f in findings[:MAX_PER_SOURCE]]
        if len(findings) > MAX_PER_SOURCE:
            block.append(f"e mais {len(findings) - MAX_PER_SOURCE}")
    for name, count in sorted(state.failures.items()):
        if count >= FAILURES_TO_WARN:
            block.append(_line(
                f"[{name}] sem resposta útil há {FAILURES_TO_WARN} conferências seguidas ou mais: "
                f"{state.errors.get(name, '')}"
            ))
    return "\n".join([
        "A conferência automática dos guias encontrou o que revisar.",
        "",
        "```",
        *block,
        "```",
        "",
        "Para revisar, rode `scripts/update-guides` na sua máquina.",
        "Esta issue é atualizada e fechada automaticamente.",
    ])


def _normalize(body: str) -> str:
    return body.replace("\r\n", "\n").strip()


def decide(state: CheckState, existing: Existing | None) -> Action:
    if needs_notice(state):
        if existing is None:
            return "create"
        if not existing.is_open:
            return "reopen"
        return "none" if _normalize(existing.body) == _normalize(render_body(state)) else "update"
    if all_clear(state) and existing is not None and existing.is_open:
        return "close"
    return "none"


def _find(gh: Gh) -> Existing | None:
    # só quem tem acesso ao repositório põe etiquetas: issue de terceiros não é confundida
    rows = json.loads(gh([
        "issue", "list", "--label", LABEL, "--state", "all", "--limit", "1",
        "--json", "number,state,body",
    ]))
    if not rows:
        return None
    return Existing(rows[0]["number"], rows[0]["state"] == "OPEN", rows[0]["body"])


def sync(state: CheckState, assignee: str, gh: Gh) -> str:
    """Leva a issue ao estado da conferência e devolve a ação feita."""
    existing = _find(gh)
    action = decide(state, existing)
    if action == "create":
        gh(["label", "create", LABEL, "--force", "--description", LABEL_DESCRIPTION])
        gh([
            "issue", "create", "--title", TITLE, "--body", render_body(state),
            "--label", LABEL, "--assignee", assignee,
        ])
    elif action in ("update", "reopen"):
        gh(["issue", "edit", str(existing.number), "--body", render_body(state)])
        if action == "reopen":
            gh(["issue", "reopen", str(existing.number)])
    elif action == "close":
        gh(["issue", "close", str(existing.number)])
    return action
