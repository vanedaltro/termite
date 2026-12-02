/* Register a separately built grammar module and replay runtime requests.
 *
 * Usage: c-syntax-grammar <module> <entry symbol> < requests
 * A line "register <name>" registers the module's entry point under that
 * name. Other lines are runtime documents. Each line prints the reply, or
 * {"status":N} for a registration result or a rejected document. */
#define _POSIX_C_SOURCE 200809L
#include "termite.h"

#include <dlfcn.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <sys/types.h>

static int print_status(TermiteStatus status) {
    return printf("{\"status\":%d}\n", (int)status) < 0;
}

static int replay(TermiteHandle session, const char *line, size_t length) {
    TermiteStatus status = termite_runtime(session, (const uint8_t *)line, length);
    if (status != TERMITE_OK) return print_status(status);
    size_t required = 0;
    if (termite_runtime_reply(session, NULL, 0, &required) != TERMITE_OK) return 1;
    uint8_t *reply = malloc(required);
    if (!reply) return 1;
    int failed = termite_runtime_reply(session, reply, required, &required) != TERMITE_OK ||
                 fwrite(reply, 1, required, stdout) != required || putchar('\n') == EOF;
    free(reply);
    return failed;
}

int main(int argc, char **argv) {
    if (argc != 3) return EXIT_FAILURE;
    /* The module stays loaded until the session closes. */
    void *module = dlopen(argv[1], RTLD_NOW | RTLD_LOCAL);
    void *symbol = module ? dlsym(module, argv[2]) : NULL;
    if (!symbol) {
        fprintf(stderr, "%s\n", dlerror());
        return EXIT_FAILURE;
    }
    TermiteSyntaxLanguage language;
    memcpy(&language, &symbol, sizeof language);
    TermiteHandle session;
    if (termite_open(1, 20, 2, &session) != TERMITE_OK) return EXIT_FAILURE;
    size_t capacity = 0;
    char *line = NULL;
    int failed = 0;
    for (ssize_t length; !failed && (length = getline(&line, &capacity, stdin)) >= 0;) {
        if (length > 0 && line[length - 1] == '\n') line[--length] = '\0';
        if (strncmp(line, "register ", 9) == 0) {
            failed = print_status(termite_register_syntax_grammar(
                session, (const uint8_t *)line + 9, (size_t)length - 9, language));
        } else {
            failed = replay(session, line, (size_t)length);
        }
    }
    free(line);
    if (termite_close(session) != TERMITE_OK || ferror(stdin)) failed = 1;
    dlclose(module);
    return failed ? EXIT_FAILURE : EXIT_SUCCESS;
}
