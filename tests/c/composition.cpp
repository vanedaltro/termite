// The C++ composition helpers (termite::authoring::compose and text_input,
// ABI 1.141) drive a field's preedit through Session::runtime.
//
//   c++ -std=c++20 -I crates/termite-ffi/include -I bindings/c -I bindings/cpp
//       tests/c/composition.cpp -L target/debug -ltermite_ffi -o composition-cpp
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
        std::cerr << "composition: " << needle << " is missing from " << reply << "\n";
        std::exit(1);
    }
}
}  // namespace

int main() {
    namespace authoring = termite::authoring;
    auto session = termite::Session::headless(12, 2);
    session.runtime(R"({"op":"submit","root":{"kind":"editor","key":1,"mode":"field","value":"a"}})");
    session.runtime(R"({"op":"focus","key":1})");
    const auto route = [&](const std::string &request) {
        expect(session.runtime(request), R"("accepted":true)");
        session.runtime(R"({"op":"poll_interaction","timeout_ms":0})");
    };
    if (authoring::compose("update", "に", 3) !=
        R"({"op":"inject_interaction","input":{"kind":"compose","phase":"update","text":"に","caret":3}})")
        return 1;
    route(authoring::compose("start"));
    route(authoring::compose("update", "に"));
    expect(session.runtime(R"({"op":"widget_state","key":1})"), R"("preedit":{"caret":3,"text":"に"})");
    expect(session.runtime(R"({"op":"frame_state"})"), R"("caret":{"column":3,"row":0,"width":1})");
    route(authoring::compose("commit", "二"));
    route(authoring::text_input("\U0001f44d"));
    const std::string state = session.runtime(R"({"op":"widget_state","key":1})");
    expect(state, R"("value":"a二👍")");
    if (state.find("preedit") != std::string::npos) return 1;
    std::cout << "C++ composition helpers: compose, preedit, frame caret and text verified\n";
    return 0;
}
