#ifndef TERMITE_HPP
#define TERMITE_HPP
#include "termite.h"

#include <chrono>
#include <optional>
#include <span>
#include <stdexcept>
#include <string>
#include <string_view>
#include <utility>
#include <vector>

namespace termite {
// The name of a TermiteStatus code, such as "TERMITE_WRONG_THREAD", or an
// empty view for a code this header does not know. A code added in ABI 1.N
// is returned only by functions and operations added in 1.N or later; treat
// any unknown nonzero code as a failure.
constexpr std::string_view status_name(TermiteStatus status) noexcept {
    switch (status) {
    case TERMITE_OK: return "TERMITE_OK";
    case TERMITE_INVALID_ARGUMENT: return "TERMITE_INVALID_ARGUMENT";
    case TERMITE_INVALID_HANDLE: return "TERMITE_INVALID_HANDLE";
    case TERMITE_WRONG_THREAD: return "TERMITE_WRONG_THREAD";
    case TERMITE_BUFFER_TOO_SMALL: return "TERMITE_BUFFER_TOO_SMALL";
    case TERMITE_INVALID_VIEW: return "TERMITE_INVALID_VIEW";
    case TERMITE_TERMINAL_ERROR: return "TERMITE_TERMINAL_ERROR";
    case TERMITE_PANIC: return "TERMITE_PANIC";
    case TERMITE_CLOSED: return "TERMITE_CLOSED";
    case TERMITE_INVALID_UTF8: return "TERMITE_INVALID_UTF8";
    case TERMITE_UNSUPPORTED: return "TERMITE_UNSUPPORTED";
    case TERMITE_QUEUE_FULL: return "TERMITE_QUEUE_FULL";
    default: return {};
    }
}

namespace detail {
inline std::string error_text(TermiteStatus status, std::string_view detail) {
    std::string text = "Termite error " + std::to_string(status) + " (";
    std::string_view name = status_name(status);
    if (name.empty()) {
        text += "unknown status";
    } else {
        for (char c : name.substr(8))
            text += c == '_' ? ' ' : c >= 'A' && c <= 'Z' ? static_cast<char>(c - 'A' + 'a') : c;
    }
    text += ')';
    if (!detail.empty()) text.append(": ").append(detail);
    return text;
}
}

// The exception every wrapper call throws when the C ABI reports a status
// other than TERMITE_OK. what() reads "Termite error 3 (wrong thread)",
// followed by a detail when there is one; the text is not part of the
// contract, so compare status instead.
class Error : public std::runtime_error {
public:
    // An error for a TermiteStatus code; what() names the code.
    explicit Error(TermiteStatus value)
        : std::runtime_error(detail::error_text(value, {})), status(value) {}
    // An error for a TermiteStatus code with a detail, such as which
    // feature the library lacks.
    Error(TermiteStatus value, std::string_view message)
        : std::runtime_error(detail::error_text(value, message)), status(value) {}
    // The status code, such as TERMITE_WRONG_THREAD. A missing feature and
    // an ABI major mismatch are TERMITE_UNSUPPORTED.
    TermiteStatus status;
};

// ABI 1.136. A thread-safe handle that wakes a session and posts messages
// to it from any thread. Obtain it with Session::waker() on the owner thread.
class Waker {
public:
    // Interrupt a blocking poll on the owner thread (termite_wake).
    void wake() const { check(termite_wake(id_)); }
    // Queue a tagged message, with or without a UTF-8 payload, for the owner
    // to read with the poll_posted document operation (termite_post).
    void post(uint64_t tag) const { check(termite_post(id_, tag, nullptr, 0)); }
    void post(uint64_t tag, std::string_view payload) const {
        check(termite_post(id_, tag, reinterpret_cast<const uint8_t *>(payload.data()),
                           payload.size()));
    }
    // The waker id, for code that calls the C ABI directly.
    TermiteWaker id() const { return id_; }

private:
    friend class Session;
    explicit Waker(TermiteWaker id) : id_(id) {}
    TermiteWaker id_;
    static void check(TermiteStatus status) {
        if (status != TERMITE_OK) throw Error(status);
    }
};

// An open session that closes itself when destroyed. It is movable but not
// copyable, belongs to the thread that opened it, and throws Error for any
// status other than TERMITE_OK.
class Session {
public:
    // Open a live terminal session (termite_open). Throws
    // Error(TERMITE_UNSUPPORTED) when the library's ABI major version is not
    // the header's TERMITE_ABI_MAJOR.
    static Session live() { return Session(OpenTag{}, false, 0, 0); }
    // Open a headless session of columns by rows (termite_open), for tests
    // and replays. Throws like live().
    static Session headless(uint16_t columns, uint16_t rows) {
        return Session(OpenTag{}, true, columns, rows);
    }
    // Deprecated since 0.6: use Session::live() or Session::headless(columns,
    // rows). Removed in 0.7.
    [[deprecated("use termite::Session::live() or termite::Session::headless(columns, rows)")]]
    explicit Session(bool headless_session, uint16_t columns = 0, uint16_t rows = 0)
        : Session(OpenTag{}, headless_session, columns, rows) {}
    // Open with a transport options document (termite_open_with_options).
    // Throws Error(TERMITE_UNSUPPORTED) when the library lacks the feature.
    static Session with_options(std::string_view document) {
        return Session(OptionsTag{}, document);
    }
    // Closes the session, ignoring errors; call close() to see them.
    ~Session() { if (handle_) termite_close(handle_); }
    Session(const Session &) = delete;
    Session &operator=(const Session &) = delete;
    Session(Session &&other) noexcept : handle_(std::exchange(other.handle_, 0)) {}
    // Close this session the way the destructor does (ignoring errors; call
    // close() first to see them), then take over other's.
    Session &operator=(Session &&other) noexcept {
        if (this != &other) {
            if (handle_) termite_close(handle_);
            handle_ = std::exchange(other.handle_, 0);
        }
        return *this;
    }

