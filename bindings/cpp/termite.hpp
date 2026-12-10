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
// The exception every wrapper call throws when the C ABI reports a status
// other than TERMITE_OK.
class Error : public std::runtime_error {
public:
    // An error for a TermiteStatus code; what() names the code.
    explicit Error(TermiteStatus value)
        : std::runtime_error("Termite error " + std::to_string(value)), status(value) {}
    // The status code, such as TERMITE_WRONG_THREAD.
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
    // Open a live terminal session, or a headless one of columns by rows.
    // Throws Error when the library's ABI major version is not 1.
    Session(bool headless, uint16_t columns = 0, uint16_t rows = 0) {
        if (termite_abi_version() >> 16 != 1) throw Error(TERMITE_INVALID_ARGUMENT);
        check(termite_open(headless, columns, rows, &handle_));
    }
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
    // Close this session, then take over other's.
    Session &operator=(Session &&other) {
        if (this != &other) {
            close();
            handle_ = std::exchange(other.handle_, 0);
        }
        return *this;
    }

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

    // The library's TERMITE_CAP_* bits (termite_capabilities).
    static uint64_t capabilities() { return termite_capabilities(); }
    // The library's ABI version: major in the high 16 bits, minor in the low.
    static uint32_t abi_version() { return termite_abi_version(); }

    // Run one document request and return its JSON reply (termite_runtime).
    std::string runtime(std::string_view request) {
        if ((capabilities() & TERMITE_CAP_DASHBOARD_DOCUMENT) == 0)
            throw Error(TERMITE_INVALID_ARGUMENT);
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
    struct OptionsTag {};
    Session(OptionsTag, std::string_view document) {
        if (termite_abi_version() >> 16 != 1 ||
            (capabilities() & TERMITE_CAP_TRANSPORT_OPTIONS) == 0)
            throw Error(TERMITE_UNSUPPORTED);
        check(termite_open_with_options(reinterpret_cast<const uint8_t *>(document.data()),
                                        document.size(), &handle_));
    }

    TermiteHandle handle_ = 0;

    static void check(TermiteStatus status) {
        if (status != TERMITE_OK) throw Error(status);
    }
};
}
#endif
