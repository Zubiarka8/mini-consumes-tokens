"""Delivery channels. Delivery is simulated through a stream or a file."""

from __future__ import annotations

import asyncio
import sys
from abc import ABC, abstractmethod
from dataclasses import dataclass
from pathlib import Path
from typing import TextIO


@dataclass(frozen=True)
class Notification:
    recipient: str
    subject: str
    body: str
    channel: str = "console"

    def formatted(self) -> str:
        return f"To: {self.recipient}\nSubject: {self.subject}\n{self.body}\n"


class NotificationChannel(ABC):
    name: str = "abstract"

    def __init__(self) -> None:
        self.sent_count = 0

    @abstractmethod
    def deliver(self, notification: Notification) -> None:
        """Write the notification to its destination."""

    def send(self, notification: Notification) -> None:
        self.deliver(notification)
        self.sent_count += 1

    async def send_async(self, notification: Notification) -> None:
        await asyncio.sleep(0)
        self.send(notification)


class ConsoleChannel(NotificationChannel):
    name = "console"

    def __init__(self, stream: TextIO | None = None) -> None:
        super().__init__()
        self._stream = stream or sys.stdout

    def deliver(self, notification: Notification) -> None:
        self._stream.write(notification.formatted() + "\n")


class FileChannel(NotificationChannel):
    name = "file"

    def __init__(self, path: Path) -> None:
        super().__init__()
        self._path = path

    def deliver(self, notification: Notification) -> None:
        self._path.parent.mkdir(parents=True, exist_ok=True)
        with self._path.open("a", encoding="utf-8") as handle:
            handle.write(notification.formatted() + "\n")

    def read_all(self) -> str:
        return self._path.read_text(encoding="utf-8") if self._path.exists() else ""
