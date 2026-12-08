# Copyright (c) Meta Platforms, Inc. and affiliates.

from types import ModuleType

from .attribute_helpers import attribute_races


MIN_PYTHON = (3, 14)


def main() -> None:
    attribute_races(ModuleType("attribute_test_module"))
