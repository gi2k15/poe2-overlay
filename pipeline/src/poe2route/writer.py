"""Redação de um ato com saída estruturada (json_schema)."""
from __future__ import annotations

import json

from .areas import AreaGroup
from .config import Config
from .cost import CostMeter
from .llm import LLMClient
from .prompts import WRITER_SYSTEM
from .research import Fact
from .rewards import Reward


class WriterError(Exception):
    pass


def _obj(props: dict) -> dict:
    return {"type": "object", "additionalProperties": False, "required": list(props), "properties": props}


_STR_LIST = {"type": "array", "items": {"type": "string"}}

ACT_DRAFT_SCHEMA = _obj({
    "zones": {"type": "array", "items": _obj({
        "areaId": {"type": "string"},
        "skippable": {"type": "boolean"},
        "steps": {"type": "array", "items": _obj({
            "text": {"type": "string"},
            "kind": {"type": "string", "enum": ["move", "waypoint", "quest", "boss", "buff", "trial", "info"]},
            "optional": {"type": "boolean"},
            "sources": _STR_LIST,
        })},
        "tips": {"type": "array", "items": _obj({
            "text": {"type": "string"},
            "kind": {"type": "string", "enum": ["vendor", "crafting", "info"]},
            "sources": _STR_LIST,
        })},
    })},
    "excluded": {"type": "array", "items": _obj({
        "areaId": {"type": "string"},
        "reason": {"type": "string"},
    })},
})


def write_act(
    client: LLMClient,
    cfg: Config,
    meter: CostMeter,
    act: int,
    groups: list[AreaGroup],
    area_rows_act: list[dict],
    rewards: list[Reward] | None,
    facts: list[Fact],
    approved_act: dict | None,
) -> dict:
    payload = {
        "act": act,
        "areas": [
            {"id": r["id"], "name": r["name"], "level": r["level"], "hasWaypoint": r["hasWaypoint"]}
            for r in area_rows_act
        ],
        "coverageGroups": [
            {"canonical": g.canonical, "members": g.members, "name": g.name} for g in groups
        ],
        "rewards": None if rewards is None else [
            {"area_name": r.area_name, "objective": r.objective, "reward": r.reward} for r in rewards
        ],
        "facts": [{"id": f.id, "statement": f.statement, "kind": f.kind, "area": f.area} for f in facts],
        "approvedAct": approved_act,
    }
    meter.check()
    r = client.create(
        model=cfg.models["writer"],
        max_tokens=cfg.max_tokens["writer"],
        system=WRITER_SYSTEM,
        messages=[{"role": "user", "content": json.dumps(payload, ensure_ascii=False, indent=1)}],
        output_config={
            "format": {"type": "json_schema", "schema": ACT_DRAFT_SCHEMA},
            "effort": cfg.effort["writer"],
        },
    )
    meter.add(r.model, r.usage, act=act)
    if r.stop_reason != "end_turn":
        raise WriterError(f"redação do ato {act} interrompida: stop_reason={r.stop_reason}")
    text = next((b["text"] for b in r.content if b.get("type") == "text"), None)
    if text is None:
        raise WriterError(f"resposta do ato {act} sem bloco de texto")
    try:
        return json.loads(text)
    except json.JSONDecodeError as e:
        raise WriterError(f"JSON inválido na redação do ato {act}: {e}") from e
