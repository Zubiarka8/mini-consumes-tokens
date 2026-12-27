import os
import threading


class ProgressPercentage:
    """Upload callback, called by the transfer manager with bytes sent."""

    def __init__(self, filename):
        self._filename = filename
        self._size = float(os.path.getsize(filename))
        self._seen = 0
        self._lock = threading.Lock()

    def __call__(self, bytes_amount):
        with self._lock:
            self._seen += bytes_amount
            print(f"{self._filename}: {percent(self._seen, self._size):.0f}%")


def percent(seen, size):
    return 100.0 if size == 0 else seen / size * 100
