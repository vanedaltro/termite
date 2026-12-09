local authoring = {}

local function quote(text)
    local escaped = text:gsub('[%z\1-\31"\\]', function(char)
        if char == '"' or char == '\\' then return '\\' .. char end
        return string.format('\\u%04x', char:byte())
    end)
    return '"' .. escaped .. '"'
end

function authoring.style(style)
    return string.format('{"foreground":%d,"background":%d,"bold":%s}',
        style.foreground or 0, style.background or 0, style.bold and "true" or "false")
end

function authoring.label(key, text, style)
    local format = '{"kind":"label","key":%d,"text":%s%s}'
    return string.format(format, key, quote(text), style and ',"style":' .. authoring.style(style) or '')
end

local function group(kind, key, children)
    return string.format('{"kind":"%s","key":%d,"children":[%s]}', kind, key, table.concat(children, ","))
end

function authoring.row(key, children)
    return group("row", key, children)
end

function authoring.column(key, children)
    return group("column", key, children)
end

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

function authoring.submit(root)
    return '{"op":"submit","root":' .. root .. '}'
end

return authoring
