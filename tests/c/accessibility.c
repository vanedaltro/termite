/* The C accessibility helpers (termite_document_accessible, _button,
 * _announce and the query requests, ABI 1.140 and 1.146) write the expected
 * requests, and a headless session accepts them: an icon-only button keeps
 * its glyph on screen and gets its accessible name in the tree.
 *
 *   cc -std=c11 -I crates/termite-ffi/include -I bindings/c tests/c/accessibility.c \
 *       -L target/debug -ltermite_ffi -o accessibility
 *
 * tests/verify-snapshot-bindings.sh runs it on Linux and macOS. */
#include "termite.h"
#include "termite_authoring.h"

#include <stdio.h>
#include <stdlib.h>
#include <string.h>

static TermiteHandle session;
static char reply[4096];

static void fail(const char *what) {
    fprintf(stderr, "accessibility: %s\n", what);
    exit(1);
}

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
        fprintf(stderr, "accessibility: %s is missing from %s\n", needle, reply);
        exit(1);
    }
}

static char written[1024];

/* Finish a document and check it against the expected request. */
static void check(TermiteDocument *document, const char *expected) {
    if (!termite_document_finish(document)) fail("document");
    if (strcmp(written, expected) != 0) {
        fprintf(stderr, "accessibility: wrote %s, expected %s\n", written, expected);
        exit(1);
    }
}

#define WRITE(call, expected)                                                \
    do {                                                                     \
        TermiteDocument document = {written, sizeof written, 0};             \
        call;                                                                \
        check(&document, expected);                                          \
    } while (0)

int main(void) {
    const TermiteAccessible none = {0};
    const TermiteAccessible all = {.name = "Save \"now\"", .description = "Writes\nthe file",
                                   .role = "img", .live = "polite", .value_text = "42%",
                                   .role_description = "chart", .labelled_by = 3,
                                   .described_by = 4, .controls = 5, .hidden = 1};
    WRITE(termite_document_accessible(&document, &none), "{}");
    WRITE(termite_document_accessible(&document, &all),
          "{\"name\":\"Save \\\"now\\\"\",\"description\":\"Writes\\u000athe file\",\"role\":\"img\","
          "\"live\":\"polite\",\"value_text\":\"42%\",\"role_description\":\"chart\",\"labelled_by\":3,"
          "\"described_by\":4,\"controls\":5,\"hidden\":true}");
    /* NULL keeps the derived value; an empty string is sent (D-28). */
    const TermiteAccessible empty = {.name = ""};
    WRITE(termite_document_accessible(&document, &empty), "{\"name\":\"\"}");
    /* termite_document_row and termite_document_column replace the
     * deprecated termite_document_group. */
    const char *const children[] = {"{\"kind\":\"label\",\"key\":2,\"text\":\"a\"}", "{}"};
    WRITE(termite_document_row(&document, 1, children, 2),
          "{\"kind\":\"row\",\"key\":1,\"children\":[{\"kind\":\"label\",\"key\":2,\"text\":\"a\"},{}]}");
    WRITE(termite_document_column(&document, 1, children, 0), "{\"kind\":\"column\",\"key\":1,\"children\":[]}");
    WRITE(termite_document_button(&document, 2, "OK", 7, NULL),
          "{\"kind\":\"button\",\"key\":2,\"text\":\"OK\",\"action\":7}");
    WRITE(termite_document_announce(&document, "Saved", 1),
          "{\"op\":\"announce\",\"text\":\"Saved\",\"politeness\":\"assertive\"}");
    WRITE(termite_document_accessibility_tree(&document, 0, 1), "{\"op\":\"accessibility_tree\"}");
    WRITE(termite_document_accessibility_tree(&document, 9, 0),
          "{\"op\":\"accessibility_tree\",\"root\":9,\"bounds\":false}");
    WRITE(termite_document_accessibility_text(&document, 30), "{\"op\":\"accessibility_text\",\"width\":30}");
    WRITE(termite_document_reduced_motion(&document, 0), "{\"op\":\"reduced_motion\",\"enabled\":false}");
    WRITE(termite_document_screen_reader(&document, -1), "{\"op\":\"screen_reader\"}");

    if (termite_open(1, 20, 2, &session) != TERMITE_OK) fail("open");
    const TermiteAccessible close = {.name = "Close", .description = "Closes the dialog"};
    char button[256], request[512];
    TermiteDocument node = {button, sizeof button, 0};
    termite_document_button(&node, 1, "\xe2\x9c\x95", 1, &close);
    if (!termite_document_finish(&node)) fail("button");
    TermiteDocument submit = {request, sizeof request, 0};
    termite_document_submit(&submit, button);
    if (!termite_document_finish(&submit)) fail("submit");
    call(request);
    WRITE(termite_document_accessibility_tree(&document, 1, 0), "{\"op\":\"accessibility_tree\",\"root\":1,\"bounds\":false}");
    call(written);
    expect("\"description\":\"Closes the dialog\"");
    expect("\"name\":\"Close\",\"parent\":\"screen\",\"role\":\"button\"");
    call("{\"op\":\"snapshot_text\"}");
    expect("\xe2\x9c\x95");
    WRITE(termite_document_accessibility_events(&document), "{\"op\":\"accessibility_events\"}");
    call(written);
    WRITE(termite_document_announce(&document, "Closed", 0),
          "{\"op\":\"announce\",\"text\":\"Closed\",\"politeness\":\"polite\"}");
    call(written);
    call("{\"op\":\"accessibility_events\"}");
    expect("{\"politeness\":\"polite\",\"text\":\"Closed\",\"time_ms\":0}");
    WRITE(termite_document_screen_reader(&document, 1), "{\"op\":\"screen_reader\",\"enabled\":true}");
    call(written);
    WRITE(termite_document_screen_reader_transcript(&document), "{\"op\":\"screen_reader_transcript\"}");
    call(written);
    expect("{\"kind\":\"outline\",\"text\":\"button Close\"}");
    WRITE(termite_document_reduced_motion(&document, -1), "{\"op\":\"reduced_motion\"}");
    call(written);
    expect("{\"enabled\":true}");
    if (termite_close(session) != TERMITE_OK) fail("close");
    puts("C accessibility helpers: requests, a named icon button, announcements and the transcript verified");
    return 0;
}
