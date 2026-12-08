# Integration tests

Each case is a `<name>.py` module with a `main()` function and a matching
`<name>.check` file. Both Buck and `runtests.sh` discover cases from these pairs
and run the same `test_integration.py` harness in a fresh process per case.
Shared helpers have no `.check` file and are not selected as cases.

The harness imports the case, enables PyTSAN, runs `main()`, and checks the race
log with FileCheck. This ordering lets cases save builtin aliases before
instrumentation is enabled. Cases must not enable PyTSAN themselves. A case can
declare `MIN_PYTHON = (3, 14)` to skip runtimes that lack its instrumentation.

Checks use the default `CHECK` prefix. Buck packages LLVM FileCheck; the OSS
runner uses FileCheck.py. Use their common regex syntax: `[0-9]+` for digits,
explicit grouping for alternatives such as `{{(read|write)}}`, and no named
FileCheck variable captures. The harness supplies a blank line for an empty log
so negative-only checks such as `global_locked.check` work with both checkers.

Run the full OSS suite with `integration_tests/runtests.sh`. After installing
PyTSAN and the requirements, run one case from the project root with:

```bash
PYTSAN_CASE=attributes_instance python3 -m unittest integration_tests.test_integration
```

In fbsource, the corresponding targets are `fbcode//pytsan:attributes_instance_314`
and `fbcode//pytsan:attributes_instance_314t`. New pairs are included automatically.
Ordinary unit tests, including attribute negative and semantic tests, live in
`python/tests/test_*.py` and are discovered separately by both runners.
