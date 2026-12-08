# Copyright (c) Meta Platforms, Inc. and affiliates.

from .attribute_helpers import builtin_races


MIN_PYTHON = (3, 14)


def main() -> None:
    builtin_races()
