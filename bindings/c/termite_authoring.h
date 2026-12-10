#ifndef TERMITE_AUTHORING_H
#define TERMITE_AUTHORING_H

#include "termite.h"
#include <inttypes.h>
#include <stdio.h>
#include <string.h>

/* Marks a helper that is deprecated and names its replacement, so the
 * compiler warns where it is used. */
#if defined(__cplusplus)
#define TERMITE_AUTHORING_DEPRECATED(message) [[deprecated(message)]]
#elif defined(__GNUC__) || defined(__clang__)
#define TERMITE_AUTHORING_DEPRECATED(message) __attribute__((deprecated(message)))
#elif defined(_MSC_VER)
#define TERMITE_AUTHORING_DEPRECATED(message) __declspec(deprecated(message))
#else
#define TERMITE_AUTHORING_DEPRECATED(message)
#endif

/* Caller-owned writer for the document protocol. A null buffer measures the
 * output, and length excludes the NUL. A failed finish clears the buffer. */
typedef struct {
    char *buffer;
    size_t capacity;
    size_t length;
} TermiteDocument;

/* One cell of a table row: the column's key and the cell's text. */
typedef struct {
    uint64_t column;
    const char *text;
} TermiteTableCell;

/* Append length bytes of text. Bytes past the capacity are counted but not
 * written; a length overflow sets length to SIZE_MAX. */
static inline void termite_document_append(TermiteDocument *doc, const char *text, size_t length) {
    if (length > SIZE_MAX - doc->length) {
        doc->length = SIZE_MAX;
        return;
    }
    if (doc->buffer && doc->length < doc->capacity && length < doc->capacity - doc->length)
        memcpy(doc->buffer + doc->length, text, length);
    doc->length += length;
}

/* Append a NUL-terminated string as it is (no JSON escaping). */
static inline void termite_document_literal(TermiteDocument *doc, const char *text) {
    termite_document_append(doc, text, strlen(text));
}

/* Append an unsigned integer in decimal. */
static inline void termite_document_integer(TermiteDocument *doc, uint64_t value) {
    char number[21];
    int length = snprintf(number, sizeof number, "%" PRIu64, value);
    termite_document_append(doc, number, (size_t)length);
}

/* Append text as a JSON string, escaping quotes, backslashes and control
 * characters. */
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

/* NUL-terminate the document. Returns 1 when it fit in the buffer, and 0
 * (clearing the buffer) when the buffer is NULL or too small. */
static inline int termite_document_finish(TermiteDocument *doc) {
    if (!doc->buffer || doc->length >= doc->capacity) {
        if (doc->buffer && doc->capacity) doc->buffer[0] = '\0';
        return 0;
    }
    doc->buffer[doc->length] = '\0';
    return 1;
}

/* A style object with foreground and background color codes and bold. */
static inline void termite_document_style(TermiteDocument *doc, TermiteStyle style) {
    termite_document_literal(doc, "{\"foreground\":");
    termite_document_integer(doc, style.foreground);
    termite_document_literal(doc, ",\"background\":");
    termite_document_integer(doc, style.background);
    termite_document_literal(doc, style.bold ? ",\"bold\":true}" : ",\"bold\":false}");
}

/* A label node with key and text, styled when style is not NULL. */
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

/* A row or column node with count children. Child entries are finished
 * node documents returned by authoring helpers. */
static inline void termite_document_children_(TermiteDocument *doc, const char *kind, uint64_t key,
                                               const char *const *children, size_t count) {
    termite_document_literal(doc, "{\"kind\":\"");
    termite_document_literal(doc, kind);
    termite_document_literal(doc, "\",\"key\":");
    termite_document_integer(doc, key);
    termite_document_literal(doc, ",\"children\":[");
    for (size_t index = 0; index < count; ++index) {
        if (index) termite_document_literal(doc, ",");
        termite_document_literal(doc, children[index]);
    }
    termite_document_literal(doc, "]}");
}

/* A row node: count children laid out side by side. Child entries are
 * finished node documents returned by authoring helpers. */
static inline void termite_document_row(TermiteDocument *doc, uint64_t key,
                                        const char *const *children, size_t count) {
    termite_document_children_(doc, "row", key, children, count);
}

/* A column node: count children stacked top to bottom. Child entries are
 * finished node documents returned by authoring helpers. */
static inline void termite_document_column(TermiteDocument *doc, uint64_t key,
                                           const char *const *children, size_t count) {
    termite_document_children_(doc, "column", key, children, count);
}

/* Deprecated since 0.6: use termite_document_column when vertical is
 * nonzero and termite_document_row otherwise. Removed in 0.7. */
TERMITE_AUTHORING_DEPRECATED("use termite_document_row or termite_document_column")
static inline void termite_document_group(TermiteDocument *doc, uint64_t key, int vertical,
                                           const char *const *children, size_t count) {
    termite_document_children_(doc, vertical ? "column" : "row", key, children, count);
}

/* A table row with key and count cells, keyed by column. */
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

/* A submit request whose root is a finished node document. */
static inline void termite_document_submit(TermiteDocument *doc, const char *root) {
    termite_document_literal(doc, "{\"op\":\"submit\",\"root\":");
    termite_document_literal(doc, root);
    termite_document_literal(doc, "}");
}

/* ABI 1.140: how assistive technology sees a node, on top of the built-in
 * mapping. A NULL string keeps the derived value and any other string is
 * sent as it is, even when empty; a zero key keeps the derived
 * relationship. role is a WAI-ARIA 1.2 role name such as "img" and live is
 * "off", "polite" or "assertive". The relationships name other mounted
 * nodes by key. The struct only grows at the end: zero-initialize it
 * (= {0}) or use designated initializers. */
