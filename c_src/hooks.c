// Copyright (c) Meta Platforms, Inc. and affiliates.

#include "Python.h"

#include "internal/pycore_pystate.h"

#include <stdbool.h>
#include <stdlib.h>
#include <string.h>

#include "pytsan.h"

#define ARRAY_SIZE(arr) (sizeof(arr) / sizeof((arr)[0]))

typedef struct {
    const char* method_name;
    PyCFunction replacement;
    PyCFunction* original;
} Hook;

#define DEFINE_METH_NOARGS_HOOK(name, hook_func)                        \
static PyCFunction name##_original;                                      \
static PyObject* name(PyObject* self, PyObject* args) {                  \
    if (hook_func(self)) {                                               \
        return NULL;                                                     \
    }                                                                    \
    return name##_original(self, args);                                  \
}

#define DEFINE_METH_O_HOOK(name, hook_func)                              \
static PyCFunction name##_original;                                      \
static PyObject* name(PyObject* self, PyObject* args) {                  \
    if (hook_func(self)) {                                               \
        return NULL;                                                     \
    }                                                                    \
    return name##_original(self, args);                                  \
}

#define DEFINE_METH_KEYWORDS_HOOK(name, hook_func)                       \
static PyCFunctionWithKeywords name##_original;                          \
static PyObject* name(PyObject* self, PyObject* args, PyObject* kwds) {  \
    if (hook_func(self)) {                                               \
        return NULL;                                                     \
    }                                                                    \
    return name##_original(self, args, kwds);                            \
}

#define DEFINE_METH_FASTCALL_HOOK(name, hook_func)                                \
static PyCFunctionFast name##_original;                                           \
static PyObject* name(PyObject* self, PyObject* const *args, Py_ssize_t nargs) {  \
    if (hook_func(self)) {                                                        \
        return NULL;                                                              \
    }                                                                             \
    return name##_original(self, args, nargs);                                    \
}

#define DEFINE_METH_FASTCALL_KEYWORDS_HOOK(name, hook_func)                                               \
static PyCFunctionFastWithKeywords name##_original;                                                       \
static PyObject* name(PyObject* self, PyObject* const *args, Py_ssize_t nargs, PyObject* kwnames) {       \
    if (hook_func(self)) {                                                                                \
        return NULL;                                                                                      \
    }                                                                                                     \
    return name##_original(self, args, nargs, kwnames);                                                   \
}

#define HOOK(method_name, hook_func) {(method_name), _PyCFunction_CAST(hook_func), (PyCFunction*) &(hook_func##_original)}
#define ALIAS_HOOK(method_name, hook_func) {(method_name), _PyCFunction_CAST(hook_func), NULL}

#define DEFINE_LOCK_ACQUIRE_HOOK(name, release)                           \
static PyCFunctionWithKeywords name##_original;                          \
static PyObject* name(PyObject* self, PyObject* args, PyObject* kwds) {  \
    PyObject* result = name##_original(self, args, kwds);                 \
    if (result == Py_True && PyTSAN_HandleLock(self) < 0) {               \
        PyObject* error = PyErr_GetRaisedException();                    \
        PyObject* released = release##_original(self, NULL);            \
        Py_XDECREF(released);                                            \
        Py_DECREF(result);                                               \
        PyErr_SetRaisedException(error);                                 \
        return NULL;                                                     \
    }                                                                    \
    return result;                                                       \
}

DEFINE_METH_O_HOOK(PyTSAN_lock_release, PyTSAN_HandleUnlock)
// install_hooks() captures the original acquire pointers at runtime.
// NOLINTNEXTLINE(facebook-avoid-non-const-global-variables)
DEFINE_LOCK_ACQUIRE_HOOK(PyTSAN_lock_acquire, PyTSAN_lock_release)

static Hook lock_hooks[] = {
  HOOK("acquire", PyTSAN_lock_acquire),
  HOOK("release", PyTSAN_lock_release),
  ALIAS_HOOK("acquire_lock", PyTSAN_lock_acquire),
  ALIAS_HOOK("release_lock", PyTSAN_lock_release),
  ALIAS_HOOK("__enter__", PyTSAN_lock_acquire),
  ALIAS_HOOK("__exit__", PyTSAN_lock_release)
};

DEFINE_METH_O_HOOK(PyTSAN_rlock_release, PyTSAN_HandleUnlock)
// NOLINTNEXTLINE(facebook-avoid-non-const-global-variables)
DEFINE_LOCK_ACQUIRE_HOOK(PyTSAN_rlock_acquire, PyTSAN_rlock_release)

