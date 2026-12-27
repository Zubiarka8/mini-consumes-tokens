"""Pure lap bookkeeping, tested without Kivy."""


def format_seconds(seconds):
    minutes, rest = divmod(seconds, 60)
    return f"{int(minutes):02d}:{rest:04.1f}"


def split_since(laps, elapsed):
    return elapsed - (laps[-1] if laps else 0)


class LapLog:
    def __init__(self):
        self.laps = []

    def record(self, elapsed):
        split = split_since(self.laps, elapsed)
        self.laps.append(elapsed)
        return split

    def best(self):
        splits = [b - a for a, b in zip([0] + self.laps, self.laps)]
        return min(splits) if splits else None
