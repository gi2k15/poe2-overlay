"""Orquestração incremental: coleta, pesquisa, redação, validação e gravação."""
from __future__ import annotations

import json
from dataclasses import dataclass, field
from pathlib import Path

import anthropic

from . import paths
from .areas import REPOE_INDEX_URL, build_areas, coverage_groups, game_version
from .assemble import add_alt_ids, assemble_route, resolve_sources
from .config import Config
from .cost import BudgetExceeded, CostMeter, PriceError
from .diffreport import RunSummary, diff_act, is_large, render_pr_body
from .fetch import FetchError, Fetcher
from .llm import LLMClient
from .prompts import PROMPT_VERSION
from .research import Fact, research_act
from .snapshot import collect_bundles, part_hashes
from .sources import load_sources
from .state import ActState, acts_to_regenerate, load_state, save_state
from .validate import Issue, has_errors, validate_route
from .writer import WriterError, write_act

WORLD_URL = "https://repoe-fork.github.io/poe2/world_areas.json"
SAMPLE = "exemplo-manual"


@dataclass
class RunResult:
    changed: bool
    large: bool
    summary: RunSummary
    errors: list[Issue] = field(default_factory=list)


def dump_json(data) -> str:
    return json.dumps(data, indent=2, ensure_ascii=False) + "\n"


def _read_json(path: Path):
    return json.loads(path.read_text(encoding="utf-8")) if path.exists() else None


def load_facts(root: Path, acts) -> dict[int, list[dict]]:
    out: dict[int, list[dict]] = {}
    for n in acts:
        data = _read_json(paths.state_dir(root) / "facts" / f"act-{n}.json")
        if data is not None:
            out[n] = data
    return out


def _fact_dict(f: Fact) -> dict:
    return {"id": f.id, "statement": f.statement, "kind": f.kind, "area": f.area, "urls": f.urls}


def merge_facts(act: int, new: list[dict], old: list[dict]) -> list[dict]:
    """Novos fatos primeiro; antigos cujo conjunto de URLs não reaparece, com ids renumerados."""
    seen = {frozenset(f["urls"]) for f in new}
    out = list(new)
    n = len(new)
    for f in old:
        key = frozenset(f["urls"])
        if key in seen:
            continue
        seen.add(key)
        n += 1
        out.append({**f, "id": f"F{act}-{n}"})
    return out


def _fmt(issues: list[Issue]) -> str:
    lines = ["# Relatório do validador", ""]
    lines += [f"- {i.level} [{i.where}] {i.message}" for i in issues] or ["Nenhuma ocorrência."]
    return "\n".join(lines) + "\n"


def _write_out(root, summary, diffs, large, changed, meter, issues) -> None:
    out = paths.out_dir(root)
    out.mkdir(parents=True, exist_ok=True)
    meta = {"changed": changed, "large": large, "cost_usd": meter.total}
    (out / "meta.json").write_text(json.dumps(meta, indent=2) + "\n", encoding="utf-8")
    (out / "pr-body.md").write_text(render_pr_body(summary, diffs, large), encoding="utf-8")
    (out / "report.md").write_text(_fmt(issues), encoding="utf-8")


