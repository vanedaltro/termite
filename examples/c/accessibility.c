/* Icon-only buttons named for screen readers (ABI 1.140 and 1.146).
 *
 * The buttons draw "▶" and "★"; their accessible names say what they do.
 * Run it in a terminal and press Enter on a button to hear an announcement,
 * or opt in to the screen-reader transcript with TERMITE_SCREEN_READER=1.
 * --headless prints the accessibility replies the consumer checks compare. */
#include "termite.h"
#include "termite_authoring.h"

#include <stdio.h>
#include <string.h>

/* Send one request; with print set, write its reply on its own line. */
static TermiteStatus request(TermiteHandle session, const char *text, int print) {
    static char reply[8192];
    size_t length = 0;
    TermiteStatus status = termite_runtime(session, (const uint8_t *)text, strlen(text));
    if (status == TERMITE_OK)
        status = termite_runtime_reply(session, (uint8_t *)reply, sizeof reply - 1, &length);
    if (status == TERMITE_OK && print) {
        reply[length] = '\0';
        puts(reply);
    }
    return status;
}

/* Write one authored request into a buffer and send it. */
#define SEND(session, print, call)                                                   \
    do {                                                                             \
        char buffer[2048];                                                           \
        TermiteDocument document = {buffer, sizeof buffer, 0};                       \
        call;                                                                        \
        if (!termite_document_finish(&document)) return TERMITE_INVALID_ARGUMENT;   \
        TermiteStatus sent = request(session, buffer, print);                        \
        if (sent != TERMITE_OK) return sent;                                         \
    } while (0)

static TermiteStatus mount(TermiteHandle session) {
    const TermiteAccessible play = {.name = "Play", .description = "Starts the current track"};
    const TermiteAccessible favourite = {.name = "Add to favourites"};
    const TermiteAccessible status = {.live = "polite"};
    char buttons[2][512], label[256];
    TermiteDocument nodes[] = {{buttons[0], sizeof buttons[0], 0}, {buttons[1], sizeof buttons[1], 0},
                               {label, sizeof label, 0}};
    termite_document_button(&nodes[0], 2, "\xe2\x96\xb6", 1, &play);
    termite_document_button(&nodes[1], 3, "\xe2\x98\x85", 2, &favourite);
    termite_document_literal(&nodes[2], "{\"kind\":\"label\",\"key\":4,\"text\":\"Ready\",\"accessible\":");
    termite_document_accessible(&nodes[2], &status);
    termite_document_literal(&nodes[2], "}");
    for (size_t index = 0; index < 3; ++index)
        if (!termite_document_finish(&nodes[index])) return TERMITE_INVALID_ARGUMENT;
    const char *children[] = {buttons[0], buttons[1], label};
    char column[2048];
    TermiteDocument root = {column, sizeof column, 0};
    termite_document_group(&root, 1, 1, children, 3);
    if (!termite_document_finish(&root)) return TERMITE_INVALID_ARGUMENT;
    TermiteStatus status_code = request(session, "{\"op\":\"set_title\",\"title\":\"Player\"}", 0);
    if (status_code != TERMITE_OK) return status_code;
    SEND(session, 0, termite_document_submit(&document, column));
    return TERMITE_OK;
}

static TermiteStatus headless(TermiteHandle session) {
    TermiteStatus status = mount(session);
    if (status != TERMITE_OK) return status;
    SEND(session, 1, termite_document_accessibility_text(&document, 0));
    SEND(session, 1, termite_document_accessibility_tree(&document, 3, 0));
    SEND(session, 1, termite_document_accessibility_events(&document));
    status = request(session, "{\"op\":\"inject_interaction\",\"input\":{\"kind\":\"key\",\"key\":\"tab\",\"phase\":\"press\"}}", 0);
    if (status == TERMITE_OK) status = request(session, "{\"op\":\"poll_interaction\",\"timeout_ms\":0}", 0);
    if (status != TERMITE_OK) return status;
    SEND(session, 1, termite_document_announce(&document, "Added to favourites", 0));
    SEND(session, 1, termite_document_accessibility_events(&document));
    SEND(session, 1, termite_document_reduced_motion(&document, -1));
    SEND(session, 1, termite_document_screen_reader(&document, 1));
    SEND(session, 1, termite_document_screen_reader_transcript(&document));
    return TERMITE_OK;
}

static TermiteStatus live(TermiteHandle session) {
    TermiteStatus status = mount(session);
    while (status == TERMITE_OK) {
        TermiteEvent event;
        if ((status = termite_draw(session)) != TERMITE_OK) break;
        if ((status = termite_poll(session, 250, &event)) != TERMITE_OK) break;
        if (event.kind == TERMITE_QUIT) break;
        if (event.kind == TERMITE_ACTION)
            SEND(session, 0, termite_document_announce(&document, event.action == 1 ? "Playing" : "Added to favourites", 0));
    }
    return status;
}

int main(int argc, char **argv) {
    int scripted = argc > 1 && strcmp(argv[1], "--headless") == 0;
    /* The environment (TERMITE_SCREEN_READER, TERMITE_ACCESSIBILITY) is read
     * only because the options ask for it. */
    static const char options[] = "{\"version\":1,\"options\":{\"backend\":\"crossterm\","
                                  "\"viewport\":{\"kind\":\"fullscreen\"},\"accessibility\":{\"environment\":true}}}";
    TermiteHandle session;
    TermiteStatus status = scripted ? termite_open(1, 40, 6, &session)
                                    : termite_open_with_options((const uint8_t *)options, strlen(options), &session);
    if (status != TERMITE_OK) {
        fprintf(stderr, "Termite error %d\n", (int)status);
        return 1;
    }
    status = scripted ? headless(session) : live(session);
    TermiteStatus closed = termite_close(session);
    if (status == TERMITE_OK) status = closed;
    if (status != TERMITE_OK) fprintf(stderr, "Termite error %d\n", (int)status);
    return status == TERMITE_OK ? 0 : 1;
}
