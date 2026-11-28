local termite = require("termite")
local session <close> = arg[1] and termite.open_options(arg[1]) or termite.open(true, 18, 6)
for command in io.lines() do
    print(session:runtime(command))
end
