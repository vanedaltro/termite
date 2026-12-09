// Icon-only buttons named for screen readers (ABI 1.140 and 1.146).
//
// The buttons draw "▶" and "★"; their accessible names say what they do.
// Run it in a terminal and press Enter on a button to hear an announcement,
// or opt in to the screen-reader transcript with TERMITE_SCREEN_READER=1.
// --headless prints the accessibility replies the consumer checks compare.
#include "termite.hpp"
#include "termite_authoring.hpp"

#include <array>
#include <iostream>
#include <string_view>

namespace {
void mount(termite::Session &session) {
    using namespace termite::authoring;
    const auto play = Accessible().with_name("Play").with_description("Starts the current track");
    const auto favourite = Accessible().with_name("Add to favourites");
    const std::array children{
        button(2, "▶", 1, &play), button(3, "★", 2, &favourite),
        R"({"kind":"label","key":4,"text":"Ready","accessible":)" + accessible(Accessible().with_live("polite")) + "}"};
    session.runtime(R"({"op":"set_title","title":"Player"})");
    session.runtime(submit(group(1, true, children)));
}

void headless(termite::Session &session) {
    namespace authoring = termite::authoring;
    mount(session);
    std::cout << session.runtime(authoring::accessibility_text()) << '\n'
              << session.runtime(authoring::accessibility_tree(3, false)) << '\n'
              << session.runtime(authoring::accessibility_events()) << '\n';
    session.runtime(R"({"op":"inject_interaction","input":{"kind":"key","key":"tab","phase":"press"}})");
    session.runtime(R"({"op":"poll_interaction","timeout_ms":0})");
    std::cout << session.runtime(authoring::announce("Added to favourites")) << '\n'
              << session.runtime(authoring::accessibility_events()) << '\n'
              << session.runtime(authoring::reduced_motion()) << '\n'
              << session.runtime(authoring::screen_reader(true)) << '\n'
              << session.runtime(authoring::screen_reader_transcript()) << '\n';
}

void live(termite::Session &session) {
    mount(session);
    for (;;) {
        session.draw();
        const auto event = session.poll(std::chrono::milliseconds(250));
        if (event.kind == TERMITE_QUIT) return;
        if (event.kind == TERMITE_ACTION)
            session.runtime(termite::authoring::announce(event.action == 1 ? "Playing" : "Added to favourites"));
    }
}
}  // namespace

int main(int argc, char **argv) try {
    const bool scripted = argc > 1 && std::string_view(argv[1]) == "--headless";
    // The environment (TERMITE_SCREEN_READER, TERMITE_ACCESSIBILITY) is read
    // only because the options ask for it.
    auto session = scripted ? termite::Session(true, 40, 6)
                            : termite::Session::with_options(
                                  R"({"version":1,"options":{"backend":"crossterm","viewport":{"kind":"fullscreen"},)"
                                  R"("accessibility":{"environment":true}}})");
    if (scripted)
        headless(session);
    else
        live(session);
    session.close();
    return std::cout ? 0 : 1;
} catch (const std::exception &error) {
    std::cerr << error.what() << '\n';
    return 1;
}
