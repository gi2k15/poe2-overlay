"""Migração única dos passos `buff` para o campo `reward` do passo da luta."""
import argparse
import copy
import json
import re
import sys
from pathlib import Path

from poe2route.areas import dump_json

BUFF_RE = re.compile(r"\{buff:[^{}]+\}")

OWN_STEP: dict[str, tuple[str, str]] = {
    "G3_16": (
        "No altar, sacrifique o Sacrificial Heart (obtido matando inimigos).",
        "{buff:+2 pontos de passiva de Weapon Set} (permanente)",
    ),
    "G4_5_1": (
        "Na Chapel, reze à Goddess of Justice.",
        "à escolha: {buff:+30% de recuperação de vida por flasks ou +30% de recuperação de mana por flasks}"
        " (permanente, dá para trocar)",
    ),
}


def reward_text(buff_text: str) -> str:
    t = buff_text.rstrip()
    if t.endswith("."):
        t = t[:-1]
    if t.startswith("Ganhe "):
        return t[len("Ganhe "):]
    if t.startswith("Escolha uma recompensa permanente: "):
        return "à escolha, permanente: " + t[len("Escolha uma recompensa permanente: "):]
    return t


def buff_markups(route: dict) -> list[dict]:
    out = []
    for a in route["acts"]:
        for v in a["zones"]:
            for s in v["steps"]:
                for field in ("text", "reward"):
                    for m in BUFF_RE.finditer(s.get(field, "")):
                        out.append({"act": a["act"], "areaId": v["areaId"], "buff": m.group(0)})
    return out


def _with_reward(step: dict, reward: str) -> dict:
    new = {}
    for k, val in step.items():
        if k == "reward":
            continue
        new[k] = val
        if k == "text":
            new["reward"] = reward
    return new


def _merge_into(host: dict, buff: dict) -> dict:
    rw = reward_text(buff["text"])
    if host.get("reward"):
        rw = host["reward"] + "; " + rw
    merged = _with_reward(host, rw)
    merged["sources"] = list(dict.fromkeys([*host["sources"], *buff["sources"]]))
    return merged


def _migrate_visit(v: dict) -> tuple[int, int]:
    steps = v["steps"]
    out: list[dict] = []
    pending: list[dict] = []  # buffs sem hospedeiro (início da visita)
    fused = own = 0
    for s in steps:
        if s["kind"] != "buff":
            host = s
            for b in pending:
                host = _merge_into(host, b)
                fused += 1
            pending = []
            out.append(host)
            continue
        if not out:
            pending.append(s)
            continue
        host = out[-1]
        if host["kind"] in ("move", "waypoint"):
            if v["areaId"] not in OWN_STEP:
                raise ValueError(f"buff sem decisão explícita em {v['areaId']} (hospedeiro {host['kind']})")
            text, reward = OWN_STEP[v["areaId"]]
            q = {"text": text, "reward": reward, "kind": "quest",
                 "optional": s.get("optional", False), "sources": list(s["sources"])}
            out.append(q)
            own += 1
        else:
            out[-1] = _merge_into(host, s)
            fused += 1
    if pending:
        raise ValueError(f"visita {v['areaId']} só tem passos buff")
    v["steps"] = out
    return fused, own


def migrate(route: dict) -> dict:
    return _migrate(route)[0]


def _migrate(route: dict) -> tuple[dict, tuple[int, int]]:
    r = copy.deepcopy(route)
    stats = [0, 0]
    for a in r["acts"]:
        for v in a["zones"]:
            f, o = _migrate_visit(v)
            stats[0] += f
            stats[1] += o
    return r, (stats[0], stats[1])


def main(argv=None) -> int:
    p = argparse.ArgumentParser()
    g = p.add_mutually_exclusive_group(required=True)
    g.add_argument("--dump-buffs", action="store_true")
    g.add_argument("--write", action="store_true")
    p.add_argument("path", type=Path)
    args = p.parse_args(argv)
    route = json.loads(args.path.read_text(encoding="utf-8"))
    if args.dump_buffs:
        sys.stdout.write(dump_json(buff_markups(route)))
        return 0
    before = sum(len(v["steps"]) for a in route["acts"] for v in a["zones"])
    new, (fused, own) = _migrate(route)
    after = sum(len(v["steps"]) for a in new["acts"] for v in a["zones"])
    args.path.write_text(dump_json(new), encoding="utf-8")
    print(f"passos: {before} -> {after} (fundidos: {fused}, próprios: {own})")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
