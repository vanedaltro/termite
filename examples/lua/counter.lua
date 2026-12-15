local termite = require("termite")
local headless = arg[1] == "--headless"
local session <close> = termite.open(headless, 16, 3)
local count, next_step = 0, 1
local replay = {termite.TAB, termite.ENTER, termite.RESIZE, termite.BACK_TAB, termite.ENTER,
                termite.BACK_TAB, termite.ESCAPE}

local function submit()
    -- parent is the 1-based index of the parent node in this array.
    session:submit({
        {key = 1, kind = termite.COLUMN},
        {key = 2, kind = termite.LABEL, parent = 1, text = "Count: " .. count},
        {key = 3, kind = termite.ROW, parent = 1},
        {key = 4, kind = termite.BUTTON, parent = 3, text = "[-]", action = 1},
        {key = 5, kind = termite.BUTTON, parent = 3, text = "[+]", action = 2},
    })
end

submit()
while true do
    session:draw()
    if headless then
        local frame = session:snapshot()
        print((frame:gsub(".", function(c) return ("%02x"):format(c:byte()) end)))
        assert(replay[next_step], "replay exhausted before quit")
        session:inject(replay[next_step], 12, 3)
        next_step = next_step + 1
    end
    local event, action = session:poll(headless and 0 or 250)
    while not headless and event == termite.IDLE do event, action = session:poll(250) end
    if headless then print(("event %d %d"):format(event, action)) end
    if event == termite.QUIT then break end
    if event == termite.ACTION then
        if action == 1 and count > math.mininteger then count = count - 1 end
        if action == 2 and count < math.maxinteger then count = count + 1 end
        submit()
    end
end
