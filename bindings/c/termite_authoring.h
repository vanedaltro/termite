#ifndef TERMITE_AUTHORING_H
#define TERMITE_AUTHORING_H

#include "termite.h"
#include <inttypes.h>
#include <stdio.h>
#include <string.h>

/* Caller-owned writer for the document protocol. A null buffer measures the
 * output, and length excludes the NUL. A failed finish clears the buffer. */
typedef struct {
    char *buffer;
    size_t capacity;
    size_t length;
} TermiteDocument;

typedef struct {
    uint64_t column;
    const char *text;
} TermiteTableCell;

static inline void termite_document_append(TermiteDocument *doc, const char *text, size_t length) {
    if (length > SIZE_MAX - doc->length) {
        doc->length = SIZE_MAX;
        return;
    }
    if (doc->buffer && doc->length < doc->capacity && length < doc->capacity - doc->length)
        memcpy(doc->buffer + doc->length, text, length);
    doc->length += length;
}

static inline void termite_document_literal(TermiteDocument *doc, const char *text) {
    termite_document_append(doc, text, strlen(text));
}

static inline void termite_document_integer(TermiteDocument *doc, uint64_t value) {
    char number[21];
    int length = snprintf(number, sizeof number, "%" PRIu64, value);
    termite_document_append(doc, number, (size_t)length);
}

static inline void termite_document_string(TermiteDocument *doc, const char *text) {
    static const char digits[] = "0123456789abcdef";
    termite_document_literal(doc, "\"");
    for (; *text; ++text) {
        unsigned char byte = (unsigned char)*text;
        if (byte == '"' || byte == '\\') {
            termite_document_literal(doc, "\\");
        } else if (byte < 32) {
            char escaped[] = {'\\', 'u', '0', '0', digits[byte >> 4], digits[byte & 15]};
            termite_document_append(doc, escaped, sizeof escaped);
            continue;
        }
        termite_document_append(doc, text, 1);
    }
    termite_document_literal(doc, "\"");
}

static inline int termite_document_finish(TermiteDocument *doc) {
    if (!doc->buffer || doc->length >= doc->capacity) {
        if (doc->buffer && doc->capacity) doc->buffer[0] = '\0';
        return 0;
    }
    doc->buffer[doc->length] = '\0';
    return 1;
}

static inline void termite_document_style(TermiteDocument *doc, TermiteStyle style) {
    termite_document_literal(doc, "{\"foreground\":");
    termite_document_integer(doc, style.foreground);
    termite_document_literal(doc, ",\"background\":");
    termite_document_integer(doc, style.background);
    termite_document_literal(doc, style.bold ? ",\"bold\":true}" : ",\"bold\":false}");
}

static inline void termite_document_label(TermiteDocument *doc, uint64_t key, const char *text,
                                           const TermiteStyle *style) {
    termite_document_literal(doc, "{\"kind\":\"label\",\"key\":");
    termite_document_integer(doc, key);
    termite_document_literal(doc, ",\"text\":");
    termite_document_string(doc, text);
    if (style) {
        termite_document_literal(doc, ",\"style\":");
        termite_document_style(doc, *style);
    }
    termite_document_literal(doc, "}");
}

/* Child entries are finished node documents returned by authoring helpers. */
static inline void termite_document_group(TermiteDocument *doc, uint64_t key, int vertical,
                                           const char *const *children, size_t count) {
    termite_document_literal(doc, vertical ? "{\"kind\":\"column\",\"key\":" : "{\"kind\":\"row\",\"key\":");
    termite_document_integer(doc, key);
    termite_document_literal(doc, ",\"children\":[");
    for (size_t index = 0; index < count; ++index) {
        if (index) termite_document_literal(doc, ",");
        termite_document_literal(doc, children[index]);
    }
    termite_document_literal(doc, "]}");
}

static inline void termite_document_table_row(TermiteDocument *doc, uint64_t key,
                                               const TermiteTableCell *cells, size_t count) {
    termite_document_literal(doc, "{\"key\":");
    termite_document_integer(doc, key);
    termite_document_literal(doc, ",\"cells\":{");
    for (size_t index = 0; index < count; ++index) {
        if (index) termite_document_literal(doc, ",");
        termite_document_literal(doc, "\"");
        termite_document_integer(doc, cells[index].column);
        termite_document_literal(doc, "\":");
        termite_document_string(doc, cells[index].text);
    }
    termite_document_literal(doc, "}}");
}

/* One captured write for a stream named "stdout" or "stderr". The reply
 * reports whether a route or subscriber accepted the record. */
static inline void termite_document_write_output(TermiteDocument *doc, const char *stream,
                                                  const char *text) {
    termite_document_literal(doc, "{\"op\":\"write_output\",\"stream\":");
    termite_document_string(doc, stream);
    termite_document_literal(doc, ",\"text\":");
    termite_document_string(doc, text);
    termite_document_literal(doc, "}");
}

/* ABI 1.141: an inject_interaction request carrying committed text that no
 * single key carries (an emoji, an input-method commit). Route it with
 * poll_interaction like any other input. */
static inline void termite_document_text_input(TermiteDocument *doc, const char *text) {
    termite_document_literal(doc, "{\"op\":\"inject_interaction\",\"input\":{\"kind\":\"text\",\"text\":");
    termite_document_string(doc, text);
    termite_document_literal(doc, "}}");
}

/* ABI 1.141: an inject_interaction request with one input-method composition
 * step. phase is "start", "update", "commit" or "cancel"; caret is a byte
 * offset into text, or negative for the end of the preedit. */
static inline void termite_document_compose(TermiteDocument *doc, const char *phase,
                                            const char *text, int64_t caret) {
    termite_document_literal(doc, "{\"op\":\"inject_interaction\",\"input\":{\"kind\":\"compose\",\"phase\":");
    termite_document_string(doc, phase);
    termite_document_literal(doc, ",\"text\":");
    termite_document_string(doc, text);
    if (caret >= 0) {
        termite_document_literal(doc, ",\"caret\":");
        termite_document_integer(doc, (uint64_t)caret);
    }
    termite_document_literal(doc, "}}");
}

static inline void termite_document_submit(TermiteDocument *doc, const char *root) {
    termite_document_literal(doc, "{\"op\":\"submit\",\"root\":");
    termite_document_literal(doc, root);
    termite_document_literal(doc, "}");
}

#endif
