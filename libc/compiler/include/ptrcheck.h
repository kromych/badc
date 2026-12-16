// ptrcheck.h -- the pointer bounds annotations of clang's
// -fbounds-safety, as clang's header defines them where the compiler
// checks no bounds. Served where clang is the platform compiler.
//
// A header that tests `__has_include(<ptrcheck.h>)` takes its
// annotations from here rather than defining its own. Each annotation
// expands to nothing, and each forge or conversion to its pointer
// operand, converted to the type it names.

#pragma once

#define __has_ptrcheck 0
#define __has_bounds_safety_attributes 0

#define __single
#define __unsafe_indexable
#define __counted_by(N)
#define __counted_by_or_null(N)
#define __sized_by(N)
#define __sized_by_or_null(N)
#define __ended_by(E)
#define __terminated_by(T)
#define __null_terminated
#define __ptrcheck_abi_assume_single()
#define __ptrcheck_abi_assume_unsafe_indexable()
#define __unsafe_forge_single(T, P) ((T)(P))
#define __unsafe_forge_terminated_by(T, P, E) ((T)(P))
#define __unsafe_forge_null_terminated(T, P) ((T)(P))
#define __array_decay_discards_count_in_parameters

#define __unsafe_forge_bidi_indexable(T, P, S) ((T)(P))
#define __terminated_by_to_indexable(P) (P)
#define __unsafe_terminated_by_to_indexable(P) (P)
#define __null_terminated_to_indexable(P) (P)
#define __unsafe_null_terminated_to_indexable(P) (P)
#define __IGNORE_REST(P, ...) (P)
#define __unsafe_terminated_by_from_indexable(T, ...) __IGNORE_REST(__VA_ARGS__, 0)
#define __unsafe_null_terminated_from_indexable(...) __IGNORE_REST(__VA_ARGS__, 0)
#define __ptrcheck_unavailable
#define __ptrcheck_unavailable_r(REPLACEMENT)
