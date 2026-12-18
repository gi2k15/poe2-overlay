import json
from pathlib import Path

from jsonschema import Draft202012Validator

from poe2route import paths


def load(name):
    return json.loads((paths.contract_dir() / name).read_text(encoding="utf-8"))


def load_example(name):
    return json.loads((paths.contract_dir() / "examples" / name).read_text(encoding="utf-8"))


def test_contract_schemas_are_valid():
    Draft202012Validator.check_schema(load("route.schema.json"))
    Draft202012Validator.check_schema(load("areas.schema.json"))


def test_contract_examples_validate():
    for ex in ["route-min.json", "route-full.json"]:
        assert not list(Draft202012Validator(load("route.schema.json")).iter_errors(load_example(ex)))


def test_generated_data_matches_contract():
    root = paths.repo_root()
    route = json.loads((root / "data/route.json").read_text(encoding="utf-8"))
    areas = json.loads((root / "data/areas.json").read_text(encoding="utf-8"))
    assert not list(Draft202012Validator(load("areas.schema.json")).iter_errors(areas))
    if route["generatedAt"] != "exemplo-manual":
        assert not list(Draft202012Validator(load("route.schema.json")).iter_errors(route))
