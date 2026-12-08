# PyTSAN's Interpreter Loop

PyTSAN uses a custom interpreter loop to hook reads (writes) from (to)
container objects that occur in pure Python code. For now, there is a separate
interpreter loop for each version of Python that is supported, contained in a
subdirectory named after the major/minor version (e.g. `interp/3.13`). Since we
only need to provide implementations for a small number of bytecodes, we
provide the definitions in a `bytecodes.c.h` file and use the upstream
interpreter generator to generate the interpreter loop definition for us.

PyTSAN's interpreter must provide a single initialization function,
`PyTSAN_InitInterp()`, that is called when the module is loaded:

```c
// Initialize the interpreter.
//
// Returns 0 on success or -1 with a Python exception set on error.
int PyTSAN_InitInterp();
```

Overridden opcodes should provide the documented semantics and use the C
interface defined in `c_src/pytsan.h` to integrate with the race detector.

## Supporting a new version of Python

The implementation details of adding an interpeter loop will vary based on
the version of Python being supported, but should roughly follow these steps:

1. Add a new subdirectory to `c_src/interp`. We'll call this `interp_dir`.
2. Add a new `bytecodes.c.h` file containing the overriden opcodes to the
   subdirectory from (1).
3. From the root of the CPython repo (checked out to the appropriate tag), run
   `python Tools/cases_generator/tier1_generator.py -o <interp_dir>/generated_cases.c.h Python/bytecodes.c <interp_dir>/bytecodes.c.h`.
4. Add an `interp.c` file to `interp_dir` that implements the interpreter loop
   by including the generated file from (3) and provides `PyTSAN_InitInterp()`.
5. Add the new `interp.c` to `build.rs`.

## License

The interpreter loops are derived from CPython. `bytecodes.c.h`,
`ceval_macros.h`, `borrowed.c.h`, and the generated `generated_cases.c.h` and
`opcode_targets.h` contain CPython code and are licensed under the Python
Software Foundation License Version 2. See `LICENSE-CPython`.
