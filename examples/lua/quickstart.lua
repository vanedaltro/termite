local termite = require("termite")
local session <close> = termite.open(false, 0, 0)
local count = 0

local function submit()
    session:submit({
        {key = 1, kind = 2},
        {key = 2, kind = 3, parent = 0, text = "Count: " .. count},
        {key = 3, kind = 1, parent = 0},
        {key = 4, kind = 4, parent = 2, text = "[-]", action = 1},
        {key = 5, kind = 4, parent = 2, text = "[+]", action = 2},
    })
end

submit()
while true do
    session:draw()
    local event, action = session:poll(250)
    if event == 4 then break end -- quit
    if event == 3 then -- a button was pressed
        if action == 1 then count = count - 1 end
        if action == 2 then count = count + 1 end
        submit()
    end
end
