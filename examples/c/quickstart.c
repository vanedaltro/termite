#include "termite.h"

#include <stdio.h>

static TermiteStatus submit(TermiteHandle session, long long count) {
    char label[32];
    int length = snprintf(label, sizeof label, "Count: %lld", count);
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

int main(void) {
    TermiteHandle session;
    if (termite_abi_version() >> 16 != 1 || termite_open(0, 0, 0, &session) != TERMITE_OK)
        return 1;
    long long count = 0;
    TermiteStatus status = submit(session, count);
    while (status == TERMITE_OK) {
        TermiteEvent event;
        if ((status = termite_draw(session)) != TERMITE_OK) break;
        if ((status = termite_poll(session, 250, &event)) != TERMITE_OK) break;
        if (event.kind == TERMITE_QUIT) break;
        if (event.kind == TERMITE_ACTION) {
            count += event.action == 2 ? 1 : -1;
            status = submit(session, count);
        }
    }
    TermiteStatus closed = termite_close(session);
    if (status == TERMITE_OK) status = closed;
    if (status != TERMITE_OK) fprintf(stderr, "Termite error %d\n", (int)status);
    return status == TERMITE_OK ? 0 : 1;
}
