from datetime import datetime, timezone

_fixed = None


def now() -> datetime:
    """Current UTC time; tests pin it with `freeze` to cross return windows."""
    return _fixed or datetime.now(timezone.utc)


def freeze(moment: datetime | None) -> None:
    global _fixed
    _fixed = moment


def stamp(moment: datetime | None = None) -> str:
    return (moment or now()).strftime("%Y-%m-%dT%H:%M:%S")


def parse(value: str) -> datetime:
    return datetime.strptime(value, "%Y-%m-%dT%H:%M:%S").replace(tzinfo=timezone.utc)