static const Hook rlock_hooks[] = {
  HOOK("acquire", PyTSAN_rlock_acquire),
  HOOK("release", PyTSAN_rlock_release),
  ALIAS_HOOK("__enter__", PyTSAN_rlock_acquire),
  ALIAS_HOOK("__exit__", PyTSAN_rlock_release)
};

// Dict hooks - Read operations
DEFINE_METH_O_HOOK(PyTSAN_dict___contains__, PyTSAN_HandleRead)
DEFINE_METH_O_HOOK(PyTSAN_dict___getitem__, PyTSAN_HandleRead)
DEFINE_METH_NOARGS_HOOK(PyTSAN_dict___sizeof__, PyTSAN_HandleRead)
DEFINE_METH_FASTCALL_HOOK(PyTSAN_dict_get, PyTSAN_HandleRead)
DEFINE_METH_NOARGS_HOOK(PyTSAN_dict_keys, PyTSAN_HandleRead)
DEFINE_METH_NOARGS_HOOK(PyTSAN_dict_items, PyTSAN_HandleRead)
DEFINE_METH_NOARGS_HOOK(PyTSAN_dict_values, PyTSAN_HandleRead)
DEFINE_METH_NOARGS_HOOK(PyTSAN_dict_copy, PyTSAN_HandleRead)
DEFINE_METH_NOARGS_HOOK(PyTSAN_dict___reversed__, PyTSAN_HandleRead)

// Dict hooks - Write operations
DEFINE_METH_NOARGS_HOOK(PyTSAN_dict_clear, PyTSAN_HandleWrite)
DEFINE_METH_KEYWORDS_HOOK(PyTSAN_dict_update, PyTSAN_HandleWrite)
DEFINE_METH_FASTCALL_HOOK(PyTSAN_dict_setdefault, PyTSAN_HandleWrite)
DEFINE_METH_FASTCALL_HOOK(PyTSAN_dict_pop, PyTSAN_HandleWrite)
DEFINE_METH_NOARGS_HOOK(PyTSAN_dict_popitem, PyTSAN_HandleWrite)

static const Hook dict_hooks[] = {
  // Reads
  HOOK("__contains__", PyTSAN_dict___contains__),
  HOOK("__getitem__", PyTSAN_dict___getitem__),
  HOOK("__sizeof__", PyTSAN_dict___sizeof__),
  HOOK("get", PyTSAN_dict_get),
  HOOK("keys", PyTSAN_dict_keys),
  HOOK("items", PyTSAN_dict_items),
  HOOK("values", PyTSAN_dict_values),
  HOOK("copy", PyTSAN_dict_copy),
  HOOK("__reversed__", PyTSAN_dict___reversed__),
  // Writes
  HOOK("clear", PyTSAN_dict_clear),
  HOOK("update", PyTSAN_dict_update),
  // Technically this is a conditional write, but treat it conservatively as
  // always writing to the dictionary.
  HOOK("setdefault", PyTSAN_dict_setdefault),
  HOOK("pop", PyTSAN_dict_pop),
  HOOK("popitem", PyTSAN_dict_popitem),
};

// List hooks - Read operations
DEFINE_METH_O_HOOK(PyTSAN_list___getitem__, PyTSAN_HandleRead)
DEFINE_METH_NOARGS_HOOK(PyTSAN_list___reversed__, PyTSAN_HandleRead)
DEFINE_METH_NOARGS_HOOK(PyTSAN_list___sizeof__, PyTSAN_HandleRead)
DEFINE_METH_NOARGS_HOOK(PyTSAN_list_copy, PyTSAN_HandleRead)
DEFINE_METH_FASTCALL_HOOK(PyTSAN_list_index, PyTSAN_HandleRead)
DEFINE_METH_O_HOOK(PyTSAN_list_count, PyTSAN_HandleRead)

// List hooks - Write operations
DEFINE_METH_NOARGS_HOOK(PyTSAN_list_clear, PyTSAN_HandleWrite)
DEFINE_METH_O_HOOK(PyTSAN_list_append, PyTSAN_HandleWrite)
DEFINE_METH_FASTCALL_HOOK(PyTSAN_list_insert, PyTSAN_HandleWrite)
DEFINE_METH_O_HOOK(PyTSAN_list_extend, PyTSAN_HandleWrite)
DEFINE_METH_FASTCALL_HOOK(PyTSAN_list_pop, PyTSAN_HandleWrite)
DEFINE_METH_O_HOOK(PyTSAN_list_remove, PyTSAN_HandleWrite)
DEFINE_METH_NOARGS_HOOK(PyTSAN_list_reverse, PyTSAN_HandleWrite)
DEFINE_METH_FASTCALL_KEYWORDS_HOOK(PyTSAN_list_sort, PyTSAN_HandleWrite)

