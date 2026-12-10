#include "termite.h"

#include <lauxlib.h>
#include <lua.h>
#include <string.h>

#define SESSION "termite.session"
#define ERROR_METATABLE "termite.error"
#define PARENT_NOTICE "termite.parent_notice"

/* The module's constants: every status code, node kind and flag, input kind,
 * event kind, TERMITE_LOOP_* bit and TERMITE_CAP_* bit of termite.h, under
 * its C name without the TERMITE_ prefix. tests/verify_capabilities.py
 * compares them with the header. */
#define CONSTANT(name) {#name, (lua_Integer)TERMITE_##name}
static const struct {
    const char *name;
    lua_Integer value;
} constants[] = {
    CONSTANT(OK), CONSTANT(INVALID_ARGUMENT), CONSTANT(INVALID_HANDLE), CONSTANT(WRONG_THREAD),
    CONSTANT(BUFFER_TOO_SMALL), CONSTANT(INVALID_VIEW), CONSTANT(TERMINAL_ERROR), CONSTANT(PANIC),
    CONSTANT(CLOSED), CONSTANT(INVALID_UTF8), CONSTANT(UNSUPPORTED), CONSTANT(QUEUE_FULL),
    CONSTANT(ROW), CONSTANT(COLUMN), CONSTANT(LABEL), CONSTANT(BUTTON),
    CONSTANT(DISABLED), CONSTANT(STYLED),
    CONSTANT(TAB), CONSTANT(BACK_TAB), CONSTANT(ENTER), CONSTANT(ESCAPE), CONSTANT(INTERRUPT),
    CONSTANT(RESIZE), CONSTANT(POINTER),
    CONSTANT(IDLE), CONSTANT(UPDATED), CONSTANT(RESIZED), CONSTANT(ACTION), CONSTANT(QUIT),
    CONSTANT(TARGETED),
    CONSTANT(LOOP_WAKE), CONSTANT(LOOP_POST), CONSTANT(LOOP_WAIT_FD), CONSTANT(LOOP_WAIT_HANDLE),
    CONSTANT(LOOP_NEXT_DEADLINE),
    CONSTANT(CAP_DASHBOARD_DOCUMENT), CONSTANT(CAP_INTERACTION_DOCUMENT),
    CONSTANT(CAP_CONTENT_DOCUMENT), CONSTANT(CAP_TRANSPORT_OPTIONS),
    CONSTANT(CAP_POINTER_BOUNDARIES), CONSTANT(CAP_FOCUS_EVENTS), CONSTANT(CAP_SCREEN_MODES),
    CONSTANT(CAP_HELP_PANELS), CONSTANT(CAP_MESSAGE_ROUTING), CONSTANT(CAP_REACTIVE_STATE),
    CONSTANT(CAP_SCROLL_REGIONS), CONSTANT(CAP_SCROLLBARS), CONSTANT(CAP_SCROLLBAR_INTERACTION),
    CONSTANT(CAP_SCROLLBAR_STYLESHEET), CONSTANT(CAP_THEME_PALETTES),
    CONSTANT(CAP_BORDER_CAPTIONS), CONSTANT(CAP_POINTER_SHAPES), CONSTANT(CAP_FORCE_SCROLL),
    CONSTANT(CAP_SESSION_SUBTITLE), CONSTANT(CAP_TERMINAL_SUSPENSION),
    CONSTANT(CAP_OUTPUT_ROUTING), CONSTANT(CAP_TIMER_CONTROL), CONSTANT(CAP_WORKER_GROUPS),
    CONSTANT(CAP_WORKER_PROGRESS), CONSTANT(CAP_TABLE_LABELS), CONSTANT(CAP_STYLED_TABLE_CELLS),
    CONSTANT(CAP_TABLE_ROW_HEIGHTS), CONSTANT(CAP_TABLE_ROW_STYLES),
    CONSTANT(CAP_TABLE_SORT_AND_WIDTHS), CONSTANT(CAP_FIELD_VALIDATORS),
    CONSTANT(CAP_INPUT_TEMPLATES), CONSTANT(CAP_VALIDATION_EVENTS),
    CONSTANT(CAP_PATTERN_VALIDATORS), CONSTANT(CAP_HOST_VALIDATORS), CONSTANT(CAP_LOG_OPERATIONS),
    CONSTANT(CAP_LOG_WRAP), CONSTANT(CAP_LOG_LINE_LIMIT), CONSTANT(CAP_LOG_TEXT_FORMAT),
    CONSTANT(CAP_LOG_REPR_HIGHLIGHT), CONSTANT(CAP_LOG_HIGHLIGHT_RULES),
    CONSTANT(CAP_LOG_RENDERABLE), CONSTANT(CAP_LOG_WRITE_SCROLL), CONSTANT(CAP_LOG_WIDTH_OPTIONS),
    CONSTANT(CAP_LOG_DEFERRED_WRITES), CONSTANT(CAP_LOG_ANIMATED_SCROLL),
    CONSTANT(CAP_COMPONENT_QUERIES), CONSTANT(CAP_TIMER_MISSED_TICKS),
    CONSTANT(CAP_TIMER_DIAGNOSTICS), CONSTANT(CAP_WORKER_STATES), CONSTANT(CAP_REACTIVE_REFRESH),
    CONSTANT(CAP_TABLE_CELL_GEOMETRY), CONSTANT(CAP_TABLE_CURSOR_STYLE),
    CONSTANT(CAP_TABLE_CURSOR_MOVEMENT), CONSTANT(CAP_TABLE_CLICK_ACTIVATION),
    CONSTANT(CAP_TABLE_ANIMATED_REVEAL), CONSTANT(CAP_ATTRIBUTED_SNAPSHOT),
    CONSTANT(CAP_ATTRIBUTED_TEXT), CONSTANT(CAP_TAB_STRIP), CONSTANT(CAP_CALENDAR_EVENTS),
    CONSTANT(CAP_CALENDAR_PRESENTATION), CONSTANT(CAP_LINE_GAUGE),
    CONSTANT(CAP_SPARKLINE_PRESENTATION), CONSTANT(CAP_FOOTER_ACTIONS),
};
#undef CONSTANT

