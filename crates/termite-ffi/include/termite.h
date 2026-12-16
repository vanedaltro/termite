#ifndef TERMITE_H
#define TERMITE_H
#include <stddef.h>
#include <stdint.h>
#ifdef __cplusplus
extern "C" {
#endif

/* The C ABI of Termite, version 1.
 *
 * What ABI 1 freezes. Each item keeps its meaning for every 1.N release, and
 * a later minor only adds:
 *   - the exported functions declared here, their signatures and the
 *     platform's default C calling convention;
 *   - the layouts of TermiteNode, TermiteStyle and TermiteEvent;
 *   - status codes 0 to 11 (codes 12 to 255 are reserved) and the rule that
 *     a function returns only codes that existed in the minor that added it;
 *     treat any other nonzero code as a failure;
 *   - capability mask bits 0 to 62, with bit 63 reserved and always zero;
 *   - the TERMITE_LOOP_* bits;
 *   - the handle, waker, thread-ownership and reply-lifetime rules;
 *   - the status, kind and op of a termite_last_error detail (ABI 1.150);
 *   - the snapshot encodings (termite_snapshot, the attributed snapshot and
 *     snapshot text version 1) and the transport options document version 1;
 *   - every document operation name, request field, enum value and reply key
 *     released so far, and each feature_capabilities name with its first
 *     minor.
 *
 * Not frozen: error message text, the order of keys in a reply, and new
 * reply keys, which a later minor may add (ignore keys you do not know).
 * docs/dashboard-protocol.md#what-abi-1-freezes gives the full rules.
 *
 * TERMITE_ABI_MAJOR and TERMITE_ABI_MINOR give the version this header
 * describes. Compare them with termite_abi_version() at run time: the
 * library may be older or newer than the header. */
#define TERMITE_ABI_MAJOR 1
#define TERMITE_ABI_MINOR 150

/* A session handle written by termite_open or termite_open_with_options.
 * Zero is never a valid handle. */
typedef uint64_t TermiteHandle;
/* The result of every call that can fail: TERMITE_OK or another status code. */
typedef int32_t TermiteStatus;

/* Status codes: TERMITE_OK on success, otherwise the reason the call failed.
 * TERMITE_WRONG_THREAD means the call ran on a thread that does not own the
 * session; TERMITE_INVALID_VIEW means a submitted node tree was malformed. */
enum {
    TERMITE_OK = 0,
    TERMITE_INVALID_ARGUMENT = 1,
    TERMITE_INVALID_HANDLE = 2,
    TERMITE_WRONG_THREAD = 3,
    TERMITE_BUFFER_TOO_SMALL = 4,
    TERMITE_INVALID_VIEW = 5,
    TERMITE_TERMINAL_ERROR = 6,
    TERMITE_PANIC = 7,
    TERMITE_CLOSED = 8,
    TERMITE_INVALID_UTF8 = 9,
    TERMITE_UNSUPPORTED = 10,
    /* ABI 1.136. termite_post found 65,536 unread messages queued. */
    TERMITE_QUEUE_FULL = 11
};

/* Node kinds and flags: TermiteNode.kind is TERMITE_ROW, TERMITE_COLUMN,
 * TERMITE_LABEL or TERMITE_BUTTON, and TermiteNode.flags combines
 * TERMITE_DISABLED and TERMITE_STYLED (apply TermiteNode.style). Only rows
 * and columns have children. */
enum {
    TERMITE_ROW = 1,
    TERMITE_COLUMN = 2,
    TERMITE_LABEL = 3,
    TERMITE_BUTTON = 4,
    TERMITE_DISABLED = 1,
    TERMITE_STYLED = 2
};

/* Input kinds for termite_inject. TERMITE_RESIZE uses columns and rows as
 * the new size; TERMITE_POINTER uses them as the cell that was clicked. */
enum {
    TERMITE_TAB = 1,
    TERMITE_BACK_TAB = 2,
    TERMITE_ENTER = 3,
    TERMITE_ESCAPE = 4,
    TERMITE_INTERRUPT = 5,
    TERMITE_RESIZE = 6,
    TERMITE_POINTER = 7
};

/* Event kinds in TermiteEvent.kind. TERMITE_IDLE: nothing happened.
 * TERMITE_UPDATED: state changed, so draw again. TERMITE_RESIZED: columns
 * and rows hold the new size. TERMITE_ACTION: a button or binding reported
 * TermiteEvent.action. TERMITE_QUIT: the session should end (Escape, or an
 * interrupt with no quit binding to confirm). TERMITE_TARGETED: a pointer
 * press or a focusable container's activation hit the node whose key is in
 * TermiteEvent.action. */
enum {
    TERMITE_IDLE = 0,
    TERMITE_UPDATED = 1,
    TERMITE_RESIZED = 2,
    TERMITE_ACTION = 3,
    TERMITE_QUIT = 4,
    TERMITE_TARGETED = 5
};

/* Color codes: 0 default, 1 bright white (ANSI 15), 2 bright cyan (ANSI 14),
 * 0x100 | index for a palette entry (0 to 255), 0x01RRGGBB for RGB.
 * bold is 0 or 1; any other value is TERMITE_INVALID_ARGUMENT. */
typedef struct {
    uint32_t foreground, background, bold;
} TermiteStyle;

/* One node of a submitted tree. key is unique in the tree; action is what a
 * button reports when activated; text and text_length are the UTF-8 label;
 * parent is the index of an earlier row or column, or UINT32_MAX for the
 * root; kind is a node kind and flags a set of node flags. */
typedef struct {
    uint64_t key, action;
    const uint8_t *text;
    uint32_t text_length, parent, kind, flags;
    TermiteStyle style;
} TermiteNode;

/* What termite_poll reports: kind is an event kind, action the reported
 * action or targeted key, and columns and rows the size after a resize. */
typedef struct {
    uint64_t action;
    uint32_t kind;
    uint16_t columns, rows;
} TermiteEvent;

/* Capability bits reported by termite_capabilities, one per feature of ABI
 * 1.1 to 1.63. Test a bit before using its feature, so an older library is
 * detected. The mask is complete: bits 0 to 62 keep their meaning for the
 * life of ABI 1, bit 63 is reserved and always zero, and no bit is added.
 * Features from ABI 1.64 on are named by the feature_capabilities document
 * operation (ABI 1.100), with the first minor of each name listed in
 * docs/dashboard-protocol.md. */
#define TERMITE_CAP_DASHBOARD_DOCUMENT UINT64_C(1)
#define TERMITE_CAP_INTERACTION_DOCUMENT UINT64_C(2)
#define TERMITE_CAP_CONTENT_DOCUMENT UINT64_C(4)
#define TERMITE_CAP_TRANSPORT_OPTIONS UINT64_C(8)
#define TERMITE_CAP_POINTER_BOUNDARIES UINT64_C(16)
#define TERMITE_CAP_FOCUS_EVENTS UINT64_C(32)
#define TERMITE_CAP_SCREEN_MODES UINT64_C(64)
#define TERMITE_CAP_HELP_PANELS UINT64_C(128)
#define TERMITE_CAP_MESSAGE_ROUTING UINT64_C(256)
#define TERMITE_CAP_REACTIVE_STATE UINT64_C(512)
#define TERMITE_CAP_SCROLL_REGIONS UINT64_C(1024)
#define TERMITE_CAP_SCROLLBARS UINT64_C(2048)
#define TERMITE_CAP_SCROLLBAR_INTERACTION UINT64_C(4096)
#define TERMITE_CAP_SCROLLBAR_STYLESHEET UINT64_C(8192)
#define TERMITE_CAP_THEME_PALETTES UINT64_C(16384)
#define TERMITE_CAP_BORDER_CAPTIONS UINT64_C(32768)
#define TERMITE_CAP_POINTER_SHAPES UINT64_C(65536)
#define TERMITE_CAP_FORCE_SCROLL UINT64_C(131072)
#define TERMITE_CAP_SESSION_SUBTITLE UINT64_C(262144)
#define TERMITE_CAP_TERMINAL_SUSPENSION UINT64_C(524288)
#define TERMITE_CAP_OUTPUT_ROUTING UINT64_C(1048576)
#define TERMITE_CAP_TIMER_CONTROL UINT64_C(2097152)
#define TERMITE_CAP_WORKER_GROUPS UINT64_C(4194304)
#define TERMITE_CAP_WORKER_PROGRESS UINT64_C(8388608)
#define TERMITE_CAP_TABLE_LABELS UINT64_C(16777216)
#define TERMITE_CAP_STYLED_TABLE_CELLS UINT64_C(33554432)
#define TERMITE_CAP_TABLE_ROW_HEIGHTS UINT64_C(67108864)
#define TERMITE_CAP_TABLE_ROW_STYLES UINT64_C(134217728)
#define TERMITE_CAP_TABLE_SORT_AND_WIDTHS UINT64_C(268435456)
#define TERMITE_CAP_FIELD_VALIDATORS UINT64_C(536870912)
#define TERMITE_CAP_INPUT_TEMPLATES UINT64_C(1073741824)
#define TERMITE_CAP_VALIDATION_EVENTS UINT64_C(2147483648)
#define TERMITE_CAP_PATTERN_VALIDATORS UINT64_C(4294967296)
#define TERMITE_CAP_HOST_VALIDATORS UINT64_C(8589934592)
#define TERMITE_CAP_LOG_OPERATIONS UINT64_C(17179869184)
#define TERMITE_CAP_LOG_WRAP UINT64_C(34359738368)
#define TERMITE_CAP_LOG_LINE_LIMIT UINT64_C(68719476736)
#define TERMITE_CAP_LOG_TEXT_FORMAT UINT64_C(137438953472)
#define TERMITE_CAP_LOG_REPR_HIGHLIGHT UINT64_C(274877906944)
#define TERMITE_CAP_LOG_HIGHLIGHT_RULES UINT64_C(549755813888)
#define TERMITE_CAP_LOG_RENDERABLE UINT64_C(1099511627776)
#define TERMITE_CAP_LOG_WRITE_SCROLL UINT64_C(2199023255552)
#define TERMITE_CAP_LOG_WIDTH_OPTIONS UINT64_C(4398046511104)
#define TERMITE_CAP_LOG_DEFERRED_WRITES UINT64_C(8796093022208)
#define TERMITE_CAP_LOG_ANIMATED_SCROLL UINT64_C(17592186044416)
#define TERMITE_CAP_COMPONENT_QUERIES UINT64_C(35184372088832)
#define TERMITE_CAP_TIMER_MISSED_TICKS UINT64_C(70368744177664)
#define TERMITE_CAP_TIMER_DIAGNOSTICS UINT64_C(140737488355328)
#define TERMITE_CAP_WORKER_STATES UINT64_C(281474976710656)
#define TERMITE_CAP_REACTIVE_REFRESH UINT64_C(562949953421312)
#define TERMITE_CAP_TABLE_CELL_GEOMETRY UINT64_C(1125899906842624)
#define TERMITE_CAP_TABLE_CURSOR_STYLE UINT64_C(2251799813685248)
#define TERMITE_CAP_TABLE_CURSOR_MOVEMENT UINT64_C(4503599627370496)
#define TERMITE_CAP_TABLE_CLICK_ACTIVATION UINT64_C(9007199254740992)
#define TERMITE_CAP_TABLE_ANIMATED_REVEAL UINT64_C(18014398509481984)
#define TERMITE_CAP_ATTRIBUTED_SNAPSHOT UINT64_C(36028797018963968)
#define TERMITE_CAP_ATTRIBUTED_TEXT UINT64_C(72057594037927936)
#define TERMITE_CAP_TAB_STRIP UINT64_C(144115188075855872)
#define TERMITE_CAP_CALENDAR_EVENTS UINT64_C(288230376151711744)
#define TERMITE_CAP_CALENDAR_PRESENTATION UINT64_C(576460752303423488)
#define TERMITE_CAP_LINE_GAUGE UINT64_C(1152921504606846976)
#define TERMITE_CAP_SPARKLINE_PRESENTATION UINT64_C(2305843009213693952)
#define TERMITE_CAP_FOOTER_ACTIONS UINT64_C(4611686018427387904)

/* High 16 bits are the ABI major version, low 16 bits are the minor version. */
uint32_t termite_abi_version(void);

/* ABI 1.1. The TERMITE_CAP_* bits of the features this library supports.
 * Features after ABI 1.63 have no bit; ask the feature_capabilities document
 * operation for them by name. Any thread. */
uint64_t termite_capabilities(void);
/* ABI 1.1. Run one document request: a JSON object of 1 to 1,048,576
 * immutable UTF-8 bytes (see docs/dashboard-protocol.md). The previous reply
 * is cleared first. The new reply uses termite_snapshot's size-query
 * contract and stays valid until the next runtime request or close; a
 * failed request leaves no reply. An empty or oversized request is
 * TERMITE_INVALID_ARGUMENT and invalid UTF-8 is TERMITE_INVALID_UTF8. */
TermiteStatus termite_runtime(TermiteHandle handle, const uint8_t *input, size_t length);
/* ABI 1.1. Copy the reply of the last successful termite_runtime call, with
 * the same buffer and size-query rules as termite_snapshot. */
TermiteStatus termite_runtime_reply(TermiteHandle handle, uint8_t *output,
                                    size_t capacity, size_t *required);

/* 0 = live terminal, 1 = headless. Dimensions are used only in headless mode.
 * The output points to one writable handle. Each session belongs to its opening
 * OS thread. Close on that thread. Closing releases the handle even on I/O
 * failure. Reusing a released handle returns TERMITE_INVALID_HANDLE. */
TermiteStatus termite_open(uint32_t headless, uint16_t columns, uint16_t rows,
                           TermiteHandle *output);
/* ABI 1.4. Open using the versioned JSON document in docs/transport-protocol.md.
 * The UTF-8 input is immutable for the duration of the call. On failure, output
 * is zero. Thread ownership and close semantics match termite_open. */
TermiteStatus termite_open_with_options(const uint8_t *input, size_t length,
                                       TermiteHandle *output);
/* Close the session on its owner thread and give the terminal back. The
 * handle is released even when restoring the terminal fails. A session
 * still open when its owner thread exits is closed then, and its handle
 * and waker are released. */
TermiteStatus termite_close(TermiteHandle handle);

/* ABI 1.150 (feature name error_details). Copy the detail of a failed call
 * as one UTF-8 JSON object, with the same buffer and size-query rules as
 * termite_snapshot:
 *
 *   {"status":1,"kind":"invalid_request","op":"submit","message":"..."}
 *
 * status is the code the call returned. kind names the cause: a status name
 * in lowercase (such as "invalid_argument" or "panic"), the snake_case name
 * of a runtime error (such as "invalid_view" or "unsupported_operation") or
 * a document error ("invalid_request", "invalid_markup", "invalid_color" or
 * "invalid_pattern"); docs/dashboard-protocol.md#error-details lists them.
 * op is the document operation of a failed termite_runtime request when the
 * request names one, otherwise the C function, such as "termite_draw".
 * status, kind and op are frozen, and later minors may add kinds; the
 * message text is not frozen, and later minors may add keys.
 *
 * With a session handle: owner thread only. It reports the last call on
 * that session that names it, other than termite_last_error itself. Each
 * such call replaces the detail: a failure records it and a success clears
 * it, so after a successful call required is 0 and nothing is written.
 * Calls from another thread (TERMITE_WRONG_THREAD), calls with a handle no
 * session has, and termite_wake and termite_post record nothing. A session
 * that is close-only after TERMITE_PANIC still reports the panic.
 *
 * With handle 0: any thread. It reports the calling thread's last
 * termite_open, termite_open_with_options or termite_close call, replaced
 * the same way; termite_close is here because it releases the handle even
 * when it fails.
 *
 * Read the detail right after the failed call. Copying it changes nothing,
 * so it can be read twice. It stays until the next call it reports on, or
 * until termite_close releases the session. Returns TERMITE_OK,
 * TERMITE_INVALID_ARGUMENT, TERMITE_INVALID_HANDLE, TERMITE_WRONG_THREAD or
 * TERMITE_BUFFER_TOO_SMALL. */
TermiteStatus termite_last_error(TermiteHandle handle, uint8_t *output, size_t capacity,
                                 size_t *required);

/* Legacy (ABI 1.0): prefer the submit document operation through
 * termite_runtime. termite_submit, termite_inject, termite_poll and
 * termite_snapshot are frozen: they work for the life of ABI 1 and are
 * tested, but never gain fields, kinds or values.
 *
 * Nodes have unique keys. The root is first and uses parent UINT32_MAX. Each
 * later parent is an earlier container's index. Siblings are in array order.
 * Inputs remain valid and unmodified until the call returns. Termite copies
 * the node data and text. Nonempty text needs readable UTF-8 bytes. */
TermiteStatus termite_submit(TermiteHandle handle, const TermiteNode *nodes,
                             uint32_t count);
/* Legacy (ABI 1.0): prefer the inject_interaction document operation.
 * Handle one input (an input kind) as if the terminal had sent it, mainly
 * for headless sessions and tests. Read the outcome with termite_poll. */
TermiteStatus termite_inject(TermiteHandle handle, uint32_t kind, uint16_t columns,
                             uint16_t rows);
/* Legacy (ABI 1.0): prefer the poll_interaction document operation with
 * pointer_boundaries: true.
 * Wait up to timeout_ms for the next input and handle it. output points to
 * one writable TermiteEvent; nothing to handle reports TERMITE_IDLE. */
TermiteStatus termite_poll(TermiteHandle handle, uint32_t timeout_ms, TermiteEvent *output);
/* Lay out and paint the submitted tree to the terminal (or the headless
 * buffer) and keep the frame for termite_snapshot. */
TermiteStatus termite_draw(TermiteHandle handle);

/* Legacy (ABI 1.0): prefer termite_snapshot_attributed or the
 * snapshot_text document operation.
 * Copy the last successful draw. Query with output = NULL and capacity = 0.
 * required points to one writable size and cannot overlap output. No partial
 * copy is made when capacity is too small. Empty before the first draw.
 * Encoding: little-endian u16 columns, u16 rows, then row-major cells.
 * Each cell: u16 width (0 for continuations), u32 fg, u32 bg, u8 bold,
 * u32 UTF-8 length, then that many text bytes. */
TermiteStatus termite_snapshot(TermiteHandle handle, uint8_t *output,
                               size_t capacity, size_t *required);

/* ABI 1.56. Copy the last successful draw with text attributes using the
 * same buffer and lifetime rules as termite_snapshot. See the attributed
 * snapshot format in docs/transport-protocol.md. */
TermiteStatus termite_snapshot_attributed(TermiteHandle handle, uint8_t *output,
                                          size_t capacity, size_t *required);

/* ABI 1.119. A trusted generated Tree-sitter parser entry point, such as
 * tree_sitter_json, cast to this type. */
typedef const void *(*TermiteSyntaxLanguage)(void);

/* ABI 1.119. Register or replace a caller-provided grammar for editor syntax
 * profiles. The name has 1 to 64 UTF-8 bytes. Termite calls language once and
 * checks the parser ABI. The parser code and grammar storage, including any
 * loaded module, must stay valid until the remove_syntax_grammar document
 * operation succeeds or the session closes. Packaged names are rejected.
 * Returns TERMITE_UNSUPPORTED when the library lacks the syntax feature; the
 * syntax_catalog document operation reports that support.
 * See docs/dashboard-protocol.md. */
TermiteStatus termite_register_syntax_grammar(TermiteHandle handle, const uint8_t *name,
                                              size_t length, TermiteSyntaxLanguage language);

/* ABI 1.136. Embeddable event loop: cross-thread wakeups, posted messages,
 * an OS readiness handle and the next deadline. See docs/async.md.
 *
 * Thread safety: termite_wake, termite_post and termite_event_loop_features
 * may run on any thread at any time, concurrently with a blocking
 * termite_poll. Every other call here runs on the session's owner thread. */
typedef uint64_t TermiteWaker;

/* termite_event_loop_features bits. */
#define TERMITE_LOOP_WAKE UINT64_C(1)
#define TERMITE_LOOP_POST UINT64_C(2)
#define TERMITE_LOOP_WAIT_FD UINT64_C(4)
#define TERMITE_LOOP_WAIT_HANDLE UINT64_C(8)
#define TERMITE_LOOP_NEXT_DEADLINE UINT64_C(16)

/* The event-loop calls this library supports, as TERMITE_LOOP_* bits. */
uint64_t termite_event_loop_features(void);

/* Owner thread. Enable wakeups for the session and write its waker id. Once
 * enabled, a blocking termite_poll (and the poll and poll_interaction
 * operations) also returns early, as idle, when a wake, post or finished
 * worker arrives. The id stays valid until termite_close; afterwards wake
 * and post return TERMITE_INVALID_HANDLE. Repeated calls write the same id,
 * which today equals the session handle; do not rely on that. */
TermiteStatus termite_waker(TermiteHandle handle, TermiteWaker *output);

/* Any thread. Interrupt a blocking poll, make the wait handle ready and
 * resume an awaited next event. Wakes coalesce until an idle poll observes
 * one. TERMITE_CLOSED once the session is closing. */
TermiteStatus termite_wake(TermiteWaker waker);

/* Any thread. Queue a tagged message for the owner, who reads it with the
 * poll_posted document operation. The payload is NULL with length 0, or up
 * to 1,048,576 immutable UTF-8 bytes copied before the call returns.
 * Messages from one thread arrive in the order that thread posted them.
 * TERMITE_QUEUE_FULL when 65,536 messages are unread. */
TermiteStatus termite_post(TermiteWaker waker, uint64_t tag, const uint8_t *payload,
                           size_t length);

/* Owner thread. Write the OS readiness handle: a file descriptor on Unix or a
 * waitable event HANDLE on Windows, cast to intptr_t. It is ready while
 * terminal input, a posted message, a wake, a finished worker, injected
 * headless input or a due deadline needs servicing. After it becomes ready,
 * call the non-blocking polls (poll_posted, termite_poll or poll_interaction
 * with timeout 0, poll_runtime) until each returns nothing; that re-arms it.
 * Spurious readiness is allowed. The session owns the handle: never read,
 * reset or close it, and stop waiting on it after termite_close. Live
 * sessions start one helper thread that watches the terminal.
 * TERMITE_UNSUPPORTED on platforms without such handles. */
TermiteStatus termite_wait_handle(TermiteHandle handle, intptr_t *output);

/* Owner thread. Write how many milliseconds (rounded up) an external loop
 * may sleep before the session needs servicing: 0 when work is pending,
 * otherwise the next timer, animation frame, toast expiry, tooltip reveal
 * or live clock repaint, or -1 when none is scheduled. Headless sessions
 * count on their manual clock. */
TermiteStatus termite_next_deadline_ms(TermiteHandle handle, int64_t *output);

#ifdef __cplusplus
}
#endif
#endif
