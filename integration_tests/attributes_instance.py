# Copyright (c) Meta Platforms, Inc. and affiliates.

from .attribute_helpers import Shared, attribute_races


MIN_PYTHON = (3, 14)


def main() -> None:
    attribute_races(Shared())