    // The session handle, for code that calls the C ABI directly. It stays
    // owned by this object; 0 after close().
    TermiteHandle handle() const noexcept { return handle_; }

    // Close now (termite_close). After TERMITE_WRONG_THREAD the session stays
    // open so the owner thread can close it.
    void close() {
        if (!handle_) return;
        TermiteStatus status = termite_close(handle_);
        if (status != TERMITE_WRONG_THREAD) handle_ = 0;
        check(status);
    }

    // Replace the view with a node tree (termite_submit).
    // Legacy (ABI 1.0), frozen but supported: prefer runtime() with submit.
    void submit(std::span<const TermiteNode> nodes) {
        if (nodes.size() > UINT32_MAX) throw Error(TERMITE_INVALID_ARGUMENT);
        check(termite_submit(handle_, nodes.data(), static_cast<uint32_t>(nodes.size())));
    }

    // Handle one input as if the terminal had sent it (termite_inject).
    // Legacy (ABI 1.0), frozen but supported: prefer inject_interaction.
    void inject(uint32_t kind, uint16_t columns = 0, uint16_t rows = 0) {
        check(termite_inject(handle_, kind, columns, rows));
    }

    // Wait up to timeout for the next input and handle it (termite_poll).
    // Legacy (ABI 1.0), frozen but supported: prefer poll_interaction with
    // pointer_boundaries.
    TermiteEvent poll(std::chrono::milliseconds timeout) {
        if (timeout.count() < 0 || timeout.count() > UINT32_MAX)
            throw Error(TERMITE_INVALID_ARGUMENT);
        TermiteEvent event{};
        check(termite_poll(handle_, static_cast<uint32_t>(timeout.count()), &event));
        return event;
    }

    // Paint the current tree (termite_draw).
    void draw() { check(termite_draw(handle_)); }

    // The bytes of the last draw in the termite_snapshot encoding.
    // Legacy (ABI 1.0), frozen but supported: prefer the attributed
    // snapshot or snapshot_text.
    std::vector<uint8_t> snapshot() {
        size_t size = 0;
        check(termite_snapshot(handle_, nullptr, 0, &size));
        std::vector<uint8_t> bytes(size);
        check(termite_snapshot(handle_, bytes.data(), bytes.size(), &size));
        return bytes;
    }

