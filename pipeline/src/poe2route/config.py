from dataclasses import dataclass
from pathlib import Path

import yaml

from . import paths


@dataclass(frozen=True)
class Config:
    user_agent: str


def load_config(path: Path | None = None) -> Config:
    path = path or paths.pipeline_dir() / "config.yaml"
    raw = yaml.safe_load(path.read_text(encoding="utf-8"))
    return Config(**raw)
