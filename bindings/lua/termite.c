#include "termite.h"

#include <lauxlib.h>
#include <lua.h>
#include <string.h>

#define SESSION "termite.session"

static int check(lua_State *lua, TermiteStatus status) {
    return status == TERMITE_OK ? 0 : luaL_error(lua, "Termite error %d", (int)status);
}

static lua_Integer unsigned_arg(lua_State *lua, int index, lua_Integer maximum) {
    lua_Integer value = luaL_checkinteger(lua, index);
    luaL_argcheck(lua, value >= 0 && value <= maximum, index, "integer outside supported range");
    return value;
}

static TermiteHandle *session(lua_State *lua) {
    return luaL_checkudata(lua, 1, SESSION);
}

static int open_session(lua_State *lua) {
    luaL_checktype(lua, 1, LUA_TBOOLEAN);
    uint32_t headless = (uint32_t)lua_toboolean(lua, 1);
    uint16_t columns = (uint16_t)unsigned_arg(lua, 2, UINT16_MAX);
    uint16_t rows = (uint16_t)unsigned_arg(lua, 3, UINT16_MAX);
    TermiteHandle *handle = lua_newuserdatauv(lua, sizeof *handle, 0);
    *handle = 0;
    luaL_setmetatable(lua, SESSION);
    check(lua, termite_open(headless, columns, rows, handle));
    return 1;
}

static int open_options(lua_State *lua) {
    size_t length;
    const char *input = luaL_checklstring(lua, 1, &length);
    if ((termite_capabilities() & TERMITE_CAP_TRANSPORT_OPTIONS) == 0)
        return luaL_error(lua, "Termite library lacks transport options");
    TermiteHandle *handle = lua_newuserdatauv(lua, sizeof *handle, 0);
    *handle = 0;
    luaL_setmetatable(lua, SESSION);
    check(lua, termite_open_with_options((const uint8_t *)input, length, handle));
    return 1;
}