static const Hook list_hooks[] = {
  // Reads
  HOOK("__getitem__", PyTSAN_list___getitem__),
  HOOK("__reversed__", PyTSAN_list___reversed__),
  HOOK("__sizeof__", PyTSAN_list___sizeof__),
  HOOK("copy", PyTSAN_list_copy),
  HOOK("index", PyTSAN_list_index),
  HOOK("count", PyTSAN_list_count),
  // Writes
  HOOK("clear", PyTSAN_list_clear),
  HOOK("append", PyTSAN_list_append),
  HOOK("insert", PyTSAN_list_insert),
  HOOK("extend", PyTSAN_list_extend),
  HOOK("pop", PyTSAN_list_pop),
  HOOK("remove", PyTSAN_list_remove),
  HOOK("reverse", PyTSAN_list_reverse),
  HOOK("sort", PyTSAN_list_sort),
};

// The original vectorcalls are captured at runtime when hooks are installed.
// NOLINTBEGIN(facebook-avoid-non-const-global-variables)
#define DEFINE_ATTRIBUTE_BUILTIN(name, min_args, max_args, hook)               \
static vectorcallfunc name##_vectorcall_original;                             \
static PyObject* name##_vectorcall(                                          \
    PyObject* callable, PyObject* const* args, size_t nargsf, PyObject* kwnames) { \
    Py_ssize_t nargs = PyVectorcall_NARGS(nargsf);                             \
    if ((kwnames == NULL || PyTuple_GET_SIZE(kwnames) == 0) &&                 \
        nargs >= min_args && nargs <= max_args && PyUnicode_Check(args[1])) { \
        if (hook(args[0], args[1]) < 0) {                                    \
            return NULL;                                                     \
        }                                                                    \
    }                                                                        \
    return name##_vectorcall_original(callable, args, nargsf, kwnames);        \
}

DEFINE_ATTRIBUTE_BUILTIN(getattr, 2, 3, PyTSAN_HandleAttrRead)
DEFINE_ATTRIBUTE_BUILTIN(hasattr, 2, 2, PyTSAN_HandleAttrRead)
DEFINE_ATTRIBUTE_BUILTIN(setattr, 3, 3, PyTSAN_HandleAttrWrite)
DEFINE_ATTRIBUTE_BUILTIN(delattr, 2, 2, PyTSAN_HandleAttrWrite)
// NOLINTEND(facebook-avoid-non-const-global-variables)

static int install_attribute_builtins(void) {
    const char* names[] = {"getattr", "hasattr", "setattr", "delattr"};
    vectorcallfunc replacements[] = {
        getattr_vectorcall, hasattr_vectorcall, setattr_vectorcall, delattr_vectorcall
    };
    vectorcallfunc* originals[] = {
        &getattr_vectorcall_original, &hasattr_vectorcall_original,
        &setattr_vectorcall_original, &delattr_vectorcall_original
    };
    PyObject* builtins = PyEval_GetBuiltins();
    PyObject* functions[ARRAY_SIZE(names)];
    for (size_t i = 0; i < ARRAY_SIZE(names); i++) {
        functions[i] = PyDict_GetItemString(builtins, names[i]);
        if (functions[i] == NULL || !PyCFunction_Check(functions[i]) ||
            strcmp(((PyCFunctionObject*)functions[i])->m_ml->ml_name, names[i]) != 0 ||
            PyVectorcall_Function(functions[i]) == NULL) {
            PyErr_Format(PyExc_RuntimeError, "unsupported builtins.%s", names[i]);
            return -1;
        }
    }
    for (size_t i = 0; i < ARRAY_SIZE(names); i++) {
        *originals[i] = PyVectorcall_Function(functions[i]);
        // Changing ml_meth would also change the builtin's hash and equality.
        ((PyCFunctionObject*)functions[i])->vectorcall = replacements[i];
    }
    return 0;
}

typedef struct {
    const Hook* hooks;
    size_t num_hooks;
    PyMethodDescrObject* methods[];
} HookBinding;

static bool is_method_descr(PyObject* obj) {
    return Py_TYPE(obj) == &PyMethodDescr_Type;
}

