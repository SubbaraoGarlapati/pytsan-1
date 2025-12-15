#include "Python.h"

#include "internal/pycore_pystate.h"

#include <stdbool.h>
#include <stdlib.h>

#include "pytsan.h"

typedef struct {
    const char* method_name;
    PyCFunction replacement;
    PyCFunction* original;
} Hook;

#define DEFINE_HOOK(name, hook_func)                                     \
static PyCFunction name##_original;                                      \
static PyObject* name(PyObject* self, PyObject* args) {                  \
    PyObject* result = name##_original(self, args);                      \
    if (result != NULL && hook_func(self)) {                             \
        Py_DECREF(result);                                               \
        return NULL;                                                     \
    }                                                                    \
    return result;                                                       \
}

#define DEFINE_KW_HOOK(name, hook_func)                                  \
static PyCFunctionWithKeywords name##_original;                          \
static PyObject* name(PyObject* self, PyObject* args, PyObject* kwds) {  \
    PyObject* result = name##_original(self, args, kwds);                \
    if (result != NULL && hook_func(self)) {                             \
        Py_DECREF(result);                                               \
        return NULL;                                                     \
    }                                                                    \
    return result;                                                       \
}

#define HOOK(method_name, hook_func) {(method_name), _PyCFunction_CAST(hook_func), (PyCFunction*) &(hook_func##_original)}
#define ALIAS_HOOK(method_name, hook_func) {(method_name), _PyCFunction_CAST(hook_func), NULL}

DEFINE_KW_HOOK(PyTSAN_lock_acquire, PyTSAN_HandleLock)
DEFINE_HOOK(PyTSAN_lock_release, PyTSAN_HandleUnlock)

static Hook lock_hooks[] = {
  HOOK("acquire", PyTSAN_lock_acquire),
  HOOK("release", PyTSAN_lock_release),
  ALIAS_HOOK("acquire_lock", PyTSAN_lock_acquire),
  ALIAS_HOOK("release_lock", PyTSAN_lock_release),
  ALIAS_HOOK("__enter__", PyTSAN_lock_acquire),
  ALIAS_HOOK("__exit__", PyTSAN_lock_release),
  {0}
};

DEFINE_KW_HOOK(PyTSAN_rlock_acquire, PyTSAN_HandleLock)
DEFINE_HOOK(PyTSAN_rlock_release, PyTSAN_HandleUnlock)

static const Hook rlock_hooks[] = {
  HOOK("acquire", PyTSAN_rlock_acquire),
  HOOK("release", PyTSAN_rlock_release),
  ALIAS_HOOK("__enter__", PyTSAN_rlock_acquire),
  ALIAS_HOOK("__exit__", PyTSAN_rlock_release),
  {0}
};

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

static HookBinding* make_hook_binding(PyTypeObject* type, const Hook* hooks) {
    size_t num_hooks = 0;
    for (const Hook* hook = hooks; hook->method_name != NULL; hook++) {
        num_hooks++;
    }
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

    lock_binding = make_hook_binding(lock_type, lock_hooks);
    if (lock_binding == NULL) {
        res = -1;
        goto done;
    }

    rlock_type = get_type(mod, "_thread", "RLock");
    if (rlock_type == NULL) {
        res = -1;
        goto done;
    }

    rlock_binding = make_hook_binding(rlock_type, rlock_hooks);
    if (rlock_binding == NULL) {
        res = -1;
        goto done;
    }

    // TODO: In 3.14+ stop/start the world around these.
    install_hooks(lock_binding);
    install_hooks(rlock_binding);

done:
    Py_XDECREF(mod);
    Py_XDECREF(lock_type);
    Py_XDECREF(rlock_type);
    free_hook_binding(lock_binding);
    free_hook_binding(rlock_binding);
    return res;
}
