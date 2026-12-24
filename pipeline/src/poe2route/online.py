"""Leituras compartilhadas pelos comandos que consultam a rede."""
from __future__ import annotations

import json

from . import paths


def load_facts(root, acts) -> dict[int, list[dict]]:
    out: dict[int, list[dict]] = {}
    for n in acts:
        p = paths.state_dir(root) / "facts" / f"act-{n}.json"
        if p.exists():
            out[n] = json.loads(p.read_text(encoding="utf-8"))
    return out
