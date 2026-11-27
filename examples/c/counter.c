#include "termite.h"

#include <inttypes.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>

static TermiteStatus submit(TermiteHandle session, int64_t count) {
    char label[64];
    int length = snprintf(label, sizeof label, "Count: %" PRId64, count);
    TermiteNode nodes[] = {
        {.key = 1, .parent = UINT32_MAX, .kind = TERMITE_COLUMN},
        {.key = 2, .parent = 0, .kind = TERMITE_LABEL,
         .text = (const uint8_t *)label, .text_length = (uint32_t)length},
        {.key = 3, .parent = 0, .kind = TERMITE_ROW},
        {.key = 4, .parent = 2, .kind = TERMITE_BUTTON, .action = 1,
         .text = (const uint8_t *)"[-]", .text_length = 3},
        {.key = 5, .parent = 2, .kind = TERMITE_BUTTON, .action = 2,
         .text = (const uint8_t *)"[+]", .text_length = 3},
    };
    return termite_submit(session, nodes, 5);
}

static TermiteStatus draw(TermiteHandle session, int headless) {
    TermiteStatus status = termite_draw(session);
    if (status != TERMITE_OK || !headless) return status;

    size_t length = 0;
    status = termite_snapshot(session, NULL, 0, &length);
    if (status != TERMITE_OK) return status;
    uint8_t *frame = malloc(length);
    if (frame == NULL) return TERMITE_INVALID_ARGUMENT;
    status = termite_snapshot(session, frame, length, &length);
    if (status == TERMITE_OK) {
        for (size_t index = 0; index < length; ++index) printf("%02x", frame[index]);
        putchar('\n');
    }
    free(frame);
    return status;
}

static TermiteStatus run(TermiteHandle session, int headless) {
    static const uint32_t replay[] = {
        TERMITE_TAB, TERMITE_ENTER, TERMITE_RESIZE, TERMITE_BACK_TAB,
        TERMITE_ENTER, TERMITE_BACK_TAB, TERMITE_ESCAPE
    };
    int64_t count = 0;
    size_t next = 0;
    TermiteStatus status = submit(session, count);
    if (status == TERMITE_OK) status = draw(session, headless);
    while (status == TERMITE_OK) {
        if (headless) {
            if (next == sizeof replay / sizeof replay[0]) return TERMITE_INVALID_ARGUMENT;
            status = termite_inject(session, replay[next++], 12, 3);
            if (status != TERMITE_OK) break;
        }
        TermiteEvent event;
        status = termite_poll(session, headless ? 0 : 250, &event);
        if (status != TERMITE_OK) break;
        if (headless) printf("event %" PRIu32 " %" PRIu64 "\n", event.kind, event.action);
        if (event.kind == TERMITE_QUIT) break;
        if (event.kind == TERMITE_IDLE) continue;
        if (event.kind == TERMITE_ACTION) {
            if (event.action == 1 && count > INT64_MIN) --count;
            if (event.action == 2 && count < INT64_MAX) ++count;
            status = submit(session, count);
        }
        if (status == TERMITE_OK) status = draw(session, headless);
    }
    return status;
}

int main(int argc, char **argv) {
    int headless = argc == 2 && strcmp(argv[1], "--headless") == 0;
    if (termite_abi_version() >> 16 != 1) return EXIT_FAILURE;
    TermiteHandle session;
    TermiteStatus status = termite_open((uint32_t)headless, 16, 3, &session);
    if (status == TERMITE_OK) {
        status = run(session, headless);
        TermiteStatus closed = termite_close(session);
        if (status == TERMITE_OK) status = closed;
    }
    if (status != TERMITE_OK) fprintf(stderr, "Termite error %" PRId32 "\n", status);
    return status == TERMITE_OK ? EXIT_SUCCESS : EXIT_FAILURE;
}