static const char *status_text(TermiteStatus status) {
    switch (status) {
    case TERMITE_OK: return "ok";
    case TERMITE_INVALID_ARGUMENT: return "invalid argument";
    case TERMITE_INVALID_HANDLE: return "invalid handle";
    case TERMITE_WRONG_THREAD: return "wrong thread";
    case TERMITE_BUFFER_TOO_SMALL: return "buffer too small";
    case TERMITE_INVALID_VIEW: return "invalid view";
    case TERMITE_TERMINAL_ERROR: return "terminal error";
    case TERMITE_PANIC: return "panic";
    case TERMITE_CLOSED: return "closed";
    case TERMITE_INVALID_UTF8: return "invalid utf8";
    case TERMITE_UNSUPPORTED: return "unsupported";
    case TERMITE_QUEUE_FULL: return "queue full";
    default: return "unknown status";
    }
}

/* Raise the error table {status = code, message = text}, whose __tostring
 * returns the message: "Termite error 3 (wrong thread)", plus " in op" when
 * op is not NULL and ": detail" when detail is not NULL. A non-NULL op and
 * detail are also the table's op and detail fields. The message text is not
 * part of the contract. */
static int raise_error(lua_State *lua, TermiteStatus status, const char *op, const char *detail) {
    lua_createtable(lua, 0, 4);
    lua_pushinteger(lua, status);
    lua_setfield(lua, -2, "status");
    luaL_Buffer message;
    luaL_buffinit(lua, &message);
    lua_pushfstring(lua, "Termite error %d (%s)", (int)status, status_text(status));
    luaL_addvalue(&message);
    if (op) {
        luaL_addstring(&message, " in ");
        luaL_addstring(&message, op);
    }
    if (detail) {
        luaL_addstring(&message, ": ");
        luaL_addstring(&message, detail);
    }
    luaL_pushresult(&message);
    lua_setfield(lua, -2, "message");
    if (op) {
        lua_pushstring(lua, op);
        lua_setfield(lua, -2, "op");
    }
    if (detail) {
        lua_pushstring(lua, detail);
        lua_setfield(lua, -2, "detail");
    }
    luaL_setmetatable(lua, ERROR_METATABLE);
    return lua_error(lua);
}

