#include "termite_authoring.h"

#include <stdio.h>
#include <stdlib.h>
#include <string.h>

/* Read one line of any length into *line, growing it as needed. Returns its
   length including the newline, or -1 at the end of input or on failure. */
static long read_line(char **line, size_t *capacity, FILE *stream) {
    size_t length = 0;
    for (;;) {
        if (*capacity - length < 2) {
            size_t grown = *capacity ? *capacity * 2 : 4096;
            char *bigger = realloc(*line, grown);
            if (!bigger) return -1;
            *line = bigger;
            *capacity = grown;
        }
        if (!fgets(*line + length, (int)(*capacity - length), stream))
            return length ? (long)length : -1;
        length += strlen(*line + length);
        if ((*line)[length - 1] == '\n') return (long)length;
    }
}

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

static TermiteStatus compose(TermiteHandle session) {
    char label[128], row[256], table_row[128], table[320], column[640], submit[720];
    TermiteStyle style = {2, 0, 1};
    TermiteDocument document = {label, sizeof label, 0};
    termite_document_label(&document, 3, "TUI \"界\"", &style);
    if (!termite_document_finish(&document)) return TERMITE_INVALID_ARGUMENT;
    const char *row_children[] = {label};
    document = (TermiteDocument){row, sizeof row, 0};
    termite_document_group(&document, 2, 0, row_children, 1);
    if (!termite_document_finish(&document)) return TERMITE_INVALID_ARGUMENT;
    TermiteTableCell values[] = {{1, "a\\b"}};
    document = (TermiteDocument){table_row, sizeof table_row, 0};
    termite_document_table_row(&document, 10, values, 1);
    if (!termite_document_finish(&document)) return TERMITE_INVALID_ARGUMENT;
    int length = snprintf(table, sizeof table,
        "{\"kind\":\"table\",\"key\":4,\"columns\":[{\"key\":1,\"header\":\"Value\",\"width\":8}],\"rows\":[%s],\"options\":{\"height\":2}}",
        table_row);
    if (length < 0 || (size_t)length >= sizeof table) return TERMITE_INVALID_ARGUMENT;
    const char *children[] = {row, table};
    document = (TermiteDocument){column, sizeof column, 0};
    termite_document_group(&document, 1, 1, children, 2);
    if (!termite_document_finish(&document)) return TERMITE_INVALID_ARGUMENT;
    document = (TermiteDocument){submit, sizeof submit, 0};
    termite_document_submit(&document, column);
    if (!termite_document_finish(&document)) return TERMITE_INVALID_ARGUMENT;
    return termite_runtime(session, (const uint8_t *)submit, document.length);
}

int main(int argc, char **argv) {
    if ((termite_capabilities() & TERMITE_CAP_DASHBOARD_DOCUMENT) == 0)
        return EXIT_FAILURE;
    TermiteHandle session;
    int composing = argc > 1 && strcmp(argv[1], "--compose") == 0;
    TermiteStatus status = argc > 1 && !composing
        ? termite_open_with_options((const uint8_t *)argv[1], strlen(argv[1]), &session)
        : termite_open(1, 18, 6, &session);
    if (status != TERMITE_OK) return EXIT_FAILURE;
    if (composing && compose(session) != TERMITE_OK) {
        termite_close(session);
        return EXIT_FAILURE;
    }

    size_t capacity = 0;
    char *line = NULL;
    for (long length; (length = read_line(&line, &capacity, stdin)) >= 0;) {
        status = replay(session, line, (size_t)length);
        if (status != TERMITE_OK) break;
    }
    free(line);
    if (termite_close(session) != TERMITE_OK || ferror(stdin)) return EXIT_FAILURE;
    if (status != TERMITE_OK) fprintf(stderr, "Termite runtime error %d\n", (int)status);
    return status == TERMITE_OK ? EXIT_SUCCESS : EXIT_FAILURE;
}
