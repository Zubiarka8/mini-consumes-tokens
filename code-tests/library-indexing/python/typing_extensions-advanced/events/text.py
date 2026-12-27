"""Plain formatting, tested without typing_extensions installed."""


def label(kind, order_id):
    return f"[{kind}] order {order_id}"


def with_note(text, note):
    return f"{text}: {note}" if note else text