static int raise_status(lua_State *lua, TermiteStatus status, const char *detail) {
    return raise_error(lua, status, NULL, detail);
}

/* Check a status that has no detail, such as termite_wake's. */
static int check(lua_State *lua, TermiteStatus status) {
    return status == TERMITE_OK ? 0 : raise_status(lua, status, NULL);
}

static int hex_digit(char c) {
    if (c >= '0' && c <= '9') return c - '0';
    if (c >= 'a' && c <= 'f') return c - 'a' + 10;
    if (c >= 'A' && c <= 'F') return c - 'A' + 10;
    return -1;
}

static int json_hex(const char *text, size_t length, size_t *at, unsigned long *code) {
    if (length - *at < 4) return 0;
    *code = 0;
    for (size_t end = *at + 4; *at < end; ++*at) {
        int digit = hex_digit(text[*at]);
        if (digit < 0) return 0;
        *code = *code * 16 + (unsigned long)digit;
    }
    return 1;
}

/* Decode the JSON string at text[*at] in place: the decoded bytes, never
 * longer than the escaped ones, start at *start and *end is past them.
 * *at moves past the closing quote. Returns 0 on malformed input. */
static int json_string(char *text, size_t length, size_t *at, size_t *start, size_t *end) {
    if (*at >= length || text[*at] != '"') return 0;
    size_t out = *start = ++*at;
    while (*at < length) {
        char c = text[(*at)++];
        if (c == '"') {
            *end = out;
            return 1;
        }
        if (c != '\\') {
            text[out++] = c;
            continue;
        }
        if (*at >= length) return 0;
        char escape = text[(*at)++];
        switch (escape) {
        case '"': case '\\': case '/': text[out++] = escape; break;
        case 'b': text[out++] = '\b'; break;
        case 'f': text[out++] = '\f'; break;
        case 'n': text[out++] = '\n'; break;
        case 'r': text[out++] = '\r'; break;
        case 't': text[out++] = '\t'; break;
        case 'u': {
            unsigned long code = 0, low = 0;
            if (!json_hex(text, length, at, &code)) return 0;
            if (code >= 0xD800 && code < 0xDC00 && length - *at >= 2 && text[*at] == '\\' &&
                text[*at + 1] == 'u') {
                *at += 2;
                if (!json_hex(text, length, at, &low) || low < 0xDC00 || low > 0xDFFF) return 0;
                code = 0x10000 + ((code - 0xD800) << 10) + (low - 0xDC00);
            }
            if (code < 0x80) {
                text[out++] = (char)code;
            } else if (code < 0x800) {
                text[out++] = (char)(0xC0 | code >> 6);
                text[out++] = (char)(0x80 | (code & 0x3F));
            } else if (code < 0x10000) {
                text[out++] = (char)(0xE0 | code >> 12);
                text[out++] = (char)(0x80 | (code >> 6 & 0x3F));
                text[out++] = (char)(0x80 | (code & 0x3F));
            } else {
                text[out++] = (char)(0xF0 | code >> 18);
                text[out++] = (char)(0x80 | (code >> 12 & 0x3F));
                text[out++] = (char)(0x80 | (code >> 6 & 0x3F));
                text[out++] = (char)(0x80 | (code & 0x3F));
            }
            break;
        }
        default: return 0;
        }
    }
    return 0;
}

static void json_space(const char *text, size_t length, size_t *at) {
    while (*at < length && (text[*at] == ' ' || text[*at] == '\n' || text[*at] == '\r' ||
                            text[*at] == '\t'))
        ++*at;
}

/* Find op and message in a termite_last_error object, a flat JSON object
 * whose values are strings, numbers or null, decoding them in place and
 * terminating each with a NUL. Returns 0 on malformed input. */
