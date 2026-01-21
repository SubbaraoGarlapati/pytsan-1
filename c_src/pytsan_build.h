// Copyright (c) Meta Platforms, Inc. and affiliates.

#pragma once

#if defined(__GNUC__) || defined(__clang__)
#define SUPPRESS_UNUSED_PARAMETER_PUSH \
    _Pragma("GCC diagnostic push") \
    _Pragma("GCC diagnostic ignored \"-Wunused-parameter\"")
#define SUPPRESS_UNUSED_PARAMETER_POP \
    _Pragma("GCC diagnostic pop")
#else
#define SUPPRESS_UNUSED_PARAMETER_PUSH
#define SUPPRESS_UNUSED_PARAMETER_POP
#endif

#if defined(__GNUC__) || defined(__clang__)
#define SUPPRESS_UNUSED_LABEL_PUSH \
    _Pragma("GCC diagnostic push") \
    _Pragma("GCC diagnostic ignored \"-Wunused-label\"")
#define SUPPRESS_UNUSED_LABEL_POP \
    _Pragma("GCC diagnostic pop")
#else
#define SUPPRESS_UNUSED_LABEL_PUSH
#define SUPPRESS_UNUSED_LABEL_POP
#endif
