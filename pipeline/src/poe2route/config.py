from dataclasses import dataclass
from pathlib import Path
from typing import Any

import yaml

from . import paths


@dataclass(frozen=True)
class Config:
    models: dict[str, str]
    max_tokens: dict[str, int]
    effort: dict[str, str]
    web_search: dict[str, Any]
    max_research_turns: int
    budget_usd_per_run: float
    estimated_usd_per_act: float
    prices: dict[str, dict[str, float]]
    web_search_usd_per_1000: float
    refusal_fallback: bool
    large_diff: dict[str, float]
    user_agent: str


def load_config(path: Path | None = None) -> Config:
    path = path or paths.pipeline_dir() / "config.yaml"
    raw = yaml.safe_load(path.read_text(encoding="utf-8"))
    return Config(**raw)
