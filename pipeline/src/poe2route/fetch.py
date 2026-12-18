import hashlib
import json
import time
from collections.abc import Callable
from pathlib import Path
from typing import Any

import httpx

ATTEMPTS = 3


class FetchError(Exception):
    pass


class Fetcher:
    def __init__(
        self,
        cache_dir: Path,
        user_agent: str,
        transport: httpx.BaseTransport | None = None,
        sleep: Callable[[float], None] = time.sleep,
    ) -> None:
        self.cache_dir = cache_dir
        self.user_agent = user_agent
        self._sleep = sleep
        self._client = httpx.Client(
            transport=transport,
            headers={"User-Agent": user_agent},
            timeout=30,
            follow_redirects=True,
        )

    def _cache_path(self, url: str, params: dict | None) -> Path:
        key = url + json.dumps(sorted((params or {}).items()), default=str)
        return self.cache_dir / f"{hashlib.sha256(key.encode()).hexdigest()}.txt"

    def get_text(self, url: str, params: dict | None = None) -> str:
        last: Exception | None = None
        for attempt in range(ATTEMPTS):
            if attempt:
                self._sleep(1)
            try:
                resp = self._client.get(url, params=params)
            except httpx.TimeoutException as exc:
                last = exc
                continue
            except httpx.HTTPError as exc:
                raise FetchError(f"falha ao buscar {url}: {exc}") from exc
            if resp.status_code >= 500:
                last = FetchError(f"{url}: HTTP {resp.status_code}")
                continue
            if resp.status_code >= 400:
                raise FetchError(f"{url}: HTTP {resp.status_code}")
            path = self._cache_path(url, params)
            path.parent.mkdir(parents=True, exist_ok=True)
            path.write_text(resp.text, encoding="utf-8")
            return resp.text
        raise FetchError(f"{url}: falhou após {ATTEMPTS} tentativas ({last})")

    def get_json(self, url: str, params: dict | None = None) -> Any:
        text = self.get_text(url, params)
        try:
            return json.loads(text)
        except json.JSONDecodeError as exc:
            self._cache_path(url, params).unlink(missing_ok=True)
            raise FetchError(f"{url}: resposta não é JSON válido ({exc})") from exc

    def cached_text(self, url: str, params: dict | None = None) -> str | None:
        path = self._cache_path(url, params)
        return path.read_text(encoding="utf-8") if path.exists() else None