static int parse_last_error(char *text, size_t length, const char **op, const char **message) {
    size_t at = 0;
    json_space(text, length, &at);
    if (at >= length || text[at++] != '{') return 0;
    for (;;) {
        json_space(text, length, &at);
        if (at < length && text[at] == '}') return 1;
        size_t key_start, key_end, value_start, value_end;
        if (!json_string(text, length, &at, &key_start, &key_end)) return 0;
        json_space(text, length, &at);
        if (at >= length || text[at++] != ':') return 0;
        json_space(text, length, &at);
        if (at < length && text[at] == '"') {
            if (!json_string(text, length, &at, &value_start, &value_end)) return 0;
            const char *key = text + key_start;
            size_t key_length = key_end - key_start;
            const char **field = key_length == 2 && memcmp(key, "op", 2) == 0 ? op
                                 : key_length == 7 && memcmp(key, "message", 7) == 0 ? message
                                                                                     : NULL;
            /* The closing quote's byte, at or after value_end, takes the NUL. */
            text[value_end] = '\0';
            if (field) *field = text + value_start;
        } else {
            while (at < length && text[at] != ',' && text[at] != '}') ++at;
        }
        json_space(text, length, &at);
        if (at < length && text[at] == ',') {
            ++at;
            continue;
        }
        return at < length && text[at] == '}';
    }
}

/* Check a status of a call on handle, raising the error table with the
 * library's detail (termite_last_error, ABI 1.150): of the last call on the
 * session, or of this thread's open or close for handle 0. */
static int check_on(lua_State *lua, TermiteHandle handle, TermiteStatus status) {
    if (status == TERMITE_OK) return 0;
    size_t length = 0;
    if ((termite_abi_version() & 0xFFFF) < 150 ||
        termite_last_error(handle, NULL, 0, &length) != TERMITE_OK || length == 0)
        return raise_status(lua, status, NULL);
    char *text = lua_newuserdatauv(lua, length, 0);
    const char *op = NULL, *message = NULL;
    if (termite_last_error(handle, (uint8_t *)text, length, &length) != TERMITE_OK ||
        !parse_last_error(text, length, &op, &message))
        return raise_status(lua, status, NULL);
    return raise_error(lua, status, op, message);
}

static int error_string(lua_State *lua) {
    luaL_checktype(lua, 1, LUA_TTABLE);
    lua_getfield(lua, 1, "message");
    return 1;
}

static lua_Integer unsigned_arg(lua_State *lua, int index, lua_Integer maximum) {
    lua_Integer value = luaL_checkinteger(lua, index);
    luaL_argcheck(lua, value >= 0 && value <= maximum, index, "integer outside supported range");
    return value;
}

static TermiteHandle *session(lua_State *lua) {
    return luaL_checkudata(lua, 1, SESSION);
}

/* An optional unsigned argument: 0 when it is absent or nil. */
static lua_Integer optional_unsigned_arg(lua_State *lua, int index, lua_Integer maximum) {
    return lua_isnoneornil(lua, index) ? 0 : unsigned_arg(lua, index, maximum);
}

/* termite.open(headless[, columns, rows]): the size defaults to 0 by 0,
 * which a live session ignores. */
static int open_session(lua_State *lua) {
    luaL_checktype(lua, 1, LUA_TBOOLEAN);
    uint32_t headless = (uint32_t)lua_toboolean(lua, 1);
    uint16_t columns = (uint16_t)optional_unsigned_arg(lua, 2, UINT16_MAX);
    uint16_t rows = (uint16_t)optional_unsigned_arg(lua, 3, UINT16_MAX);
    TermiteHandle *handle = lua_newuserdatauv(lua, sizeof *handle, 0);
    *handle = 0;
    luaL_setmetatable(lua, SESSION);
    check_on(lua, 0, termite_open(headless, columns, rows, handle));
    return 1;
}

static int open_options(lua_State *lua) {
    size_t length;
    const char *input = luaL_checklstring(lua, 1, &length);
    if ((termite_capabilities() & TERMITE_CAP_TRANSPORT_OPTIONS) == 0)
        return raise_status(lua, TERMITE_UNSUPPORTED, "Termite library lacks transport options");
    TermiteHandle *handle = lua_newuserdatauv(lua, sizeof *handle, 0);
    *handle = 0;
    luaL_setmetatable(lua, SESSION);
    check_on(lua, 0, termite_open_with_options((const uint8_t *)input, length, handle));
    return 1;
}

static int close_session(lua_State *lua) {
    TermiteHandle *handle = session(lua);
    if (*handle == 0) return 0;
    TermiteStatus status = termite_close(*handle);
    if (status != TERMITE_WRONG_THREAD) *handle = 0;
    /* A released handle's detail is the thread's (handle 0). */
    return check_on(lua, *handle, status);
}

