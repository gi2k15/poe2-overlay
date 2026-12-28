"""Validador da rota: schema, estrutura, cobertura, marcações, fontes, recompensas e cópia."""
import json
import re
from dataclasses import dataclass
from typing import Literal
from urllib.parse import urlparse

from jsonschema import Draft202012Validator

from . import paths
from .areas import AreaGroup
from .copycheck import find_copies
from .markup import invalid_markup, tagged
from .rewards import Reward
from .sources import Source

# Aviso esperado nos Atos 5–6 (a wiki não tem tabela de recompensas): não conta como mudança.
EXPECTED_WARNING = re.compile(r"Ato [56] sem tabela de recompensas na wiki|árvore de layouts não conferida")


@dataclass(frozen=True)
class Issue:
    level: Literal["error", "warning"]
    act: int | None
    where: str
    message: str


def has_errors(issues: list[Issue]) -> bool:
    return any(i.level == "error" for i in issues)


def _is_url(s: str) -> bool:
    return s.startswith(("http://", "https://"))


def domain_of_url(url: str) -> str:
    p = urlparse(url)
    host = (p.hostname or "").lower().removeprefix("www.")
    if host in ("github.com", "raw.githubusercontent.com"):
        owner = next((s for s in p.path.split("/") if s), "")
        return f"github.com/{owner}"
    return host


def source_domains(sources: list[str], registry: dict[str, Source]) -> set[str]:
    out: set[str] = set()
    for s in sources:
        if _is_url(s):
            d = domain_of_url(s)
        elif s in registry:
            d = registry[s].domain
        else:
            continue
        if d:
            out.add(d)
    return out


def _schema_issues(route: dict) -> list[Issue]:
    schema = json.loads((paths.contract_dir() / "route.schema.json").read_text(encoding="utf-8"))
    errors = Draft202012Validator(schema).iter_errors(route)
    return [Issue("error", None, e.json_path, f"schema: {e.message}") for e in errors]


