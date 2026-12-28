// The C surface of crates/fissa-mobile. Written by hand: it is three
// functions, and it changes only when `ABI_VERSION` in that crate does.

#ifndef FISSA_MOBILE_H
#define FISSA_MOBILE_H

#include <stdint.h>

// Runs one operation. `request` is JSON or null. Returns a JSON answer to
// give back with `fissa_string_free`, or null when memory ran out.
char *fissa_call(const char *op, const char *request);

// Gives back a string that `fissa_call` returned. Null is allowed.
void fissa_string_free(char *answer);

uint32_t fissa_abi_version(void);

#endif
