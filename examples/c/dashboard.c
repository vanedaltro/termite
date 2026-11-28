#define _POSIX_C_SOURCE 200809L
#include "termite.h"

#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <sys/types.h>

static TermiteStatus replay(TermiteHandle session, const char *line, size_t length) {
    TermiteStatus status = termite_runtime(session, (const uint8_t *)line, length);
    if (status != TERMITE_OK) return status;
    size_t required = 0;
    status = termite_runtime_reply(session, NULL, 0, &required);
    if (status != TERMITE_OK) return status;
    uint8_t *reply = malloc(required);
    if (!reply) return TERMITE_INVALID_ARGUMENT;
    status = termite_runtime_reply(session, reply, required, &required);
    if (status == TERMITE_OK) {
        if (fwrite(reply, 1, required, stdout) != required || putchar('\n') == EOF)
            status = TERMITE_TERMINAL_ERROR;
    }
    free(reply);
    return status;
}

int main(int argc, char **argv) {
    if ((termite_capabilities() & TERMITE_CAP_DASHBOARD_DOCUMENT) == 0)
        return EXIT_FAILURE;
    TermiteHandle session;
    TermiteStatus status = argc > 1
        ? termite_open_with_options((const uint8_t *)argv[1], strlen(argv[1]), &session)
        : termite_open(1, 18, 6, &session);
    if (status != TERMITE_OK) return EXIT_FAILURE;

    size_t capacity = 0;
    char *line = NULL;
    for (ssize_t length; (length = getline(&line, &capacity, stdin)) >= 0;) {
        status = replay(session, line, (size_t)length);
        if (status != TERMITE_OK) break;
    }
    free(line);
    if (termite_close(session) != TERMITE_OK || ferror(stdin)) return EXIT_FAILURE;
    if (status != TERMITE_OK) fprintf(stderr, "Termite runtime error %d\n", (int)status);
    return status == TERMITE_OK ? EXIT_SUCCESS : EXIT_FAILURE;
}
