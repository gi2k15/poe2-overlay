from dataclasses import dataclass, field
from pathlib import Path

import yaml

from . import paths


@dataclass
class Source:
    id: str
    name: str
    url: str
    license: str
    kind: str
    domain: str
    acts: list[int] = field(default_factory=list)
    authoritative_for: list[str] = field(default_factory=list)
    game_version: str | None = None


def load_sources(path: Path | None = None) -> dict[str, Source]:
    path = path or paths.pipeline_dir() / "sources.yaml"
    raw = yaml.safe_load(path.read_text(encoding="utf-8"))
    return {item["id"]: Source(**item) for item in raw}
