"""Construtores de respostas para o FakeClient."""

_DEFAULT_USAGE = {"input_tokens": 1000, "output_tokens": 100}


def resp(content, stop, usage=None):
    return {
        "content": content,
        "stop_reason": stop,
        "usage": dict(usage or _DEFAULT_USAGE),
        "model": "claude-sonnet-5-5",
    }


def text_resp(text, stop):
    return resp([{"type": "text", "text": text}], stop)


def search_block_resp(urls, stop):
    content = [
        {"type": "server_tool_use", "id": "srv_1", "name": "web_search", "input": {"query": "q"}},
        {
            "type": "web_search_tool_result",
            "tool_use_id": "srv_1",
            "content": [
                {"type": "web_search_result", "url": u, "title": "t", "encrypted_content": "x"}
                for u in urls
            ],
        },
    ]
    usage = {**_DEFAULT_USAGE, "server_tool_use": {"web_search_requests": 1}}
    return resp(content, stop, usage)


def record_resp(facts, stop):
    return resp(
        [{"type": "tool_use", "id": "tu_1", "name": "record_facts", "input": {"facts": facts}}],
        stop,
    )


def fact(statement, urls, kind="quest", area=""):
    return {"statement": statement, "urls": list(urls), "kind": kind, "area": area}
