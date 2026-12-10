// The C++ session and authoring surface for 1.0 (API-17, API-25, API-27 and
// API-28): named status codes, TERMITE_UNSUPPORTED for a missing feature,
// Session::live() and Session::headless(), the explicit and deprecated bool
// constructor, the noexcept move assignment, handle(), event_loop_features(),
// snapshot_attributed(), row() and column() with braced lists, and the
// accessibility rule that std::nullopt keeps the derived value while an
// empty string is sent.
//
//   c++ -std=c++20 -I crates/termite-ffi/include -I bindings/c -I bindings/cpp
//       tests/c/session.cpp -L target/debug -ltermite_ffi -o session-cpp
//
// tests/verify-snapshot-bindings.sh runs it on Linux and macOS.
#include "termite.hpp"
#include "termite_authoring.hpp"

#include <array>
#include <cstdlib>
#include <iostream>
#include <string>
#include <type_traits>

// A bool no longer converts to a session (`termite::Session s = true;`).
static_assert(!std::is_convertible_v<bool, termite::Session>);
static_assert(std::is_nothrow_move_assignable_v<termite::Session>);
static_assert(std::is_nothrow_move_constructible_v<termite::Session>);
static_assert(termite::status_name(TERMITE_WRONG_THREAD) == "TERMITE_WRONG_THREAD");
static_assert(termite::status_name(TERMITE_QUEUE_FULL) == "TERMITE_QUEUE_FULL");
static_assert(termite::status_name(255).empty());

namespace {
void same(const std::string &actual, const std::string &expected) {
    if (actual != expected) {
        std::cerr << "session: got " << actual << ", expected " << expected << "\n";
        std::exit(1);
    }
}

void expect(bool condition, const char *what) {
    if (!condition) {
        std::cerr << "session: " << what << "\n";
        std::exit(1);
    }
}
}  // namespace

int main() {
    namespace authoring = termite::authoring;
    same(termite::Error(TERMITE_WRONG_THREAD).what(), "Termite error 3 (wrong thread)");
    same(termite::Error(TERMITE_INVALID_UTF8).what(), "Termite error 9 (invalid utf8)");
    same(termite::Error(42).what(), "Termite error 42 (unknown status)");
    same(termite::Error(TERMITE_UNSUPPORTED, "no luck").what(), "Termite error 10 (unsupported): no luck");

    // row and column take a span or a braced list; group is deprecated.
    const std::string a = authoring::label(2, "a"), b = authoring::label(3, "b");
    const std::string expected_row = R"({"kind":"row","key":1,"children":[)" + a + "," + b + "]}";
    same(authoring::row(1, {a, b}), expected_row);
    same(authoring::column(1, {a}), R"({"kind":"column","key":1,"children":[)" + a + "]}");
    same(authoring::column(1, {}), R"({"kind":"column","key":1,"children":[]})");
#if defined(__GNUC__) || defined(__clang__)
#pragma GCC diagnostic push
#pragma GCC diagnostic ignored "-Wdeprecated-declarations"
#endif
    const std::array pair{a, b};
    same(authoring::group(1, false, pair), expected_row);
#if defined(__GNUC__) || defined(__clang__)
#pragma GCC diagnostic pop
#endif
    same(authoring::table_row(10, {{1, "x"}, {2, "y"}}), R"({"key":10,"cells":{"1":"x","2":"y"}})");

    // Absent strings keep the derived value; an empty string is sent; a
    // zero key keeps the derived relationship.
    same(authoring::accessible(authoring::Accessible()), "{}");
    same(authoring::accessible(authoring::Accessible().with_name("").with_labelled_by(0)), R"({"name":""})");
    authoring::Accessible fields;
    fields.description = "Saves";
    same(authoring::accessible(fields), R"({"description":"Saves"})");

    expect((termite::Session::event_loop_features() & TERMITE_LOOP_WAKE) != 0, "event-loop features");
    auto session = termite::Session::headless(8, 1);
    expect(session.handle() != 0, "handle");
    session.runtime(authoring::submit(authoring::label(1, "Hi")));
    session.draw();
    const auto attributed = session.snapshot_attributed();
    expect(!attributed.empty(), "attributed snapshot");
    // A status code reaches the caller as Error::status.
    try {
        session.runtime("{");
        expect(false, "a malformed request was accepted");
    } catch (const termite::Error &error) {
        expect(error.status == TERMITE_INVALID_ARGUMENT, "status of a malformed request");
    }
    // ABI 1.150: the library's detail fills op, detail and what().
    try {
        session.runtime(R"({"op":"submit","root":{"kind":"lable","key":1}})");
        expect(false, "an unknown node kind was accepted");
    } catch (const termite::Error &error) {
        same(error.op, "submit");
        expect(error.detail.find("lable") != std::string::npos, "detail names the bad kind");
        same(error.what(), "Termite error 1 (invalid argument) in submit: " + error.detail);
    }
    try {
        termite::Session::with_options(R"({"version":1,"options":{"backend":"telepathy"}})");
        expect(false, "an unknown backend was accepted");
    } catch (const termite::Error &error) {
        same(error.op, "termite_open_with_options");
        expect(error.detail.find("telepathy") != std::string::npos, "detail of a failed open");
    }
    same(termite::Error(TERMITE_INVALID_VIEW, "draw", "why").what(),
         "Termite error 5 (invalid view) in draw: why");
    // Escapes decode to UTF-8, and a malformed object yields no detail.
    auto parsed = termite::detail::parse_last_error(
        R"({"status":1,"kind":"x","op":"a\"b","message":"é😀\n"})");
    expect(parsed && parsed->op == "a\"b" && parsed->message == "\xc3\xa9\xf0\x9f\x98\x80\n",
           "JSON string escapes");
    expect(!termite::detail::parse_last_error(R"({"op":"unterminated})"), "malformed detail");

    // Move assignment closes the target without throwing and takes over.
    auto other = termite::Session::headless(4, 1);
    const TermiteHandle handle = other.handle();
    session = std::move(other);
    expect(session.handle() == handle && other.handle() == 0, "move assignment");
    session.close();
    expect(session.handle() == 0, "handle after close");
    std::cout << "C++ session: status names, constructors, move, handle, attributed snapshot and helpers verified\n";
    return 0;
}
