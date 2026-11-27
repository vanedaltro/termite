local termite = require("termite")
local session <close> = termite.open(true, 18, 6)
for command in io.lines() do
    print(session:runtime(command))
end
