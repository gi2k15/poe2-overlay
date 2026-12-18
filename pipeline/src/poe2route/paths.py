import os
from pathlib import Path


def repo_root() -> Path:
    env = os.environ.get("POE2ROUTE_ROOT")
    if env:
        return Path(env)
    for parent in Path(__file__).resolve().parents:
        if (parent / "contract").is_dir() and (parent / "data").is_dir():
            return parent
    raise RuntimeError("raiz do repositório não encontrada (contract/ e data/)")


def _root(root: Path | None) -> Path:
    return repo_root() if root is None else root


def data_dir(root: Path | None = None) -> Path:
    return _root(root) / "data"


def contract_dir(root: Path | None = None) -> Path:
    return _root(root) / "contract"


def pipeline_dir(root: Path | None = None) -> Path:
    return _root(root) / "pipeline"


def state_dir(root: Path | None = None) -> Path:
    return pipeline_dir(root) / "state"


def cache_dir(root: Path | None = None) -> Path:
    return pipeline_dir(root) / ".cache"


def out_dir(root: Path | None = None) -> Path:
    return pipeline_dir(root) / "out"
