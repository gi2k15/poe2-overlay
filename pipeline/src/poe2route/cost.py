"""Medição de custo por execução, com teto de orçamento."""
from __future__ import annotations

from .config import Config


class BudgetExceeded(Exception):
    pass


class PriceError(KeyError):
    """Modelo sem preço em config.yaml; não é erro de rascunho e deve interromper a execução."""

    def __str__(self) -> str:
        return str(self.args[0]) if self.args else ""


class CostMeter:
    def __init__(self, cfg: Config):
        self.cfg = cfg
        self.total = 0.0
        self.per_act: dict[int, float] = {}
        self.searches = 0

    def _price(self, model: str) -> dict:
        prices = self.cfg.prices
        if model in prices:
            return prices[model]
        matches = [k for k in prices if model.startswith(k)]
        if not matches:
            raise PriceError(f"preço do modelo {model} ausente em config.yaml")
        return prices[max(matches, key=len)]

    def add(self, model: str, usage: dict, act: int | None = None) -> float:
        p = self._price(model)
        inp = (usage.get("input_tokens") or 0) + (usage.get("cache_creation_input_tokens") or 0)
        cost = (
            inp * p["input"]
            + (usage.get("output_tokens") or 0) * p["output"]
            + (usage.get("cache_read_input_tokens") or 0) * p["cache_read"]
        ) / 1_000_000
        n = (usage.get("server_tool_use") or {}).get("web_search_requests") or 0
        cost += n * self.cfg.web_search_usd_per_1000 / 1000
        self.searches += n
        self.total += cost
        if act is not None:
            self.per_act[act] = self.per_act.get(act, 0.0) + cost
        return cost

    def can_start_act(self) -> bool:
        return self.total + self.cfg.estimated_usd_per_act <= self.cfg.budget_usd_per_run

    def check(self) -> None:
        if self.total >= self.cfg.budget_usd_per_run:
            raise BudgetExceeded(
                f"teto de US${self.cfg.budget_usd_per_run:.2f} atingido (gasto US${self.total:.2f})"
            )
