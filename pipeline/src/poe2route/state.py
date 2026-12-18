"""Estado incremental da geração: hashes das partes e versão do prompt por ato."""
import json
from dataclasses import dataclass, field
from pathlib import Path

from . import paths


@dataclass
class ActState:
    hashes: dict[str, str]
    prompt_version: str
    generated_at: str
    model: str


@dataclass
class State:
    acts: dict[int, ActState] = field(default_factory=dict)


def load_state(path: Path | None = None) -> State:
    path = path or paths.state_dir() / "state.json"
    if not path.exists():
        return State()
    raw = json.loads(path.read_text(encoding="utf-8"))
    return State({int(k): ActState(**v) for k, v in raw.get("acts", {}).items()})


def save_state(state: State, path: Path | None = None) -> None:
    path = path or paths.state_dir() / "state.json"
    path.parent.mkdir(parents=True, exist_ok=True)
    data = {"acts": {str(k): vars(v) for k, v in state.acts.items()}}
    path.write_text(json.dumps(data, indent=2, sort_keys=True) + "\n", encoding="utf-8")


def acts_to_regenerate(
    state: State,
    hashes: dict[int, dict[str, str]],
    prompt_version: str,
    force: set[int],
) -> list[int]:
    out = []
    for act in sorted(hashes):
        st = state.acts.get(act)
        if (
            act in force
            or st is None
            or st.hashes != hashes[act]
            or st.prompt_version != prompt_version
        ):
            out.append(act)
    return out