typedef struct {
    const char *name;
    const char *description;
    const char *role;
    const char *live;
    const char *value_text;
    const char *role_description;
    uint64_t labelled_by;
    uint64_t described_by;
    uint64_t controls;
    int hidden;
} TermiteAccessible;

/* One "name":value member of an object; *first is cleared after the first. */
static inline void termite_document_member(TermiteDocument *doc, int *first, const char *name) {
    termite_document_literal(doc, *first ? "{\"" : ",\"");
    termite_document_literal(doc, name);
    termite_document_literal(doc, "\":");
    *first = 0;
}

/* A "name":"text" member, left out when text is NULL. */
static inline void termite_document_text_member(TermiteDocument *doc, int *first, const char *name,
                                                 const char *text) {
    if (!text) return;
    termite_document_member(doc, first, name);
    termite_document_string(doc, text);
}

/* A "name":key member, left out when key is zero. */
static inline void termite_document_key_member(TermiteDocument *doc, int *first, const char *name,
                                                uint64_t key) {
    if (!key) return;
    termite_document_member(doc, first, name);
    termite_document_integer(doc, key);
}

/* The value of a node's "accessible" field: an object, "{}" when nothing is set. */
static inline void termite_document_accessible(TermiteDocument *doc, const TermiteAccessible *accessible) {
    int first = 1;
    termite_document_text_member(doc, &first, "name", accessible->name);
    termite_document_text_member(doc, &first, "description", accessible->description);
    termite_document_text_member(doc, &first, "role", accessible->role);
    termite_document_text_member(doc, &first, "live", accessible->live);
    termite_document_text_member(doc, &first, "value_text", accessible->value_text);
    termite_document_text_member(doc, &first, "role_description", accessible->role_description);
    termite_document_key_member(doc, &first, "labelled_by", accessible->labelled_by);
    termite_document_key_member(doc, &first, "described_by", accessible->described_by);
    termite_document_key_member(doc, &first, "controls", accessible->controls);
    if (accessible->hidden) {
        termite_document_member(doc, &first, "hidden");
        termite_document_literal(doc, "true");
    }
    termite_document_literal(doc, first ? "{}" : "}");
}

/* A button node; activating it reports action. A non-NULL accessible names
 * an icon-only button for screen readers without changing what is drawn. */
static inline void termite_document_button(TermiteDocument *doc, uint64_t key, const char *text,
                                           uint64_t action, const TermiteAccessible *accessible) {
    termite_document_literal(doc, "{\"kind\":\"button\",\"key\":");
    termite_document_integer(doc, key);
    termite_document_literal(doc, ",\"text\":");
    termite_document_string(doc, text);
    termite_document_literal(doc, ",\"action\":");
    termite_document_integer(doc, action);
    if (accessible) {
        termite_document_literal(doc, ",\"accessible\":");
        termite_document_accessible(doc, accessible);
    }
    termite_document_literal(doc, "}");
}

/* ABI 1.140: queue a message for screen readers; assertive interrupts them. */
static inline void termite_document_announce(TermiteDocument *doc, const char *text, int assertive) {
    termite_document_literal(doc, "{\"op\":\"announce\",\"text\":");
    termite_document_string(doc, text);
    termite_document_literal(doc, assertive ? ",\"politeness\":\"assertive\"}" : ",\"politeness\":\"polite\"}");
}

/* ABI 1.140: the accessibility tree of the active screen, or of the
 * component root when it is not zero; bounds zero leaves out cell bounds. */
static inline void termite_document_accessibility_tree(TermiteDocument *doc, uint64_t root, int bounds) {
    termite_document_literal(doc, "{\"op\":\"accessibility_tree\"");
    if (root) {
        termite_document_literal(doc, ",\"root\":");
        termite_document_integer(doc, root);
    }
    termite_document_literal(doc, bounds ? "}" : ",\"bounds\":false}");
}

/* ABI 1.140: the linear text a screen reader hears, wrapped at width when
 * it is not zero. */
static inline void termite_document_accessibility_text(TermiteDocument *doc, uint16_t width) {
    termite_document_literal(doc, "{\"op\":\"accessibility_text\"");
    if (width) {
        termite_document_literal(doc, ",\"width\":");
        termite_document_integer(doc, width);
    }
    termite_document_literal(doc, "}");
}

/* ABI 1.140: tree changes and announcements since the previous request. */
static inline void termite_document_accessibility_events(TermiteDocument *doc) {
    termite_document_literal(doc, "{\"op\":\"accessibility_events\"}");
}

/* Read reduced motion (enabled < 0, ABI 1.139) or turn it on or off. */
static inline void termite_document_reduced_motion(TermiteDocument *doc, int enabled) {
    termite_document_literal(doc, enabled < 0 ? "{\"op\":\"reduced_motion\"}"
                                  : enabled ? "{\"op\":\"reduced_motion\",\"enabled\":true}"
                                            : "{\"op\":\"reduced_motion\",\"enabled\":false}");
}

/* ABI 1.146: read the screen-reader mode (enabled < 0) or switch it in a
 * headless session. Open a live session with the open option
 * "accessibility": {"screen_reader": true} instead. */
static inline void termite_document_screen_reader(TermiteDocument *doc, int enabled) {
    termite_document_literal(doc, enabled < 0 ? "{\"op\":\"screen_reader\"}"
                                  : enabled ? "{\"op\":\"screen_reader\",\"enabled\":true}"
                                            : "{\"op\":\"screen_reader\",\"enabled\":false}");
}

/* ABI 1.146: the screen-reader transcript lines since the previous request. */
static inline void termite_document_screen_reader_transcript(TermiteDocument *doc) {
    termite_document_literal(doc, "{\"op\":\"screen_reader_transcript\"}");
}

#endif