static int collect_session(lua_State *lua) {
    TermiteHandle *handle = session(lua);
    if (*handle != 0) termite_close(*handle);
    *handle = 0;
    return 0;
}

static lua_Integer field_int(lua_State *lua, int table, const char *field,
                              lua_Integer fallback, lua_Integer maximum) {
    lua_pushstring(lua, field);
    int type = lua_rawget(lua, table);
    lua_Integer value = type == LUA_TNIL ? fallback : unsigned_arg(lua, -1, maximum);
    lua_pop(lua, 1);
    return value;
}

/* Deprecated since 0.6: parent is a 0-based index into the node array. In
 * 0.7 it becomes the 1-based Lua index of the parent node. With warnings on
 * (lua -W, or warn("@on")) the first node with a parent field in a Lua state
 * issues this notice once. */
static void parent_notice(lua_State *lua) {
    if (lua_getfield(lua, LUA_REGISTRYINDEX, PARENT_NOTICE) == LUA_TNIL) {
        lua_pushboolean(lua, 1);
        lua_setfield(lua, LUA_REGISTRYINDEX, PARENT_NOTICE);
        lua_warning(lua, "termite: the submit node field 'parent' is a 0-based index; "
                         "Termite 0.7 makes it the 1-based Lua index of the parent node "
                         "(see docs/stability.md)", 0);
    }
    lua_pop(lua, 1);
}

static void read_node(lua_State *lua, TermiteNode *node) {
    int table = lua_absindex(lua, -1);
    luaL_checktype(lua, table, LUA_TTABLE);
    node->key = (uint64_t)field_int(lua, table, "key", 0, LUA_MAXINTEGER);
    node->action = (uint64_t)field_int(lua, table, "action", 0, LUA_MAXINTEGER);
    node->kind = (uint32_t)field_int(lua, table, "kind", 0, UINT32_MAX);
    node->parent = (uint32_t)field_int(lua, table, "parent", UINT32_MAX, UINT32_MAX);
    if (node->parent != UINT32_MAX) parent_notice(lua);
    node->flags = (uint32_t)field_int(lua, table, "flags", 0, UINT32_MAX);
    node->style.foreground = (uint32_t)field_int(lua, table, "foreground", 0, UINT32_MAX);
    node->style.background = (uint32_t)field_int(lua, table, "background", 0, UINT32_MAX);
    node->style.bold = (uint32_t)field_int(lua, table, "bold", 0, 1);
    lua_pushliteral(lua, "text");
    int type = lua_rawget(lua, table);
    if (type != LUA_TNIL) {
        luaL_checktype(lua, -1, LUA_TSTRING);
        size_t length;
        node->text = (const uint8_t *)lua_tolstring(lua, -1, &length);
        if (length > UINT32_MAX) luaL_error(lua, "text input is too large");
        node->text_length = (uint32_t)length;
    }
    lua_pop(lua, 1);
}

/* session:submit, session:inject, session:poll and session:snapshot wrap the
 * legacy ABI 1.0 calls: frozen and supported, but new code uses
 * session:runtime with submit, inject_interaction, poll_interaction and
 * snapshot_text. */
static int submit(lua_State *lua) {
    TermiteHandle handle = *session(lua);
    luaL_checktype(lua, 2, LUA_TTABLE);
    size_t length = lua_rawlen(lua, 2);
    luaL_argcheck(lua, length > 0 && length <= 65536, 2, "invalid node count");
    TermiteNode *nodes = lua_newuserdatauv(lua, length * sizeof *nodes, 0);
    for (size_t index = 0; index < length; ++index) {
        lua_rawgeti(lua, 2, (lua_Integer)(index + 1));
        nodes[index] = (TermiteNode){0};
        read_node(lua, &nodes[index]);
        lua_pop(lua, 1);
    }
    return check_on(lua, handle, termite_submit(handle, nodes, (uint32_t)length));
}

