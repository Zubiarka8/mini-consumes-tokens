"""Command-line entry point."""

from __future__ import annotations

import argparse
import sys
from collections.abc import Sequence
from typing import TextIO

from store.application import StoreApplication, build_application
from store.common.errors import StoreError
from store.configuration import load_configuration
from store.constants import APPLICATION_NAME, APPLICATION_VERSION
from store.interface.commands import ALL_COMMANDS, Command
from store.interface.sample_data import seed_sample_data


def build_parser(commands: Sequence[Command]) -> argparse.ArgumentParser:
    parser = argparse.ArgumentParser(prog=APPLICATION_NAME)
    parser.add_argument("--version", action="version", version=APPLICATION_VERSION)
    subparsers = parser.add_subparsers(dest="command", required=True)
    for command in commands:
        sub = subparsers.add_parser(command.name, help=command.help)
        command.configure(sub)
        sub.set_defaults(handler=command)
    return parser


def prepare_application(stream: TextIO) -> StoreApplication:
    configuration = load_configuration()
    app = build_application(configuration, stream=stream)
    if configuration.seed_sample_data:
        seed_sample_data(app)
    return app


def main(argv: Sequence[str] | None = None, stdout: TextIO | None = None) -> int:
    out = stdout or sys.stdout
    parser = build_parser([command_class() for command_class in ALL_COMMANDS])
    args = parser.parse_args(argv)
    app = prepare_application(out)
    try:
        return args.handler.run(app, args, out)
    except StoreError as error:
        out.write(f"error: {error}\n")
        return 2


if __name__ == "__main__":
    raise SystemExit(main())
