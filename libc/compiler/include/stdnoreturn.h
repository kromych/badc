// stdnoreturn.h -- C11 (7.23) `noreturn` macro.
//
// 7.23p2: "The header <stdnoreturn.h> defines the macro `noreturn`,
// which expands to `_Noreturn`." Without it `noreturn` is an
// ordinary identifier.

#pragma once

#define noreturn _Noreturn