/* session:inject(kind[, columns, rows]): the size defaults to 0 by 0. */
static int inject(lua_State *lua) {
    TermiteHandle handle = *session(lua);
    uint32_t kind = (uint32_t)unsigned_arg(lua, 2, UINT32_MAX);
    uint16_t columns = (uint16_t)optional_unsigned_arg(lua, 3, UINT16_MAX);
    uint16_t rows = (uint16_t)optional_unsigned_arg(lua, 4, UINT16_MAX);
    return check_on(lua, handle, termite_inject(handle, kind, columns, rows));
}

static int poll(lua_State *lua) {
    TermiteHandle handle = *session(lua);
    uint32_t timeout = (uint32_t)unsigned_arg(lua, 2, UINT32_MAX);
    TermiteEvent event;
    check_on(lua, handle, termite_poll(handle, timeout, &event));
    lua_pushinteger(lua, event.kind);
    lua_pushinteger(lua, (lua_Integer)event.action);
    lua_pushinteger(lua, event.columns);
    lua_pushinteger(lua, event.rows);
    return 4;
}

static int draw(lua_State *lua) {
    TermiteHandle handle = *session(lua);
    return check_on(lua, handle, termite_draw(handle));
}

static int snapshot(lua_State *lua) {
    TermiteHandle handle = *session(lua);
    size_t length = 0;
    check_on(lua, handle, termite_snapshot(handle, NULL, 0, &length));
    luaL_Buffer buffer;
    char *data = luaL_buffinitsize(lua, &buffer, length);
    check_on(lua, handle, termite_snapshot(handle, (uint8_t *)data, length, &length));
    luaL_pushresultsize(&buffer, length);
    return 1;
}

/* ABI 1.56: the last draw with text attributes, in the attributed snapshot
 * format of docs/transport-protocol.md. */
static int snapshot_attributed(lua_State *lua) {
    TermiteHandle handle = *session(lua);
    if ((termite_capabilities() & TERMITE_CAP_ATTRIBUTED_SNAPSHOT) == 0)
        return raise_status(lua, TERMITE_UNSUPPORTED, "Termite library lacks attributed snapshots");
    size_t length = 0;
    check_on(lua, handle, termite_snapshot_attributed(handle, NULL, 0, &length));
    luaL_Buffer buffer;
    char *data = luaL_buffinitsize(lua, &buffer, length);
    check_on(lua, handle, termite_snapshot_attributed(handle, (uint8_t *)data, length, &length));
    luaL_pushresultsize(&buffer, length);
    return 1;
}

static int runtime_document(lua_State *lua) {
    TermiteHandle handle = *session(lua);
    size_t length;
    const char *input = luaL_checklstring(lua, 2, &length);
    if ((termite_capabilities() & TERMITE_CAP_DASHBOARD_DOCUMENT) == 0)
        return raise_status(lua, TERMITE_UNSUPPORTED, "Termite library lacks dashboard document support");
    check_on(lua, handle, termite_runtime(handle, (const uint8_t *)input, length));
    check_on(lua, handle, termite_runtime_reply(handle, NULL, 0, &length));
    luaL_Buffer buffer;
    char *reply = luaL_buffinitsize(lua, &buffer, length);
    check_on(lua, handle, termite_runtime_reply(handle, (uint8_t *)reply, length, &length));
    luaL_pushresultsize(&buffer, length);
    return 1;
}

/* session:register_syntax_grammar(name, entry) takes a light userdata holding a
 * trusted generated parser entry point from a host native module. Keep that
 * module loaded until the grammar is removed or the session closes. */
static int register_syntax_grammar(lua_State *lua) {
    TermiteHandle handle = *session(lua);
    size_t length;
    const char *name = luaL_checklstring(lua, 2, &length);
    luaL_checktype(lua, 3, LUA_TLIGHTUSERDATA);
    void *entry = lua_touserdata(lua, 3);
    TermiteSyntaxLanguage language;
    memcpy(&language, &entry, sizeof language);
    check_on(lua, handle, termite_register_syntax_grammar(handle, (const uint8_t *)name, length, language));
    return 0;
}

/* ABI 1.136 event loop. session:waker() enables wakeups and returns an
 * integer waker id; termite.wake(id) and termite.post(id, tag[, payload])
 * may run on any thread (for example from another Lua state). */
static int waker(lua_State *lua) {
    TermiteHandle handle = *session(lua);
    TermiteWaker id = 0;
    check_on(lua, handle, termite_waker(handle, &id));
    lua_pushinteger(lua, (lua_Integer)id);
    return 1;
}

