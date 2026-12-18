from dataclasses import dataclass

from poe2route.wiki import strip_wikitext


@dataclass
class Reward:
    act: int
    area_name: str
    objective: str
    reward: str


def parse_rewards(section: str, act: int) -> list[Reward]:
    rows: list[list[str]] = []
    for line in section.splitlines():
        if line.startswith("| ") and "||" in line:
            cells = [c.strip() for c in line[2:].split("||")]
            while len(cells) < 3:
                cells.append("")
            rows.append([cells[0], cells[1], " ".join(cells[2:]), []])
        elif line.startswith("*") and rows:
            rows[-1][3].append(strip_wikitext(line.lstrip("*")))
    result = []
    for area, objective, reward, extras in rows:
        parts = [strip_wikitext(reward), *extras]
        result.append(
            Reward(
                act,
                strip_wikitext(area),
                strip_wikitext(objective),
                "; ".join(p for p in parts if p),
            )
        )
    return result
