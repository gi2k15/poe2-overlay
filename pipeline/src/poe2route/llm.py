"""Cliente do Claude (real e falso). A chave vem de ANTHROPIC_API_KEY no ambiente."""
from __future__ import annotations

from dataclasses import dataclass
from typing import Protocol

import anthropic

FALLBACK_BETA = "server-side-fallback-2026-07-01"


@dataclass
class LLMResponse:
    content: list[dict]
    stop_reason: str
    usage: dict
    model: str


class LLMClient(Protocol):
    def create(self, **params) -> LLMResponse: ...


class AnthropicClient:
    def __init__(self, refusal_fallback: bool):
        self._client = anthropic.Anthropic()
        self._fallback = refusal_fallback

    def create(self, **params) -> LLMResponse:
        if self._fallback:
            cm = self._client.beta.messages.stream(
                **params, betas=[FALLBACK_BETA], fallbacks="default"
            )
        else:
            cm = self._client.messages.stream(**params)
        with cm as stream:
            msg = stream.get_final_message()
        d = msg.model_dump(mode="json", exclude_none=True)
        return LLMResponse(
            content=d["content"],
            stop_reason=d.get("stop_reason", ""),
            usage=d.get("usage", {}),
            model=d.get("model", params.get("model", "")),
        )


class FakeClient:
    def __init__(self, responses: list[dict]):
        self._responses = list(responses)
        self.calls: list[dict] = []

    def create(self, **params) -> LLMResponse:
        self.calls.append(params)
        if not self._responses:
            raise AssertionError("FakeClient sem respostas")
        r = self._responses.pop(0)
        return LLMResponse(
            content=r["content"],
            stop_reason=r["stop_reason"],
            usage=r["usage"],
            model=r["model"],
        )