static PyMethodDescrObject* get_method(PyTypeObject* type, const char* name) {
    PyObject *result = PyObject_GetAttrString((PyObject*) type, name);
    if (result == NULL) {
        return NULL;
    }
    if (!is_method_descr(result)) {
        Py_DECREF(result);
        PyErr_Format(PyExc_TypeError, "%.100s.%s is a %.100s not a method-descr", type->tp_name, name, Py_TYPE(result)->tp_name);
        return NULL;
    }
    return (PyMethodDescrObject*) result;
}

static void free_hook_binding(HookBinding* binding) {
    if (binding == NULL) {
        return;
    }
    for (size_t i = 0; i < binding->num_hooks; i++) {
        Py_XSETREF(binding->methods[i], NULL);
    }
    free(binding);
}

static HookBinding* make_hook_binding(PyTypeObject* type, const Hook* hooks, size_t num_hooks) {
    HookBinding* binding = calloc(1, sizeof(HookBinding) + sizeof(PyMethodDescrObject*) * num_hooks);
    if (binding == NULL) {
        PyErr_NoMemory();
        return NULL;
    }
    binding->hooks = hooks;
    binding->num_hooks = num_hooks;
    for (size_t i = 0; i < num_hooks; i++) {
        binding->methods[i] = get_method(type, binding->hooks[i].method_name);
        if (binding->methods[i] == NULL) {
            free_hook_binding(binding);
            return NULL;
        }
    }
    return binding;
}

static void install_hooks(HookBinding* binding) {
    for (size_t i = 0; i < binding->num_hooks; i++) {
        PyMethodDescrObject* meth = binding->methods[i];
        const Hook* hook = &binding->hooks[i];
        if (hook->original != NULL) {
            *hook->original = meth->d_method->ml_meth;
        }
        meth->d_method->ml_meth = hook->replacement;
    }
}

static PyTypeObject* get_type(PyObject* obj, const char* obj_name, const char* name) {
    PyObject* result = PyObject_GetAttrString(obj, name);
    if (result == NULL) {
        return NULL;
    }
    if (!PyType_Check(result)) {
        PyErr_Format(PyExc_TypeError, "%s.%s is a %.100s not a type", obj_name, name, Py_TYPE(result)->tp_name);
        Py_DECREF(result);
        return NULL;
    }
    return (PyTypeObject*) result;
}

int PyTSAN_InitHooks() {
    PyObject* mod = NULL;
    PyTypeObject* lock_type = NULL;
    PyTypeObject* rlock_type = NULL;
    HookBinding* lock_binding = NULL;
    HookBinding* rlock_binding = NULL;
    HookBinding* dict_binding = NULL;
    HookBinding* list_binding = NULL;
    int res = 0;

    mod = PyImport_ImportModule("_thread");
    if (mod == NULL) {
        res = -1;
        goto done;
    }

    lock_type = get_type(mod, "_thread", "lock");
    if (lock_type == NULL) {
        res = -1;
        goto done;
    }

    lock_binding = make_hook_binding(lock_type, lock_hooks, ARRAY_SIZE(lock_hooks));
    if (lock_binding == NULL) {
        res = -1;
        goto done;
    }

    rlock_type = get_type(mod, "_thread", "RLock");
    if (rlock_type == NULL) {
        res = -1;
        goto done;
    }

    rlock_binding = make_hook_binding(rlock_type, rlock_hooks, ARRAY_SIZE(rlock_hooks));
    if (rlock_binding == NULL) {
        res = -1;
        goto done;
    }

    dict_binding = make_hook_binding(&PyDict_Type, dict_hooks, ARRAY_SIZE(dict_hooks));
    if (dict_binding == NULL) {
        res = -1;
        goto done;
    }

    list_binding = make_hook_binding(&PyList_Type, list_hooks, ARRAY_SIZE(list_hooks));
    if (list_binding == NULL) {
        res = -1;
        goto done;
    }

    res = install_attribute_builtins();
    if (res < 0) {
        goto done;
    }

    // TODO: In 3.14+ stop/start the world around these.
    install_hooks(lock_binding);
    install_hooks(rlock_binding);
    install_hooks(dict_binding);
    install_hooks(list_binding);

done:
    Py_XDECREF(mod);
    Py_XDECREF(lock_type);
    Py_XDECREF(rlock_type);
    free_hook_binding(lock_binding);
    free_hook_binding(rlock_binding);
    free_hook_binding(dict_binding);
    free_hook_binding(list_binding);
    return res;
}
