-- Register a separately built grammar module and replay runtime requests.
-- The line protocol matches syntax_grammar.c. A host native module supplies
-- the parser entry point as light userdata and keeps the module loaded.
local termite = require("termite")
local loader = require("termite_grammar_loader")
local entry = loader.open(arg[1], arg[2])
local session <close> = termite.open(true, 20, 2)

local function status(message)
    local code = tostring(message):match("Termite error (%d+)")
    if not code then error(message, 0) end
    return ('{"status":%s}'):format(code)
end

for line in io.lines() do
    local name = line:match("^register (.+)$")
    local ok, reply
    if name then
        ok, reply = pcall(session.register_syntax_grammar, session, name, entry)
        reply = ok and '{"status":0}' or reply
    else
        ok, reply = pcall(session.runtime, session, line)
    end
    print(ok and reply or status(reply))
end
