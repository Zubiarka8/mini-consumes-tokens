"""Report tables and their formatters (text and CSV)."""

from __future__ import annotations

import csv
import io
from abc import ABC, abstractmethod
from dataclasses import dataclass, field

from store.common.text import format_table


@dataclass
class ReportTable:
    title: str
    headers: list[str]
    rows: list[list[object]] = field(default_factory=list)

    def add_row(self, *cells: object) -> None:
        if len(cells) != len(self.headers):
            raise ValueError("row width does not match the headers")
        self.rows.append(list(cells))

    def __len__(self) -> int:
        return len(self.rows)


class ReportFormatter(ABC):
    extension: str = "txt"

    @abstractmethod
    def format(self, table: ReportTable) -> str:
        """Render a table as text."""


class TextFormatter(ReportFormatter):
    extension = "txt"

    def format(self, table: ReportTable) -> str:
        body = format_table(table.headers, table.rows)
        return f"{table.title}\n{'=' * len(table.title)}\n{body}\n"


class CsvFormatter(ReportFormatter):
    extension = "csv"

    def format(self, table: ReportTable) -> str:
        buffer = io.StringIO()
        writer = csv.writer(buffer, lineterminator="\n")
        writer.writerow(table.headers)
        writer.writerows(table.rows)
        return buffer.getvalue()


def formatter_for(name: str) -> ReportFormatter:
    formatters: dict[str, ReportFormatter] = {"text": TextFormatter(), "csv": CsvFormatter()}
    return formatters[name]
