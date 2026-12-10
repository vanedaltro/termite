local termite = require("termite")
local session <close> = termite.open(false)
local count = 0

local function submit()
    -- parent is the 0-based index of the parent node; 0.7 makes it 1-based.
    session:submit({
        {key = 1, kind = termite.COLUMN},
        {key = 2, kind = termite.LABEL, parent = 0, text = "Count: " .. count},
        {key = 3, kind = termite.ROW, parent = 0},
        {key = 4, kind = termite.BUTTON, parent = 2, text = "[-]", action = 1},
        {key = 5, kind = termite.BUTTON, parent = 2, text = "[+]", action = 2},
    })
end

submit()
while true do
    session:draw()
    local event, action = session:poll(250)
    if event == termite.QUIT then break end
    if event == termite.ACTION then -- a button was pressed
        if action == 1 then count = count - 1 end
        if action == 2 then count = count + 1 end
        submit()
    end
end