def validate_route(
    route: dict,
    areas_rows: list[dict],
    groups: dict[int, list[AreaGroup]] | None,
    rewards: dict[int, list[Reward] | None],
    facts: dict[int, list[dict]],
    registry: dict[str, Source],
    corpus: dict[int, dict[str, str]] | None,
) -> list[Issue]:
    schema_issues = _schema_issues(route)
    if schema_issues:
        return schema_issues

    issues: list[Issue] = []
    by_id = {r["id"]: r for r in areas_rows}
    names = {r["name"] for r in areas_rows}
    acts = route["acts"]
    excluded = route.get("excluded", [])

    # 2. atos 1-6, únicos, em ordem crescente
    seen: set[int] = set()
    prev = 0
    for a in acts:
        n = a["act"]
        if n in seen:
            issues.append(Issue("error", n, f"ato {n}", f"ato {n} duplicado na rota"))
        elif n < prev:
            issues.append(Issue("error", n, f"ato {n}", "os atos precisam estar em ordem crescente"))
        seen.add(n)
        prev = max(prev, n)
        if not a["zones"]:
            issues.append(Issue("error", n, f"ato {n}", f"ato {n} sem visitas"))

    if groups is None:
        issues.append(Issue("warning", None, "rota", "cobertura não conferida (sem grupos de áreas)"))

    for a in acts:
        n = a["act"]
        urls_in_act: list[tuple[str, str]] = []
        texts: list[tuple[str, str]] = []
        visited_ids: set[str] = set()
        reward_visits: list[tuple[str, bool]] = []  # (nome da área, tem {buff:)

        for vi, v in enumerate(a["zones"]):
            vw = f"ato {n} / {v['areaId']} #{vi + 1}"
            ids = [v["areaId"], *v.get("altAreaIds", [])]
            visited_ids.update(ids)
            # 3. ids existentes, do mesmo ato, sem cidade
            for i, aid in enumerate(ids):
                row = by_id.get(aid)
                if row is None:
                    issues.append(Issue("error", n, vw, f"área {aid} não existe em areas.json"))
                    continue
                if row["act"] != n:
                    issues.append(Issue("error", n, vw, f"área {aid} pertence ao ato {row['act']}, não ao ato {n}"))
                if i == 0 and row["isTown"]:
                    issues.append(Issue("error", n, vw, f"área {aid} é uma cidade e não pode ser visita"))

            area_name = by_id.get(v["areaId"], {}).get("name")
            has_buff = False
            items = [(f"{vw} / passo {si + 1}", s, True) for si, s in enumerate(v["steps"])]
            items += [(f"{vw} / dica {ti + 1}", t, False) for ti, t in enumerate(v.get("tips", []))]
            for where, item, is_step in items:
                text = item["text"]
                reward = item.get("reward")
                checked = [("text", text)] + ([("reward", reward)] if reward else [])
                for field, t in checked:
                    texts.append((where, t))
                    if is_step and field == "reward" and "{buff:" in t:
                        has_buff = True
                    if is_step and field == "text" and "{buff:" in t:
                        issues.append(Issue(
                            "error", n, where,
                            "marcação {buff:} no texto do passo; use o campo reward",
                        ))
                    # 5. marcações
                    for bad in invalid_markup(t):
                        issues.append(Issue("error", n, where, f"marcação inválida: {bad}"))
                    for name in tagged(t, "area"):
                        if name not in names:
                            issues.append(Issue("error", n, where, f"área desconhecida na marcação: {name}"))
                # 6. fontes
                srcs = item["sources"]
                for s in srcs:
                    if not _is_url(s) and s not in registry:
                        issues.append(Issue("error", n, where, f"fonte {s} não está no registro"))
                    elif _is_url(s):
                        urls_in_act.append((where, s))
                    elif registry[s].acts and n not in registry[s].acts:
                        issues.append(Issue("error", n, where, f"{s} não cobre o ato {n}"))
                doms = source_domains(srcs, registry)
                authoritative = is_step and not reward and any(
                    item["kind"] in registry[s].authoritative_for for s in srcs if s in registry
                )
                is_move = is_step and not reward and item["kind"] in ("move", "waypoint")
                if not is_move and not any(_is_url(s) for s in srcs):
                    issues.append(Issue(
                        "error", n, where,
                        "é preciso ao menos uma fonte com URL (ids do registro sozinhos não bastam)",
                    ))
                if len(doms) < 2 and not authoritative:
                    issues.append(Issue(
                        "error", n, where,
                        f"poucas fontes: {len(doms)} domínio(s) distinto(s), são necessários ao menos 2",
                    ))
            if area_name is not None:
                reward_visits.append((area_name, has_buff))

        # 4. cobertura
        if groups is not None:
            for g in groups.get(n, []):
                members = set(g.members)
                if members & visited_ids:
                    continue
                if any(
                    e["act"] == n and e["areaId"] in members and e["reason"].strip()
                    for e in excluded
                ):
                    continue
                issues.append(Issue(
                    "error", n, f"ato {n}",
                    f"grupo de áreas sem cobertura: {g.canonical} ({g.name}); "
                    "inclua uma visita ou registre em excluded com motivo",
                ))

        # 7. URLs precisam estar nos fatos
        known = {u for f in facts.get(n, []) for u in f.get("urls", [])}
        for where, url in urls_in_act:
            if url not in known:
                issues.append(Issue("error", n, where, f"URL não consta nos fatos do ato {n}: {url}"))

        # 8. recompensas
        rw = rewards.get(n)
        if rw is None:
            issues.append(Issue(
                "warning", n, f"ato {n}",
                f"Ato {n} sem tabela de recompensas na wiki; recompensas não conferidas",
            ))
        else:
            for r in rw:
                if not any(name == r.area_name and buff for name, buff in reward_visits):
                    issues.append(Issue(
                        "error", n, f"ato {n} / {r.area_name}",
                        f"recompensa de {r.area_name} sem passo com {{buff:...}} ({r.reward})",
                    ))

        # 9. cópia literal
        ac = corpus.get(n) if corpus is not None else None
        if ac is None:
            issues.append(Issue(
                "warning", n, f"ato {n}",
                f"detector de cópia não rodou no ato {n} (sem cache das fontes)",
            ))
        else:
            for where, name, snippet in find_copies(texts, ac):
                issues.append(Issue(
                    "error", n, where, f"cópia literal da fonte {name}: \"{snippet}\"",
                ))

    # import local: layouts.py importa Issue deste módulo
    from .layouts import layout_issues

    issues += layout_issues(route, areas_rows)
    return issues
