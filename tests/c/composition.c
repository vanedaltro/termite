/* Drive an input-method composition through the C authoring helpers
 * (termite_document_compose and termite_document_text_input, ABI 1.141) and
 * read the preedit back from widget_state and the caret from frame_state.
 *
 * Build against the C ABI library, for example:
 *   cc -std=c11 -I crates/termite-ffi/include -I bindings/c tests/c/composition.c \
 *       -L target/debug -ltermite_ffi -o composition
 * tests/verify-snapshot-bindings.sh runs it on Linux and macOS. */
#include "termite.h"
#include "termite_authoring.h"

#include <stdio.h>
#include <stdlib.h>
#include <string.h>

static TermiteHandle session;
static char reply[4096];

static void fail(const char *what) {
    fprintf(stderr, "composition: %s\n", what);
    exit(1);
}

/* Send one request and keep its reply in `reply`. */
static void call(const char *request) {
    size_t length = 0;
    if (termite_runtime(session, (const uint8_t *)request, strlen(request)) != TERMITE_OK)
        fail(request);
    if (termite_runtime_reply(session, (uint8_t *)reply, sizeof reply - 1, &length) != TERMITE_OK)
        fail("reply");
    reply[length] = '\0';
}

static void expect(const char *needle) {
    if (!strstr(reply, needle)) {
        fprintf(stderr, "composition: %s is missing from %s\n", needle, reply);
        exit(1);
    }
}

/* Inject one authored input request and route it. */
static void route(const char *phase, const char *text, int64_t caret) {
    char request[512];
    TermiteDocument document = {request, sizeof request, 0};
    if (phase)
        termite_document_compose(&document, phase, text, caret);
    else
        termite_document_text_input(&document, text);
    if (!termite_document_finish(&document)) fail("document");
    call(request);
    expect("\"accepted\":true");
    call("{\"op\":\"poll_interaction\",\"timeout_ms\":0}");
}

int main(void) {
    if (termite_open(1, 12, 2, &session) != TERMITE_OK) fail("open");
    call("{\"op\":\"submit\",\"root\":{\"kind\":\"editor\",\"key\":1,\"mode\":\"field\",\"value\":\"ab\"}}");
    call("{\"op\":\"focus\",\"key\":1}");
    route("start", "", -1);
    /* "漢字" with the caret on its second character (byte 3). */
    route("update", "\xe6\xbc\xa2\xe5\xad\x97", 3);
    call("{\"op\":\"widget_state\",\"key\":1}");
    expect("\"preedit\":{\"caret\":3,\"text\":\"\xe6\xbc\xa2\xe5\xad\x97\"}");
    expect("\"value\":\"ab\"");
    call("{\"op\":\"frame_state\"}");
    expect("\"caret\":{\"column\":4,\"row\":0,\"width\":2}");
    route("commit", "\xe6\xbc\xa2\xe5\xad\x97", -1);
    route(NULL, "\"!\"", -1);
    call("{\"op\":\"widget_state\",\"key\":1}");
    expect("\"value\":\"ab\xe6\xbc\xa2\xe5\xad\x97\\\"!\\\"\"");
    if (strstr(reply, "preedit")) fail("the commit left a preedit");
    if (termite_close(session) != TERMITE_OK) fail("close");
    puts("C composition helpers: preedit, frame caret, commit and escaped text verified");
    return 0;
}
