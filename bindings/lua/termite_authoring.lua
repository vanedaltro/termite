-- termite_authoring: pure-Lua builders for scene protocol requests. Every
-- function returns a JSON string: a node document to nest in another, or a
-- request for session:runtime. The functions below are the module's public
-- surface (docs/stability.md); local functions are not.
local authoring = {}

local function quote(text)
    local escaped = text:gsub('[%z\1-\31"\\]', function(char)
        if char == '"' or char == '\\' then return '\\' .. char end
        return string.format('\\u%04x', char:byte())
    end)
    return '"' .. escaped .. '"'
end

-- A style object: foreground and background color codes (as in termite.h)
-- and bold.
function authoring.style(style)
    return string.format('{"foreground":%d,"background":%d,"bold":%s}',
        style.foreground or 0, style.background or 0, style.bold and "true" or "false")
end

-- A label node, styled when style (a table as for authoring.style) is given.
function authoring.label(key, text, style)
    local format = '{"kind":"label","key":%d,"text":%s%s}'
    return string.format(format, key, quote(text), style and ',"style":' .. authoring.style(style) or '')
end

local function group(kind, key, children)
    return string.format('{"kind":"%s","key":%d,"children":[%s]}', kind, key, table.concat(children, ","))
end

-- A row node holding finished node documents, laid out side by side.
function authoring.row(key, children)
    return group("row", key, children)
end

-- A column node holding finished node documents, stacked top to bottom.
function authoring.column(key, children)
    return group("column", key, children)
end

-- A table row whose cells map column keys to text.
function authoring.table_row(key, cells)
    local columns = {}
    for column, text in pairs(cells) do
        columns[#columns + 1] = string.format('"%d":%s', column, quote(text))
    end
    table.sort(columns)
    return string.format('{"key":%d,"cells":{%s}}', key, table.concat(columns, ","))
end

-- One captured write for "stdout" or "stderr" as a write_output request.
function authoring.write_output(stream, text)
    return string.format('{"op":"write_output","stream":%s,"text":%s}', quote(stream), quote(text))
end

-- Return a print-compatible function that submits each call as one
-- record on the stream through session:runtime.
function authoring.output_printer(session, stream)
    return function(...)
        local parts = table.pack(...)
        for index = 1, parts.n do parts[index] = tostring(parts[index]) end
        return session:runtime(authoring.write_output(stream, table.concat(parts, "\t", 1, parts.n) .. "\n"))
    end
end

-- ABI 1.141: an inject_interaction request with committed text that no
-- single key carries (an emoji, an input-method commit).
function authoring.text_input(text)
    return '{"op":"inject_interaction","input":{"kind":"text","text":' .. quote(text) .. '}}'
end

-- ABI 1.141: an inject_interaction request with one input-method composition
-- step. phase is "start", "update", "commit" or "cancel"; caret is a byte
-- offset into text, or nil for the end of the preedit.
function authoring.compose(phase, text, caret)
    local request = '{"op":"inject_interaction","input":{"kind":"compose","phase":' .. quote(phase)
        .. ',"text":' .. quote(text or "")
    if caret ~= nil then
        request = request .. string.format(',"caret":%d', caret)
    end
    return request .. '}}'
end

-- ABI 1.140: the value of a node's "accessible" field. The table takes
-- name, description, role (a WAI-ARIA 1.2 role such as "img"), live ("off",
-- "polite" or "assertive"), value_text, role_description, the keys
-- labelled_by, described_by and controls, and hidden. An absent (nil) field
-- keeps the built-in mapping; a string is sent as it is, even when empty,
-- and a key of 0 counts as absent, as in the C and C++ helpers.
function authoring.accessible(fields)
    local parts = {}
    for _, name in ipairs({"name", "description", "role", "live", "value_text", "role_description"}) do
        if fields[name] ~= nil then
            parts[#parts + 1] = quote(name) .. ":" .. quote(fields[name])
        end
    end
    for _, name in ipairs({"labelled_by", "described_by", "controls"}) do
        if fields[name] ~= nil and fields[name] ~= 0 then
            parts[#parts + 1] = string.format('%s:%d', quote(name), fields[name])
        end
    end
    if fields.hidden then
        parts[#parts + 1] = '"hidden":true'
    end
    return "{" .. table.concat(parts, ",") .. "}"
end

-- A button node; accessible (a table as for authoring.accessible) names an
-- icon-only button for screen readers without changing what is drawn.
function authoring.button(key, text, action, accessible)
    local node = string.format('{"kind":"button","key":%d,"text":%s,"action":%d', key, quote(text), action)
    if accessible then
        node = node .. ',"accessible":' .. authoring.accessible(accessible)
    end
    return node .. "}"
end

-- ABI 1.140: an announce request; assertive interrupts the screen reader.
function authoring.announce(text, assertive)
    return string.format('{"op":"announce","text":%s,"politeness":"%s"}', quote(text),
        assertive and "assertive" or "polite")
end

-- ABI 1.140: the accessibility tree of the active screen, or of the
-- component root; bounds = false leaves out cell bounds.
function authoring.accessibility_tree(root, bounds)
    local request = '{"op":"accessibility_tree"'
    if root then
        request = request .. string.format(',"root":%d', root)
    end
    if bounds == false then
        request = request .. ',"bounds":false'
    end
    return request .. "}"
end

-- ABI 1.140: the linear text a screen reader hears, wrapped at width if given.
function authoring.accessibility_text(width)
    if width then
        return string.format('{"op":"accessibility_text","width":%d}', width)
    end
    return '{"op":"accessibility_text"}'
end

-- ABI 1.140: tree changes and announcements since the previous request.
function authoring.accessibility_events()
    return '{"op":"accessibility_events"}'
end

-- Read reduced motion (enabled = nil) or turn it on or off.
function authoring.reduced_motion(enabled)
    if enabled == nil then
        return '{"op":"reduced_motion"}'
    end
    return string.format('{"op":"reduced_motion","enabled":%s}', enabled and "true" or "false")
end

-- ABI 1.146: read the screen-reader mode (enabled = nil) or switch it in a
-- headless session.
function authoring.screen_reader(enabled)
    if enabled == nil then
        return '{"op":"screen_reader"}'
    end
    return string.format('{"op":"screen_reader","enabled":%s}', enabled and "true" or "false")
end

-- ABI 1.146: the screen-reader transcript lines since the previous request.
function authoring.screen_reader_transcript()
    return '{"op":"screen_reader_transcript"}'
end

-- A submit request whose root is a finished node document.
function authoring.submit(root)
    return '{"op":"submit","root":' .. root .. '}'
end

return authoring