static int close_session(lua_State *lua) {
    TermiteHandle *handle = session(lua);
    if (*handle == 0) return 0;
    TermiteStatus status = termite_close(*handle);
    if (status != TERMITE_WRONG_THREAD) *handle = 0;
    return check(lua, status);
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

static void read_node(lua_State *lua, TermiteNode *node) {
    int table = lua_absindex(lua, -1);
    luaL_checktype(lua, table, LUA_TTABLE);
    node->key = (uint64_t)field_int(lua, table, "key", 0, LUA_MAXINTEGER);
    node->action = (uint64_t)field_int(lua, table, "action", 0, LUA_MAXINTEGER);
    node->kind = (uint32_t)field_int(lua, table, "kind", 0, UINT32_MAX);
    node->parent = (uint32_t)field_int(lua, table, "parent", UINT32_MAX, UINT32_MAX);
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
    return check(lua, termite_submit(handle, nodes, (uint32_t)length));
}

static int inject(lua_State *lua) {
    TermiteHandle handle = *session(lua);
    uint32_t kind = (uint32_t)unsigned_arg(lua, 2, UINT32_MAX);
    uint16_t columns = (uint16_t)unsigned_arg(lua, 3, UINT16_MAX);
    uint16_t rows = (uint16_t)unsigned_arg(lua, 4, UINT16_MAX);
    return check(lua, termite_inject(handle, kind, columns, rows));
}

static int poll(lua_State *lua) {
    TermiteHandle handle = *session(lua);
    uint32_t timeout = (uint32_t)unsigned_arg(lua, 2, UINT32_MAX);
    TermiteEvent event;
    check(lua, termite_poll(handle, timeout, &event));
    lua_pushinteger(lua, event.kind);
    lua_pushinteger(lua, (lua_Integer)event.action);
    lua_pushinteger(lua, event.columns);
    lua_pushinteger(lua, event.rows);
    return 4;
}

static int draw(lua_State *lua) { return check(lua, termite_draw(*session(lua))); }

static int snapshot(lua_State *lua) {
    TermiteHandle handle = *session(lua);
    size_t length = 0;
    check(lua, termite_snapshot(handle, NULL, 0, &length));
    luaL_Buffer buffer;
    char *data = luaL_buffinitsize(lua, &buffer, length);
    check(lua, termite_snapshot(handle, (uint8_t *)data, length, &length));
    luaL_pushresultsize(&buffer, length);
    return 1;
}

static int runtime_document(lua_State *lua) {
    TermiteHandle handle = *session(lua);
    size_t length;
    const char *input = luaL_checklstring(lua, 2, &length);
    if ((termite_capabilities() & TERMITE_CAP_DASHBOARD_DOCUMENT) == 0)
        return luaL_error(lua, "Termite library lacks dashboard document support");
    check(lua, termite_runtime(handle, (const uint8_t *)input, length));
    check(lua, termite_runtime_reply(handle, NULL, 0, &length));
    luaL_Buffer buffer;
    char *reply = luaL_buffinitsize(lua, &buffer, length);
    check(lua, termite_runtime_reply(handle, (uint8_t *)reply, length, &length));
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
    check(lua, termite_register_syntax_grammar(handle, (const uint8_t *)name, length, language));
    return 0;
}

/* ABI 1.136 event loop. session:waker() enables wakeups and returns an
 * integer waker id; termite.wake(id) and termite.post(id, tag[, payload])
 * may run on any thread (for example from another Lua state). */
static int waker(lua_State *lua) {
    TermiteWaker id = 0;
    check(lua, termite_waker(*session(lua), &id));
    lua_pushinteger(lua, (lua_Integer)id);
    return 1;
}

static TermiteWaker session_waker(lua_State *lua) {
    TermiteWaker id = 0;
    check(lua, termite_waker(*session(lua), &id));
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
    intptr_t handle = -1;
    check(lua, termite_wait_handle(*session(lua), &handle));
    lua_pushinteger(lua, (lua_Integer)handle);
    return 1;
}

/* Milliseconds until the session needs servicing, or nil. */
static int next_deadline(lua_State *lua) {
    int64_t milliseconds = -1;
    check(lua, termite_next_deadline_ms(*session(lua), &milliseconds));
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
    if (termite_abi_version() >> 16 != 1) return luaL_error(lua, "Termite ABI major version must be 1");
    const luaL_Reg methods[] = {
        {"close", close_session}, {"submit", submit}, {"inject", inject},
        {"poll", poll}, {"draw", draw}, {"snapshot", snapshot},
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
    lua_pushinteger(lua, TERMITE_CAP_DASHBOARD_DOCUMENT);
    lua_setfield(lua, -2, "CAP_DASHBOARD_DOCUMENT");
    lua_pushinteger(lua, TERMITE_CAP_INTERACTION_DOCUMENT);
    lua_setfield(lua, -2, "CAP_INTERACTION_DOCUMENT");
    lua_pushinteger(lua, TERMITE_CAP_CONTENT_DOCUMENT);
    lua_setfield(lua, -2, "CAP_CONTENT_DOCUMENT");
    lua_pushinteger(lua, TERMITE_CAP_TRANSPORT_OPTIONS);
    lua_setfield(lua, -2, "CAP_TRANSPORT_OPTIONS");
    lua_pushinteger(lua, TERMITE_CAP_POINTER_BOUNDARIES);
    lua_setfield(lua, -2, "CAP_POINTER_BOUNDARIES");
    lua_pushinteger(lua, TERMITE_CAP_FOCUS_EVENTS);
    lua_setfield(lua, -2, "CAP_FOCUS_EVENTS");
    lua_pushinteger(lua, TERMITE_CAP_SCREEN_MODES);
    lua_setfield(lua, -2, "CAP_SCREEN_MODES");
    lua_pushinteger(lua, TERMITE_CAP_HELP_PANELS);
    lua_setfield(lua, -2, "CAP_HELP_PANELS");
    lua_pushinteger(lua, TERMITE_CAP_MESSAGE_ROUTING);
    lua_setfield(lua, -2, "CAP_MESSAGE_ROUTING");
    lua_pushinteger(lua, TERMITE_CAP_REACTIVE_STATE);
    lua_setfield(lua, -2, "CAP_REACTIVE_STATE");
    lua_pushinteger(lua, TERMITE_CAP_SCROLL_REGIONS);
    lua_setfield(lua, -2, "CAP_SCROLL_REGIONS");
    lua_pushinteger(lua, TERMITE_CAP_SCROLLBARS);
    lua_setfield(lua, -2, "CAP_SCROLLBARS");
    lua_pushinteger(lua, TERMITE_CAP_SCROLLBAR_INTERACTION);
    lua_setfield(lua, -2, "CAP_SCROLLBAR_INTERACTION");
    lua_pushinteger(lua, TERMITE_CAP_SCROLLBAR_STYLESHEET);
    lua_setfield(lua, -2, "CAP_SCROLLBAR_STYLESHEET");
    lua_pushinteger(lua, TERMITE_CAP_THEME_PALETTES);
    lua_setfield(lua, -2, "CAP_THEME_PALETTES");
    lua_pushinteger(lua, TERMITE_CAP_BORDER_CAPTIONS);
    lua_setfield(lua, -2, "CAP_BORDER_CAPTIONS");
    lua_pushinteger(lua, TERMITE_CAP_POINTER_SHAPES);
    lua_setfield(lua, -2, "CAP_POINTER_SHAPES");
    lua_pushinteger(lua, TERMITE_CAP_FORCE_SCROLL);
    lua_setfield(lua, -2, "CAP_FORCE_SCROLL");
    lua_pushinteger(lua, TERMITE_CAP_SESSION_SUBTITLE);
    lua_setfield(lua, -2, "CAP_SESSION_SUBTITLE");
    lua_pushinteger(lua, TERMITE_CAP_TERMINAL_SUSPENSION);
    lua_setfield(lua, -2, "CAP_TERMINAL_SUSPENSION");
    lua_pushinteger(lua, TERMITE_CAP_OUTPUT_ROUTING);
    lua_setfield(lua, -2, "CAP_OUTPUT_ROUTING");
    lua_pushinteger(lua, TERMITE_CAP_TIMER_CONTROL);
    lua_setfield(lua, -2, "CAP_TIMER_CONTROL");
    lua_pushinteger(lua, TERMITE_CAP_WORKER_GROUPS);
    lua_setfield(lua, -2, "CAP_WORKER_GROUPS");
    lua_pushinteger(lua, TERMITE_CAP_WORKER_PROGRESS);
    lua_setfield(lua, -2, "CAP_WORKER_PROGRESS");
    lua_pushinteger(lua, TERMITE_CAP_TABLE_LABELS);
    lua_setfield(lua, -2, "CAP_TABLE_LABELS");
    lua_pushinteger(lua, TERMITE_CAP_STYLED_TABLE_CELLS);
    lua_setfield(lua, -2, "CAP_STYLED_TABLE_CELLS");
    lua_pushinteger(lua, TERMITE_CAP_TABLE_ROW_HEIGHTS);
    lua_setfield(lua, -2, "CAP_TABLE_ROW_HEIGHTS");
    lua_pushinteger(lua, TERMITE_CAP_TABLE_ROW_STYLES);
    lua_setfield(lua, -2, "CAP_TABLE_ROW_STYLES");
    lua_pushinteger(lua, TERMITE_CAP_TABLE_SORT_AND_WIDTHS);
    lua_setfield(lua, -2, "CAP_TABLE_SORT_AND_WIDTHS");
    lua_pushinteger(lua, TERMITE_CAP_FIELD_VALIDATORS);
    lua_setfield(lua, -2, "CAP_FIELD_VALIDATORS");
    lua_pushinteger(lua, TERMITE_CAP_INPUT_TEMPLATES);
    lua_setfield(lua, -2, "CAP_INPUT_TEMPLATES");
    lua_pushinteger(lua, TERMITE_CAP_VALIDATION_EVENTS);
    lua_setfield(lua, -2, "CAP_VALIDATION_EVENTS");
    lua_pushinteger(lua, TERMITE_CAP_PATTERN_VALIDATORS);
    lua_setfield(lua, -2, "CAP_PATTERN_VALIDATORS");
    lua_pushinteger(lua, TERMITE_CAP_HOST_VALIDATORS);
    lua_setfield(lua, -2, "CAP_HOST_VALIDATORS");
    lua_pushinteger(lua, TERMITE_CAP_LOG_OPERATIONS);
    lua_setfield(lua, -2, "CAP_LOG_OPERATIONS");
    lua_pushinteger(lua, TERMITE_CAP_LOG_WRAP);
    lua_setfield(lua, -2, "CAP_LOG_WRAP");
    lua_pushinteger(lua, TERMITE_CAP_LOG_LINE_LIMIT);
    lua_setfield(lua, -2, "CAP_LOG_LINE_LIMIT");
    lua_pushinteger(lua, TERMITE_CAP_LOG_TEXT_FORMAT);
    lua_setfield(lua, -2, "CAP_LOG_TEXT_FORMAT");
    lua_pushinteger(lua, TERMITE_CAP_LOG_REPR_HIGHLIGHT);
    lua_setfield(lua, -2, "CAP_LOG_REPR_HIGHLIGHT");
    lua_pushinteger(lua, TERMITE_CAP_LOG_HIGHLIGHT_RULES);
    lua_setfield(lua, -2, "CAP_LOG_HIGHLIGHT_RULES");
    lua_pushinteger(lua, TERMITE_CAP_LOG_RENDERABLE);
    lua_setfield(lua, -2, "CAP_LOG_RENDERABLE");
    lua_pushinteger(lua, TERMITE_CAP_LOG_WRITE_SCROLL);
    lua_setfield(lua, -2, "CAP_LOG_WRITE_SCROLL");
    lua_pushinteger(lua, TERMITE_CAP_LOG_WIDTH_OPTIONS);
    lua_setfield(lua, -2, "CAP_LOG_WIDTH_OPTIONS");
    lua_pushinteger(lua, TERMITE_CAP_LOG_DEFERRED_WRITES);
    lua_setfield(lua, -2, "CAP_LOG_DEFERRED_WRITES");
    lua_pushinteger(lua, TERMITE_CAP_LOG_ANIMATED_SCROLL);
    lua_setfield(lua, -2, "CAP_LOG_ANIMATED_SCROLL");
    lua_pushinteger(lua, TERMITE_CAP_COMPONENT_QUERIES);
    lua_setfield(lua, -2, "CAP_COMPONENT_QUERIES");
    lua_pushinteger(lua, TERMITE_CAP_TIMER_MISSED_TICKS);
    lua_setfield(lua, -2, "CAP_TIMER_MISSED_TICKS");
    lua_pushinteger(lua, TERMITE_CAP_TIMER_DIAGNOSTICS);
    lua_setfield(lua, -2, "CAP_TIMER_DIAGNOSTICS");
    lua_pushinteger(lua, TERMITE_CAP_WORKER_STATES);
    lua_setfield(lua, -2, "CAP_WORKER_STATES");
    lua_pushinteger(lua, TERMITE_CAP_REACTIVE_REFRESH);
    lua_setfield(lua, -2, "CAP_REACTIVE_REFRESH");
    lua_pushinteger(lua, TERMITE_CAP_TABLE_CELL_GEOMETRY);
    lua_setfield(lua, -2, "CAP_TABLE_CELL_GEOMETRY");
    lua_pushinteger(lua, TERMITE_CAP_TABLE_CURSOR_STYLE);
    lua_setfield(lua, -2, "CAP_TABLE_CURSOR_STYLE");
    lua_pushinteger(lua, TERMITE_CAP_TABLE_CURSOR_MOVEMENT);
    lua_setfield(lua, -2, "CAP_TABLE_CURSOR_MOVEMENT");
    lua_pushinteger(lua, TERMITE_CAP_TABLE_CLICK_ACTIVATION);
    lua_setfield(lua, -2, "CAP_TABLE_CLICK_ACTIVATION");
    lua_pushinteger(lua, TERMITE_CAP_TABLE_ANIMATED_REVEAL);
    lua_setfield(lua, -2, "CAP_TABLE_ANIMATED_REVEAL");
    lua_pushinteger(lua, TERMITE_CAP_ATTRIBUTED_SNAPSHOT);
    lua_setfield(lua, -2, "CAP_ATTRIBUTED_SNAPSHOT");
    lua_pushinteger(lua, TERMITE_CAP_ATTRIBUTED_TEXT);
    lua_setfield(lua, -2, "CAP_ATTRIBUTED_TEXT");
    lua_pushinteger(lua, TERMITE_CAP_TAB_STRIP);
    lua_setfield(lua, -2, "CAP_TAB_STRIP");
    lua_pushinteger(lua, TERMITE_CAP_CALENDAR_EVENTS);
    lua_setfield(lua, -2, "CAP_CALENDAR_EVENTS");
    lua_pushinteger(lua, TERMITE_CAP_CALENDAR_PRESENTATION);
    lua_setfield(lua, -2, "CAP_CALENDAR_PRESENTATION");
    lua_pushinteger(lua, TERMITE_CAP_LINE_GAUGE);
    lua_setfield(lua, -2, "CAP_LINE_GAUGE");
    lua_pushinteger(lua, TERMITE_CAP_SPARKLINE_PRESENTATION);
    lua_setfield(lua, -2, "CAP_SPARKLINE_PRESENTATION");
    lua_pushinteger(lua, TERMITE_CAP_FOOTER_ACTIONS);
    lua_setfield(lua, -2, "CAP_FOOTER_ACTIONS");
    return 1;
}
