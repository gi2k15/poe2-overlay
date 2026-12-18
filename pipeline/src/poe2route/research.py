"""Pesquisa por ato: web search + registro de fatos (record_facts)."""
from __future__ import annotations

import json
from dataclasses import dataclass, field
from urllib.parse import urlsplit, urlunsplit

from .areas import AreaGroup
from .config import Config
from .cost import CostMeter
from .llm import LLMClient
from .prompts import RESEARCH_SYSTEM
from .snapshot import ActBundle
from .validate import source_domains

KINDS = ["reward", "quest", "boss", "route", "optional", "trial", "vendor", "crafting", "skip", "other"]

RECORD_FACTS_TOOL = {
    "name": "record_facts",
    "description": (
        "Record verified campaign facts. Each fact needs a pt-BR statement (max 30 words), a kind, "
        "the English area name (or empty string) and at least 2 URLs from different domains."
    ),
    "strict": True,
    "input_schema": {
        "type": "object",
        "additionalProperties": False,
        "required": ["facts"],
        "properties": {
            "facts": {
                "type": "array",
                "items": {
                    "type": "object",
                    "additionalProperties": False,
                    "required": ["statement", "kind", "area", "urls"],
                    "properties": {
                        "statement": {"type": "string"},
                        "kind": {"type": "string", "enum": KINDS},
                        "area": {"type": "string"},
                        "urls": {"type": "array", "items": {"type": "string"}},
                    },
                },
            }
        },
    },
}


@dataclass
class Fact:
    id: str
    statement: str
    kind: str
    area: str
    urls: list[str]


@dataclass
class ResearchResult:
    facts: list[Fact] = field(default_factory=list)
    seen_urls: set[str] = field(default_factory=set)
    dropped: int = 0


def normalize_url(u: str) -> str:
    p = urlsplit(u.strip())
    path = p.path.rstrip("/")
    return urlunsplit((p.scheme.lower(), p.netloc.lower(), path, p.query, ""))


def _user_message(act, bundle, groups, area_names, approved_act) -> str:
    areas = [
        {"canonical": g.canonical, "name": area_names.get(g.canonical, g.name)}
        for g in groups
    ]
    rewards = [
        {"area_name": r.area_name, "objective": r.objective, "reward": r.reward}
        for r in (bundle.rewards or [])
    ]
    parts = [
        f"Act {act}.",
        "Areas of this act (canonical, name):\n" + json.dumps(areas, ensure_ascii=False, indent=1),
        "Wiki quest rewards for this act:\n" + json.dumps(rewards, ensure_ascii=False, indent=1),
        "Wiki quests section:\n" + bundle.parts.get("wiki_quests", "(none)"),
    ]
    if approved_act:
        parts.append(
            "Approved text of this act:\n" + json.dumps(approved_act, ensure_ascii=False, indent=1)
            + "\nConfirme ou corrija estes fatos; não repita buscas desnecessárias."
        )
    return "\n\n".join(parts)


def research_act(
    client: LLMClient,
    cfg: Config,
    meter: CostMeter,
    act: int,
    bundle: ActBundle,
    groups: list[AreaGroup],
    area_names: dict[str, str],
    approved_act: dict | None,
) -> ResearchResult:
    messages: list[dict] = [
        {"role": "user", "content": _user_message(act, bundle, groups, area_names, approved_act)}
    ]
    tools = [
        {
            "type": cfg.web_search["tool_type"],
            "name": "web_search",
            "max_uses": cfg.web_search["max_uses"],
            "blocked_domains": cfg.web_search["blocked_domains"],
        },
        RECORD_FACTS_TOOL,
    ]
    raw: list[dict] = []
    seen: set[str] = set()
    for _ in range(cfg.max_research_turns):
        meter.check()
        r = client.create(
            model=cfg.models["research"],
            max_tokens=cfg.max_tokens["research"],
            system=RESEARCH_SYSTEM,
            tools=tools,
            messages=list(messages),  # cópia: o histórico cresce depois da chamada
            output_config={"effort": cfg.effort["research"]},
        )
        meter.add(r.model, r.usage, act=act)
        recorded = []
        for b in r.content:
            if b["type"] == "web_search_tool_result" and isinstance(b["content"], list):
                seen |= {normalize_url(x["url"]) for x in b["content"] if x.get("url")}
            if b["type"] == "tool_use" and b["name"] == "record_facts":
                raw += b["input"]["facts"]
                recorded.append(b)
        messages.append({"role": "assistant", "content": r.content})
        if r.stop_reason == "pause_turn":
            continue
        if r.stop_reason == "tool_use" and recorded:
            messages.append({
                "role": "user",
                "content": [
                    {"type": "tool_result", "tool_use_id": b["id"],
                     "content": f"ok: {len(b['input']['facts'])} fatos"}
                    for b in recorded
                ],
            })
            continue
        break

    facts: list[Fact] = []
    dropped = 0
    for f in raw:
        urls = [u for u in f["urls"] if normalize_url(u) in seen]
        if len(source_domains(urls, {})) < 2:
            dropped += 1
            continue
        facts.append(Fact(id=f"F{act}-{len(facts) + 1}", statement=f["statement"],
                          kind=f["kind"], area=f["area"], urls=urls))
    return ResearchResult(facts=facts, seen_urls=seen, dropped=dropped)
