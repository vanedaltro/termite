local termite = require("termite")
local composing = arg[1] == "--compose"
local session <close> = arg[1] and not composing and termite.open_options(arg[1]) or termite.open(true, 18, 6)
if composing then
    local authoring = require("termite_authoring")
    local styled = authoring.label(3, 'TUI "界"', {foreground = 2, bold = true})
    local row = authoring.table_row(10, {[1] = [[a\b]]})
    local grid = '{"kind":"table","key":4,"columns":[{"key":1,"header":"Value","width":8}],"rows":['
        .. row .. '],"options":{"height":2}}'
    session:runtime(authoring.submit(authoring.column(1, {authoring.row(2, {styled}), grid})))
end
for command in io.lines() do
    print(session:runtime(command))
end
