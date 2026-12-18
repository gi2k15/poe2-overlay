import re
from html.parser import HTMLParser

_IGNORED = {"script", "style", "nav"}


class _Extractor(HTMLParser):
    def __init__(self) -> None:
        super().__init__()
        self._depth = 0
        self.parts: list[str] = []

    def handle_starttag(self, tag, attrs):
        if tag in _IGNORED:
            self._depth += 1

    def handle_endtag(self, tag):
        if tag in _IGNORED and self._depth:
            self._depth -= 1

    def handle_data(self, data):
        if not self._depth:
            self.parts.append(data)


def html_to_text(html: str) -> str:
    parser = _Extractor()
    parser.feed(html)
    parser.close()
    return re.sub(r"\s+", " ", " ".join(parser.parts)).strip()
