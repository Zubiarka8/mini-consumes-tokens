"""Parsing helpers, tested without the network."""


def items_of(payload):
    return [item for item in payload.get("items", []) if item.get("id")]


def next_cursor(payload):
    return payload.get("next") or None


def chunk_count(total, chunk_size):
    return -(-total // chunk_size)
