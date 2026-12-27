"""Report formatting, tested without packaging installed."""


def status_line(name, pinned, verdict):
    return f"{name:<20} {pinned:<12} {verdict}"


def summary(verdicts):
    failed = sum(1 for verdict in verdicts if verdict != "ok")
    return "all pins satisfy their requirements" if failed == 0 else f"{failed} pin(s) need attention"
