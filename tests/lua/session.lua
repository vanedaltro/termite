-- The Lua module's surface for 1.0 (API-17, API-25 and API-27): the
-- constants of termite.h, error tables with a status, open and inject with
-- optional sizes, and session:snapshot_attributed. Needs the native module
-- on package.cpath; tests/verify-lua.sh builds it and runs this file.
--
--   LUA_CPATH="target/debug/?.so" lua5.4 tests/lua/session.lua
local termite = require("termite")

local function check(actual, expected)
    if actual ~= expected then
        error(string.format("expected %s, got %s", tostring(expected), tostring(actual)), 2)
    end
end

-- Constants share the C names without the TERMITE_ prefix.
check(termite.OK, 0)
check(termite.INVALID_ARGUMENT, 1)
check(termite.WRONG_THREAD, 3)
check(termite.UNSUPPORTED, 10)
check(termite.QUEUE_FULL, 11)
check(termite.COLUMN, 2)
check(termite.BUTTON, 4)
check(termite.STYLED, 2)
check(termite.ESCAPE, 4)
check(termite.POINTER, 7)
check(termite.ACTION, 3)
check(termite.QUIT, 4)
check(termite.LOOP_NEXT_DEADLINE, 16)
check(termite.event_loop_features() & termite.LOOP_WAKE, termite.LOOP_WAKE)

-- A failed call raises a table with the status and a message.
local session <close> = termite.open(true)
local ok, failure = pcall(session.runtime, session, "{")
check(ok, false)
check(type(failure), "table")
check(failure.status, termite.INVALID_ARGUMENT)
check(tostring(failure), failure.message)
assert(failure.message:find("^Termite error 1 %(invalid argument%)"), failure.message)
-- ABI 1.150: the library's detail fills the op, the detail and the message.
ok, failure = pcall(session.runtime, session, '{"op":"submit","root":{"kind":"lable","key":1}}')
check(ok, false)
check(failure.status, termite.INVALID_ARGUMENT)
check(failure.op, "submit")
assert(failure.detail and failure.detail:find("lable", 1, true), failure.detail)
check(failure.message, "Termite error 1 (invalid argument) in submit: " .. failure.detail)
ok, failure = pcall(termite.open_options, '{"version":1,"options":{"backend":"telepathy"}}')
check(ok, false)
check(failure.op, "termite_open_with_options")
assert(failure.detail:find("telepathy", 1, true), failure.detail)
session:draw()
session:close()
ok, failure = pcall(session.draw, session)
check(ok, false)
check(failure.status, termite.INVALID_HANDLE)
check(tostring(failure), "Termite error 2 (invalid handle)")
-- Argument errors stay ordinary Lua errors.
ok, failure = pcall(termite.open, true, -1, 1)
check(ok, false)
check(type(failure), "string")

-- Sizes are optional; a resize takes them, other inputs do not.
local sized <close> = termite.open(true, 10, 2)
sized:submit({{key = 1, kind = termite.LABEL, text = "Hi"}})
sized:inject(termite.TAB)
sized:inject(termite.RESIZE, 12, 3)
local columns, rows
for _ = 1, 2 do
    local event, _, width, height = sized:poll(0)
    if event == termite.RESIZED then columns, rows = width, height end
end
check(columns, 12)
check(rows, 3)
sized:draw()
local attributed = sized:snapshot_attributed()
assert(#attributed > 0, "the attributed snapshot is empty")
check(#sized:snapshot() > 0, true)
print("Lua session: constants, error tables, optional sizes and the attributed snapshot verified")
