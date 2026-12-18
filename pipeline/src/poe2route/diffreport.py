"""Diff legível por ato e corpo do PR."""
import difflib
from dataclasses import dataclass, field

from .validate import Issue


def act_lines(act: dict | None) -> list[str]:
    if not act:
        return []
    out: list[str] = []
    for vi, v in enumerate(act.get("zones", [])):
        prefix = f"{v['areaId']} #{vi + 1}: "
        out += [prefix + s["text"] for s in v.get("steps", [])]
        out += [prefix + "dica: " + t["text"] for t in v.get("tips", [])]
    return out


@dataclass
class ActDiff:
    act: int
    added: int
    removed: int
    lines: list[str]
    previous_total: int


def diff_act(old: dict | None, new: dict | None, act: int) -> ActDiff:
    a, b = act_lines(old), act_lines(new)
    lines = list(difflib.unified_diff(a, b, lineterm="", n=1))[2:]  # sem cabeçalho ---/+++
    added = sum(1 for ln in lines if ln.startswith("+"))
    removed = sum(1 for ln in lines if ln.startswith("-"))
    return ActDiff(act, added, removed, lines, len(a))


def is_large(diffs: list[ActDiff], cfg) -> bool:
    if any(d.previous_total == 0 and d.added > 0 for d in diffs):
        return True
    if sum(d.added + d.removed for d in diffs) > cfg.large_diff["lines"]:
        return True
    return any(
        d.previous_total > 0 and (d.added + d.removed) / d.previous_total > cfg.large_diff["ratio"]
        for d in diffs
    )


@dataclass
class RunSummary:
    game_version: str = ""
    regenerated: list[int] = field(default_factory=list)
    failed: dict[int, str] = field(default_factory=dict)
    deferred: list[int] = field(default_factory=list)
    dropped_facts: dict[int, int] = field(default_factory=dict)
    cost_total: float = 0.0
    cost_per_act: dict[int, float] = field(default_factory=dict)
    searches: int = 0
    warnings: list[Issue] = field(default_factory=list)
    areas_changed: bool = False


def _nums(xs) -> str:
    return ", ".join(str(x) for x in xs)


def render_pr_body(summary: RunSummary, diffs: list[ActDiff], large: bool) -> str:
    out = [f"## Rota gerada para a versão {summary.game_version}", ""]
    if large:
        out += ["> [!WARNING]", "> Diff grande: revisar com cuidado.", ""]
    out.append(f"Atos regenerados: {_nums(sorted(summary.regenerated)) or 'nenhum'}")
    if summary.failed:
        out += ["", "Falhas:"]
        out += [f"- Ato {n}: {m}" for n, m in sorted(summary.failed.items())]
    if summary.deferred:
        out += ["", f"Atos adiados pelo teto: {_nums(sorted(summary.deferred))}"]
    out += ["", f"Custo total: US$ {summary.cost_total:.2f} | Buscas: {summary.searches}"]
    out += [f"- Ato {n}: US$ {c:.2f}" for n, c in sorted(summary.cost_per_act.items())]
    if summary.warnings:
        out += ["", "Avisos do validador:"]
        for w in summary.warnings:
            out.append(f"- [{w.where}] {w.message}")
    if summary.dropped_facts:
        out += ["", "Fatos descartados por ato:"]
        out += [f"- Ato {n}: {c}" for n, c in sorted(summary.dropped_facts.items())]
    for d in sorted(diffs, key=lambda d: d.act):
        out += [
            "",
            f"<details><summary>Ato {d.act}: +{d.added} −{d.removed}</summary>",
            "",
            "```diff",
            *d.lines,
            "```",
            "",
            "</details>",
        ]
    out += ["", "Nenhum texto de guia foi copiado; as fontes de cada passo estão em `sources` do `route.json`."]
    return "\n".join(out) + "\n"
