-- The Lua accessibility wrappers (termite_authoring.accessible, button,
-- announce and the query requests, ABI 1.140 and 1.146) build the same
-- requests as the C helpers. With the native module on package.cpath they
-- also name an icon-only button in a headless session.
--
--   LUA_PATH="bindings/lua/?.lua" lua5.4 tests/lua/accessibility.lua
local authoring = require("termite_authoring")

local function check(actual, expected)
    if actual ~= expected then
        error(string.format("expected %s, got %s", expected, actual), 2)
    end
end

check(authoring.accessible({}), "{}")
check(authoring.accessible({name = 'Save "now"', role = "img", live = "polite", described_by = 4, hidden = true}),
    '{"name":"Save \\"now\\"","role":"img","live":"polite","described_by":4,"hidden":true}')
-- nil keeps the derived value, an empty string is sent and a key of 0 is
-- left out, as in the C and C++ helpers (D-28).
check(authoring.accessible({name = "", labelled_by = 0, controls = 5}), '{"name":"","controls":5}')
check(authoring.button(2, "OK", 7), '{"kind":"button","key":2,"text":"OK","action":7}')
check(authoring.button(2, "★", 7, {name = "Favourite"}),
    '{"kind":"button","key":2,"text":"★","action":7,"accessible":{"name":"Favourite"}}')
check(authoring.announce("Saved"), '{"op":"announce","text":"Saved","politeness":"polite"}')
check(authoring.announce("Disk full", true), '{"op":"announce","text":"Disk full","politeness":"assertive"}')
check(authoring.accessibility_tree(), '{"op":"accessibility_tree"}')
check(authoring.accessibility_tree(3, false), '{"op":"accessibility_tree","root":3,"bounds":false}')
check(authoring.accessibility_text(30), '{"op":"accessibility_text","width":30}')
check(authoring.accessibility_events(), '{"op":"accessibility_events"}')
check(authoring.reduced_motion(), '{"op":"reduced_motion"}')
check(authoring.reduced_motion(false), '{"op":"reduced_motion","enabled":false}')
check(authoring.screen_reader(true), '{"op":"screen_reader","enabled":true}')
check(authoring.screen_reader_transcript(), '{"op":"screen_reader_transcript"}')

local found, termite = pcall(require, "termite")
if found then
    local session = termite.open(true, 20, 2)
    session:runtime(authoring.submit(authoring.button(1, "✕", 1, {name = "Close"})))
    assert(session:runtime(authoring.accessibility_tree(1, false)):find('"name":"Close"', 1, true))
    session:runtime(authoring.accessibility_events())
    session:runtime(authoring.announce("Closed"))
    assert(session:runtime(authoring.accessibility_events()):find('"text":"Closed"', 1, true))
    session:close()
    print("Lua accessibility wrappers: requests and a named icon button verified")
else
    print("Lua accessibility wrappers: requests verified (the native module is not on package.cpath)")
end