    // ABI 1.56. The bytes of the last draw with text attributes
    // (termite_snapshot_attributed; the format is in
    // docs/transport-protocol.md). Throws Error(TERMITE_UNSUPPORTED) when the
    // library lacks the feature.
    std::vector<uint8_t> snapshot_attributed() {
        if ((capabilities() & TERMITE_CAP_ATTRIBUTED_SNAPSHOT) == 0)
            throw Error(TERMITE_UNSUPPORTED, "Termite library lacks attributed snapshots");
        size_t size = 0;
        check(termite_snapshot_attributed(handle_, nullptr, 0, &size));
        std::vector<uint8_t> bytes(size);
        check(termite_snapshot_attributed(handle_, bytes.data(), bytes.size(), &size));
        return bytes;
    }

    // The library's TERMITE_CAP_* bits (termite_capabilities).
    static uint64_t capabilities() { return termite_capabilities(); }
    // The library's ABI version: major in the high 16 bits, minor in the low.
    static uint32_t abi_version() { return termite_abi_version(); }
    // ABI 1.136. The event-loop calls the library supports, as TERMITE_LOOP_*
    // bits (termite_event_loop_features). Safe on any thread.
    static uint64_t event_loop_features() { return termite_event_loop_features(); }

    // Run one document request and return its JSON reply (termite_runtime).
    std::string runtime(std::string_view request) {
        if ((capabilities() & TERMITE_CAP_DASHBOARD_DOCUMENT) == 0)
            throw Error(TERMITE_UNSUPPORTED, "Termite library lacks dashboard document support");
        check(termite_runtime(handle_,
                              reinterpret_cast<const uint8_t *>(request.data()), request.size()));
        size_t size = 0;
        check(termite_runtime_reply(handle_, nullptr, 0, &size));
        std::string result(size, '\0');
        check(termite_runtime_reply(handle_, reinterpret_cast<uint8_t *>(result.data()),
                                    result.size(), &size));
        return result;
    }

    // ABI 1.136. Owner thread: enable wakeups and return a thread-safe waker.
    Waker waker() {
        TermiteWaker id = 0;
        check(termite_waker(handle_, &id));
        return Waker(id);
    }

    // ABI 1.136. Owner thread: the OS readiness handle (fd or HANDLE).
    intptr_t wait_handle() {
        intptr_t handle = -1;
        check(termite_wait_handle(handle_, &handle));
        return handle;
    }

    // ABI 1.136. Owner thread: time until the session needs servicing.
    std::optional<std::chrono::milliseconds> next_deadline() {
        int64_t milliseconds = -1;
        check(termite_next_deadline_ms(handle_, &milliseconds));
        if (milliseconds < 0) return std::nullopt;
        return std::chrono::milliseconds(milliseconds);
    }

    // Register a trusted generated grammar. Keep its module loaded until the
    // grammar is removed or the session closes.
    void register_syntax_grammar(std::string_view name, TermiteSyntaxLanguage language) {
        check(termite_register_syntax_grammar(
            handle_, reinterpret_cast<const uint8_t *>(name.data()), name.size(), language));
    }

private:
    struct OpenTag {};
    struct OptionsTag {};
    Session(OpenTag, bool headless_session, uint16_t columns, uint16_t rows) {
        check_abi();
        check(termite_open(headless_session, columns, rows, &handle_));
    }
    Session(OptionsTag, std::string_view document) {
        check_abi();
        if ((capabilities() & TERMITE_CAP_TRANSPORT_OPTIONS) == 0)
            throw Error(TERMITE_UNSUPPORTED, "Termite library lacks transport options");
        check(termite_open_with_options(reinterpret_cast<const uint8_t *>(document.data()),
                                        document.size(), &handle_));
    }
    static void check_abi() {
        if (termite_abi_version() >> 16 != TERMITE_ABI_MAJOR)
            throw Error(TERMITE_UNSUPPORTED, "Termite ABI major version must be " +
                                                 std::to_string(TERMITE_ABI_MAJOR));
    }

    TermiteHandle handle_ = 0;

    static void check(TermiteStatus status) {
        if (status != TERMITE_OK) throw Error(status);
    }
};
}
#endif
