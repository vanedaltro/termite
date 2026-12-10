// The C++ accessibility helpers (termite::authoring::Accessible, button,
// announce and the query requests, ABI 1.140 and 1.146) name an icon-only
// button and read the tree, the text and the announcements back.
//
//   c++ -std=c++20 -I crates/termite-ffi/include -I bindings/c -I bindings/cpp
//       tests/c/accessibility.cpp -L target/debug -ltermite_ffi -o accessibility-cpp
//
// tests/verify-snapshot-bindings.sh runs it on Linux and macOS.
#include "termite.hpp"
#include "termite_authoring.hpp"

#include <cstdlib>
#include <iostream>
#include <string>

namespace {
void expect(const std::string &reply, const std::string &needle) {
    if (reply.find(needle) == std::string::npos) {
        std::cerr << "accessibility: " << needle << " is missing from " << reply << "\n";
        std::exit(1);
    }
}

void same(const std::string &written, const std::string &expected) {
    if (written != expected) {
        std::cerr << "accessibility: wrote " << written << ", expected " << expected << "\n";
        std::exit(1);
    }
}
}  // namespace

int main() {
    namespace authoring = termite::authoring;
    same(authoring::accessible({}), "{}");
    same(authoring::accessible(authoring::Accessible().with_role("img").with_described_by(4).with_hidden()),
         R"({"role":"img","described_by":4,"hidden":true})");
    // std::nullopt keeps the derived value; an empty string is sent (D-28).
    same(authoring::accessible(authoring::Accessible().with_name("").with_controls(0)), R"({"name":""})");
    same(authoring::announce("Saved"), R"({"op":"announce","text":"Saved","politeness":"polite"})");
    same(authoring::accessibility_tree(), R"({"op":"accessibility_tree"})");
    same(authoring::accessibility_tree(3, false), R"({"op":"accessibility_tree","root":3,"bounds":false})");
    same(authoring::accessibility_text(), R"({"op":"accessibility_text"})");
    same(authoring::reduced_motion(true), R"({"op":"reduced_motion","enabled":true})");
    same(authoring::screen_reader(), R"({"op":"screen_reader"})");

    auto session = termite::Session::headless(20, 2);
    const auto close = authoring::Accessible().with_name("Close").with_description("Closes the dialog");
    session.runtime(authoring::submit(authoring::button(1, "✕", 1, &close)));
    const std::string node = session.runtime(authoring::accessibility_tree(1, false));
    expect(node, R"("description":"Closes the dialog")");
    expect(node, R"("name":"Close","parent":"screen","role":"button")");
    expect(session.runtime(authoring::accessibility_text()), R"(button Close)");
    session.runtime(authoring::accessibility_events());
    session.runtime(authoring::announce("Disk full", true));
    expect(session.runtime(authoring::accessibility_events()),
           R"({"politeness":"assertive","text":"Disk full","time_ms":0})");
    session.runtime(authoring::screen_reader(true));
    expect(session.runtime(authoring::screen_reader_transcript()), R"({"kind":"outline","text":"button Close"})");
    expect(session.runtime(authoring::reduced_motion()), R"({"enabled":true})");
    std::cout << "C++ accessibility helpers: requests, a named icon button, announcements and the transcript verified\n";
    return 0;
}
