"""Conferência dos mapas de zona (campo layouts do route.json)."""
from .fetch import FetchError, Fetcher
from .validate import Issue

# Zonas sem mapa nas duas fontes: a falta é esperada e não gera aviso.
NO_LAYOUT = frozenset({"G1_1", "G2_6", "G4_5_1"})


def layout_issues(route: dict, areas_rows: list[dict]) -> list[Issue]:
    layouts = route.get("layouts")
    if layouts is None:
        return []

    issues: list[Issue] = []
    by_id = {r["id"]: r for r in areas_rows}
    areas = layouts["areas"]
    for area_id, entry in areas.items():
        row = by_id.get(area_id)
        act = row["act"] if row else None
        where = f"layouts / {area_id}"
        if row is None:
            issues.append(Issue("error", act, where, f"área {area_id} não existe em areas.json"))
        if entry["source"] not in layouts["sources"]:
            issues.append(Issue("error", act, where, f"fonte {entry['source']} não está em layouts.sources"))

    warned: set[str] = set()
    for a in route["acts"]:
        # as fontes só têm mapas dos Atos 1 a 4
        if a["act"] > 4:
            continue
        for v in a["zones"]:
            area_id = v["areaId"]
            ids = [area_id, *v.get("altAreaIds", [])]
            if area_id in NO_LAYOUT or area_id in warned or any(i in areas for i in ids):
                continue
            warned.add(area_id)
            issues.append(Issue(
                "warning", a["act"], f"ato {a['act']} / {area_id}",
                f"zona sem mapa em layouts: {area_id}",
            ))
    return issues


def layout_tree_issues(fetcher: Fetcher, route: dict) -> list[Issue]:
    """Confere online se cada imagem existe no commit fixo; falha do GitHub é só aviso."""
    layouts = route.get("layouts")
    if layouts is None:
        return []

    issues: list[Issue] = []
    areas = layouts["areas"]
    used = {entry["source"] for entry in areas.values()}
    # fonte fora de layouts.sources já é erro em layout_issues
    for name, source in layouts["sources"].items():
        if name not in used:
            continue
        url = f"https://api.github.com/repos/{source['repo']}/git/trees/{source['commit']}"
        try:
            data = fetcher.get_json(url, {"recursive": "1"})
            if not isinstance(data, dict) or "tree" not in data:
                raise FetchError(f"{url}: resposta sem tree")
            if data.get("truncated"):
                raise FetchError(f"{url}: árvore truncada")
        except FetchError as e:
            issues.append(Issue("warning", None, "layouts", f"árvore de layouts não conferida: {e}"))
            continue
        files = {item["path"] for item in data["tree"] if item["type"] == "blob"}
        for area_id, entry in areas.items():
            if entry["source"] != name:
                continue
            for image in entry["images"]:
                path = f"{source['basePath']}/{image}"
                if path not in files:
                    issues.append(Issue(
                        "error", None, f"layouts / {area_id}",
                        f"arquivo de layout não existe em {source['repo']}: {path}",
                    ))
    return issues
