"""Sample buffers, tested without a GPU context."""
from collections import deque


class SampleBuffer:
    def __init__(self, size):
        self.values = deque(maxlen=size)

    def push(self, value):
        self.values.append(value)

    def series(self):
        return list(range(len(self.values))), list(self.values)


def moving_average(values, window):
    values = list(values)
    if len(values) < window:
        return None
    return sum(values[-window:]) / window


def over_threshold(value, threshold):
    return value is not None and value > threshold
