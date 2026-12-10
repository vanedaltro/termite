/* ABI 1 freezes the layouts of TermiteStyle, TermiteNode and TermiteEvent
 * (docs/stability.md). This file fails to compile when termite.h changes one
 * of them; crates/termite-ffi/src/wire.rs asserts the same numbers from the
 * Rust side. tests/verify-consumers.sh compiles it against the current
 * header and against the ABI 1.0 header, and runs it.
 *
 *     cc -std=c11 -I crates/termite-ffi/include tests/c/abi_layout.c -o abi_layout && ./abi_layout
 */
#include <stddef.h>
#include <stdint.h>
#include <stdio.h>

#include "termite.h"

#define POINTER sizeof(const uint8_t *)
#define ROUND_UP(size, align) (((size) + (align) - 1) / (align) * (align))

_Static_assert(sizeof(TermiteHandle) == 8, "TermiteHandle is a uint64_t");
_Static_assert(sizeof(TermiteStatus) == 4, "TermiteStatus is an int32_t");

_Static_assert(sizeof(TermiteStyle) == 12, "TermiteStyle size");
_Static_assert(offsetof(TermiteStyle, foreground) == 0, "TermiteStyle.foreground");
_Static_assert(offsetof(TermiteStyle, background) == 4, "TermiteStyle.background");
_Static_assert(offsetof(TermiteStyle, bold) == 8, "TermiteStyle.bold");

_Static_assert(sizeof(TermiteEvent) == 16, "TermiteEvent size");
_Static_assert(offsetof(TermiteEvent, action) == 0, "TermiteEvent.action");
_Static_assert(offsetof(TermiteEvent, kind) == 8, "TermiteEvent.kind");
_Static_assert(offsetof(TermiteEvent, columns) == 12, "TermiteEvent.columns");
_Static_assert(offsetof(TermiteEvent, rows) == 14, "TermiteEvent.rows");

_Static_assert(offsetof(TermiteNode, key) == 0, "TermiteNode.key");
_Static_assert(offsetof(TermiteNode, action) == 8, "TermiteNode.action");
_Static_assert(offsetof(TermiteNode, text) == 16, "TermiteNode.text");
_Static_assert(offsetof(TermiteNode, text_length) == 16 + POINTER, "TermiteNode.text_length");
_Static_assert(offsetof(TermiteNode, parent) == 20 + POINTER, "TermiteNode.parent");
_Static_assert(offsetof(TermiteNode, kind) == 24 + POINTER, "TermiteNode.kind");
_Static_assert(offsetof(TermiteNode, flags) == 28 + POINTER, "TermiteNode.flags");
_Static_assert(offsetof(TermiteNode, style) == 32 + POINTER, "TermiteNode.style");
_Static_assert(sizeof(TermiteNode) == ROUND_UP(44 + POINTER, _Alignof(TermiteNode)), "TermiteNode size");
_Static_assert(POINTER != 8 || sizeof(TermiteNode) == 56, "TermiteNode size on 64-bit targets");

int main(void) {
    printf("ABI layout ok: TermiteStyle %u, TermiteNode %u, TermiteEvent %u bytes\n",
           (unsigned)sizeof(TermiteStyle), (unsigned)sizeof(TermiteNode), (unsigned)sizeof(TermiteEvent));
    return 0;
}