def run_pipeline(
    root: Path,
    cfg: Config,
    fetcher: Fetcher,
    client: LLMClient | None,
    acts: set[int],
    force: bool,
    dry_run: bool,
    now: str,
) -> RunResult:
    # 1. fontes, estado e dados atuais
    sources = load_sources(root / "pipeline" / "sources.yaml")
    state_path = paths.state_dir(root) / "state.json"
    state = load_state(state_path)
    route_path = paths.data_dir(root) / "route.json"
    areas_path = paths.data_dir(root) / "areas.json"
    current = _read_json(route_path)
    current_areas = _read_json(areas_path)

    # 2. coleta (FetchError propaga antes de qualquer chamada ao Claude ou escrita)
    world = fetcher.get_json(WORLD_URL)
    try:
        version = game_version(fetcher.get_text(REPOE_INDEX_URL))
    except ValueError as e:
        raise FetchError(f"índice do RePoE inesperado: {e}") from e
    bundles = collect_bundles(fetcher, sources, world)

    # 3. o que regenerar
    rows = build_areas(world)
    groups = coverage_groups(world)
    hashes = {n: part_hashes(b) for n, b in bundles.items()}
    force_set = set(acts) if acts else (set(bundles) if force else set())
    todo = acts_to_regenerate(state, hashes, PROMPT_VERSION, force_set)
    if acts:
        todo = [n for n in todo if n in acts]

    summary = RunSummary(game_version=version)
    meter = CostMeter(cfg)

    # 4. dry-run
    if dry_run:
        summary.regenerated = todo
        return RunResult(False, False, summary, [])

    if client is None:
        raise RuntimeError("cliente do Claude ausente fora do dry-run")
    sample = current is None or current.get("generatedAt") == SAMPLE
    approved_acts = {} if sample else {a["act"]: a for a in current.get("acts", [])}
    area_names = {r["id"]: r["name"] for r in rows}
    rewards = {n: b.rewards for n, b in bundles.items()}
    stored_facts = load_facts(root, bundles)

    # 6. por ato
    new_acts: dict[int, dict] = {}
    new_facts: dict[int, list[dict]] = {}
    for idx, act in enumerate(todo):
        if not meter.can_start_act():
            summary.deferred = list(todo[idx:])
            break
        bundle = bundles[act]
        approved = approved_acts.get(act)
        try:
            res = research_act(client, cfg, meter, act, bundle, groups.get(act, []), area_names, approved)
            if res.dropped:
                summary.dropped_facts[act] = res.dropped
            draft = write_act(
                client, cfg, meter, act, groups.get(act, []),
                [r for r in rows if r["act"] == act], bundle.rewards, res.facts, approved,
            )
            draft = resolve_sources(draft, res.facts, sources)
            draft["zones"] = add_alt_ids(draft["zones"], groups.get(act, []))
            fdicts = merge_facts(act, [_fact_dict(f) for f in res.facts], stored_facts.get(act, []))
            single = assemble_route(None, {act: draft}, sources, version, now)
            issues = validate_route(
                single, rows, groups, {act: bundle.rewards}, {act: fdicts}, sources,
                {act: bundle.corpus},
            )
        except BudgetExceeded:
            summary.deferred = list(todo[idx:])
            break
        except PriceError:
            raise
        except WriterError as e:
            summary.failed[act] = str(e)
            continue
        except anthropic.APIError as e:
            summary.failed[act] = f"erro da API do Claude ({type(e).__name__}): {e}"
            continue
        except (KeyError, TypeError) as e:
            summary.failed[act] = f"rascunho malformado: {type(e).__name__} {e}"
            continue
        errs = [i for i in issues if i.level == "error"]
        if errs:
            summary.failed[act] = errs[0].message
            continue
        new_acts[act] = draft
        new_facts[act] = fdicts

    summary.cost_total = meter.total
    summary.cost_per_act = dict(meter.per_act)
    summary.searches = meter.searches
    summary.regenerated = sorted(new_acts)

    errors: list[Issue] = []
    route = None
    diffs = []
    large = False
    all_issues: list[Issue] = []

    # 7. rota final
    if new_acts:
        route = assemble_route(None if sample else current, new_acts, sources, version, now)
        facts_all = {**stored_facts, **new_facts}
        corpus = {n: b.corpus for n, b in bundles.items()}
        issues = validate_route(route, rows, groups, rewards, facts_all, sources, corpus)
        for i in issues:
            if i.level == "error" and (i.act is None or i.act in new_acts):
                errors.append(i)
            elif i.level == "error":
                summary.warnings.append(Issue("warning", i.act, i.where, i.message))
            else:
                summary.warnings.append(i)
        all_issues = errors + summary.warnings
        diffs = [
            diff_act(approved_acts.get(n), next(a for a in route["acts"] if a["act"] == n), n)
            for n in sorted(new_acts)
        ]
        large = is_large(diffs, cfg)

    summary.areas_changed = rows != current_areas

    # 8. erros: só pipeline/out
    if errors:
        _write_out(root, summary, diffs, large, False, meter, all_issues)
        return RunResult(False, large, summary, errors)

    # 9-10. gravação
    changed = bool(new_acts) or summary.areas_changed
    if changed:
        areas_path.write_text(dump_json(rows), encoding="utf-8")
        if new_acts:
            route_path.write_text(dump_json(route), encoding="utf-8")
            facts_dir = paths.state_dir(root) / "facts"
            facts_dir.mkdir(parents=True, exist_ok=True)
            for n, fl in new_facts.items():
                (facts_dir / f"act-{n}.json").write_text(dump_json(fl), encoding="utf-8")
                state.acts[n] = ActState(hashes[n], PROMPT_VERSION, now, cfg.models["writer"])
            save_state(state, state_path)

    # 11. saída
    _write_out(root, summary, diffs, large, changed, meter, all_issues)
    return RunResult(changed, large, summary, [])
