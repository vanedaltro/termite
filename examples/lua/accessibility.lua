-- Icon-only buttons named for screen readers (ABI 1.140 and 1.146).
--
-- The buttons draw "▶" and "★"; their accessible names say what they do.
-- Run it in a terminal and press Enter on a button to hear an announcement,
-- or opt in to the screen-reader transcript with TERMITE_SCREEN_READER=1.
-- --headless prints the accessibility replies the consumer checks compare.
local termite = require("termite")
local authoring = require("termite_authoring")
local headless = arg[1] == "--headless"
-- The environment (TERMITE_SCREEN_READER, TERMITE_ACCESSIBILITY) is read
-- only because the options ask for it.
local session <close> = headless and termite.open(true, 40, 6) or termite.open_options(
    '{"version":1,"options":{"backend":"crossterm","viewport":{"kind":"fullscreen"},'
    .. '"accessibility":{"environment":true}}}')

session:runtime('{"op":"set_title","title":"Player"}')
session:runtime(authoring.submit(authoring.column(1, {
    authoring.button(2, "▶", 1, {name = "Play", description = "Starts the current track"}),
    authoring.button(3, "★", 2, {name = "Add to favourites"}),
    '{"kind":"label","key":4,"text":"Ready","accessible":' .. authoring.accessible({live = "polite"}) .. '}',
})))

if headless then
    print(session:runtime(authoring.accessibility_text()))
    print(session:runtime(authoring.accessibility_tree(3, false)))
    print(session:runtime(authoring.accessibility_events()))
    session:runtime('{"op":"inject_interaction","input":{"kind":"key","key":"tab","phase":"press"}}')
    session:runtime('{"op":"poll_interaction","timeout_ms":0}')
    print(session:runtime(authoring.announce("Added to favourites")))
    print(session:runtime(authoring.accessibility_events()))
    print(session:runtime(authoring.reduced_motion()))
    print(session:runtime(authoring.screen_reader(true)))
    print(session:runtime(authoring.screen_reader_transcript()))
    return
end

while true do
    session:draw()
    local event, action = session:poll(250)
    if event == termite.QUIT then break end
    if event == termite.ACTION then
        session:runtime(authoring.announce(action == 1 and "Playing" or "Added to favourites"))
    end
end