static TermiteWaker session_waker(lua_State *lua) {
    TermiteHandle handle = *session(lua);
    TermiteWaker id = 0;
    check_on(lua, handle, termite_waker(handle, &id));
    return id;
}

static int post_message(lua_State *lua, TermiteWaker id, int first) {
    lua_Integer tag = unsigned_arg(lua, first, LUA_MAXINTEGER);
    size_t length = 0;
    const char *payload = luaL_optlstring(lua, first + 1, NULL, &length);
    return check(lua, termite_post(id, (uint64_t)tag, (const uint8_t *)payload, length));
}

static int session_wake(lua_State *lua) { return check(lua, termite_wake(session_waker(lua))); }

static int session_post(lua_State *lua) { return post_message(lua, session_waker(lua), 2); }

static int wake_id(lua_State *lua) {
    return check(lua, termite_wake((TermiteWaker)unsigned_arg(lua, 1, LUA_MAXINTEGER)));
}

static int post_id(lua_State *lua) {
    return post_message(lua, (TermiteWaker)unsigned_arg(lua, 1, LUA_MAXINTEGER), 2);
}

static int wait_handle(lua_State *lua) {
    TermiteHandle owner = *session(lua);
    intptr_t handle = -1;
    check_on(lua, owner, termite_wait_handle(owner, &handle));
    lua_pushinteger(lua, (lua_Integer)handle);
    return 1;
}

/* Milliseconds until the session needs servicing, or nil. */
static int next_deadline(lua_State *lua) {
    TermiteHandle handle = *session(lua);
    int64_t milliseconds = -1;
    check_on(lua, handle, termite_next_deadline_ms(handle, &milliseconds));
    if (milliseconds < 0) lua_pushnil(lua);
    else lua_pushinteger(lua, (lua_Integer)milliseconds);
    return 1;
}

static int event_loop_features(lua_State *lua) {
    lua_pushinteger(lua, (lua_Integer)termite_event_loop_features());
    return 1;
}

static int capabilities(lua_State *lua) {
    lua_pushinteger(lua, (lua_Integer)termite_capabilities());
    return 1;
}

static int abi_version(lua_State *lua) {
    lua_pushinteger(lua, termite_abi_version());
    return 1;
}

int luaopen_termite(lua_State *lua) {
    luaL_newmetatable(lua, ERROR_METATABLE);
    lua_pushcfunction(lua, error_string);
    lua_setfield(lua, -2, "__tostring");
    lua_pop(lua, 1);
    if (termite_abi_version() >> 16 != TERMITE_ABI_MAJOR)
        return raise_status(lua, TERMITE_UNSUPPORTED, "Termite ABI major version must be 1");
    const luaL_Reg methods[] = {
        {"close", close_session}, {"submit", submit}, {"inject", inject},
        {"poll", poll}, {"draw", draw}, {"snapshot", snapshot},
        {"snapshot_attributed", snapshot_attributed},
        {"runtime", runtime_document}, {"register_syntax_grammar", register_syntax_grammar},
        {"waker", waker}, {"wake", session_wake}, {"post", session_post},
        {"wait_handle", wait_handle}, {"next_deadline", next_deadline},
        {NULL, NULL},
    };
    luaL_newmetatable(lua, SESSION);
    lua_pushcfunction(lua, collect_session);
    lua_setfield(lua, -2, "__gc");
    lua_pushcfunction(lua, close_session);
    lua_setfield(lua, -2, "__close");
    luaL_newlib(lua, methods);
    lua_setfield(lua, -2, "__index");
    lua_pop(lua, 1);
    const luaL_Reg module[] = {
        {"open", open_session}, {"open_options", open_options},
        {"capabilities", capabilities}, {"abi_version", abi_version},
        {"event_loop_features", event_loop_features}, {"wake", wake_id}, {"post", post_id},
        {NULL, NULL},
    };
    luaL_newlib(lua, module);
    for (size_t index = 0; index < sizeof constants / sizeof constants[0]; ++index) {
        lua_pushinteger(lua, constants[index].value);
        lua_setfield(lua, -2, constants[index].name);
    }
    return 1;
}
