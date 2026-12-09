-- The Lua composition wrappers (termite_authoring.text_input and compose,
-- ABI 1.141) build the same inject_interaction requests as the C helpers.
-- With the native module on package.cpath they also drive a headless field.
--
--   LUA_PATH="bindings/lua/?.lua" lua5.4 tests/lua/composition.lua
local authoring = require("termite_authoring")

local function check(actual, expected)
    if actual ~= expected then
        error(string.format("expected %s, got %s", expected, actual), 2)
    end
end

check(authoring.compose("start"),
    '{"op":"inject_interaction","input":{"kind":"compose","phase":"start","text":""}}')
check(authoring.compose("update", "かな", 3),
    '{"op":"inject_interaction","input":{"kind":"compose","phase":"update","text":"かな","caret":3}}')
check(authoring.text_input('a"\n'),
    '{"op":"inject_interaction","input":{"kind":"text","text":"a\\"\\u000a"}}')

local found, termite = pcall(require, "termite")
if found then
    local session = termite.open(true, 12, 2)
    session:runtime('{"op":"submit","root":{"kind":"editor","key":1,"mode":"field","value":"a"}}')
    session:runtime('{"op":"focus","key":1}')
    for _, request in ipairs({authoring.compose("update", "に"), authoring.compose("commit", "二"),
                              authoring.text_input("👍")}) do
        assert(session:runtime(request):find('"accepted":true', 1, true))
        session:runtime('{"op":"poll_interaction","timeout_ms":0}')
    end
    assert(session:runtime('{"op":"widget_state","key":1}'):find('"value":"a二👍"', 1, true))
    session:close()
    print("Lua composition wrappers: requests and a headless field verified")
else
    print("Lua composition wrappers: requests verified (the native module is not on package.cpath)")
end
