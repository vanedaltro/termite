local termite = require("termite")
local headless = arg[1] == "--headless"
local session <close> = termite.open(headless, 16, 3)
local count, next_step = 0, 1
local replay = {1, 3, 6, 2, 3, 2, 4}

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
    if headless then
        local frame = session:snapshot()
        print((frame:gsub(".", function(c) return ("%02x"):format(c:byte()) end)))
        assert(replay[next_step], "replay exhausted before quit")
        session:inject(replay[next_step], 12, 3)
        next_step = next_step + 1
    end
    local event, action = session:poll(headless and 0 or 250)
    while not headless and event == 0 do event, action = session:poll(250) end
    if headless then print(("event %d %d"):format(event, action)) end
    if event == 4 then break end
    if event == 3 then
        if action == 1 and count > math.mininteger then count = count - 1 end
        if action == 2 and count < math.maxinteger then count = count + 1 end
        submit()
    end
end
