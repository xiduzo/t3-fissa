// The C surface of crates/fissa-mobile. Written by hand: it is seven
// functions, and it changes only when `ABI_VERSION` in that crate does.

#ifndef FISSA_MOBILE_H
#define FISSA_MOBILE_H

#include <stddef.h>
#include <stdint.h>

// Runs one operation. `request` is JSON or null. Returns a JSON answer to
// give back with `fissa_string_free`, or null when memory ran out.
char *fissa_call(const char *op, const char *request);

// Gives back a string that `fissa_call` returned. Null is allowed.
void fissa_string_free(char *answer);

uint32_t fissa_abi_version(void);

// Sleeps until there is something newer than this door last gave out, at
// most `wait_ms`. `what` is "view", everything a screen shows, or "glance",
// a line for outside the app. Returns JSON to give back with
// `fissa_string_free`, or null: nothing new within the wait, or the node has
// not started, and then it waited all the same. One thread for each `what`.
char *fissa_next(const char *what, uint32_t wait_ms);

// The three below carry a Bluetooth link (ADR-0010). The caller owns every
// buffer. Each waits, so call them from threads of your own.

// Hands the node `len` bytes that arrived on a connection. `link` is the
// number the caller gave the connection when it reported it open. Returns
// when the node took the bytes: 0, or -1 when the link is over and the
// connection is to be closed.
int32_t fissa_link_received(uint64_t link, const uint8_t *bytes, size_t len);

// Writes the next bytes the node has for a connection into `into`, and
// waits up to `timeout_ms` for some. Returns how many, 0 for none yet, or
// -1 when the link is over. One thread at a time for each link.
intptr_t fissa_link_next(uint64_t link, uint8_t *into, size_t cap, uint32_t timeout_ms);

// Writes the next thing the node asks of the radio into `into`, as JSON in
// UTF-8 with no NUL at the end, and waits up to `timeout_ms` for one.
// Returns how many bytes, 0 when nothing is asked, -1 when the node has not
// started, or -2 when `cap` is too small: 1024 bytes hold every command.
intptr_t fissa_radio_next(uint8_t *into, size_t cap, uint32_t timeout_ms);

#endif
