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
class Error : public std::runtime_error {
public:
    explicit Error(TermiteStatus value)
        : std::runtime_error("Termite error " + std::to_string(value)), status(value) {}
    TermiteStatus status;
};

// ABI 1.NEXT. A thread-safe handle that wakes a session and posts messages
// to it from any thread. Obtain it with Session::waker() on the owner thread.
class Waker {
public:
    void wake() const { check(termite_wake(id_)); }
    void post(uint64_t tag) const { check(termite_post(id_, tag, nullptr, 0)); }
    void post(uint64_t tag, std::string_view payload) const {
        check(termite_post(id_, tag, reinterpret_cast<const uint8_t *>(payload.data()),
                           payload.size()));
    }
    TermiteWaker id() const { return id_; }

private:
    friend class Session;
    explicit Waker(TermiteWaker id) : id_(id) {}
    TermiteWaker id_;
    static void check(TermiteStatus status) {
        if (status != TERMITE_OK) throw Error(status);
    }
};

class Session {
public:
    Session(bool headless, uint16_t columns = 0, uint16_t rows = 0) {
        if (termite_abi_version() >> 16 != 1) throw Error(TERMITE_INVALID_ARGUMENT);
        check(termite_open(headless, columns, rows, &handle_));
    }
    static Session with_options(std::string_view document) {
        return Session(OptionsTag{}, document);
    }
    ~Session() { if (handle_) termite_close(handle_); }
    Session(const Session &) = delete;
    Session &operator=(const Session &) = delete;
    Session(Session &&other) noexcept : handle_(std::exchange(other.handle_, 0)) {}
    Session &operator=(Session &&other) {
        if (this != &other) {
            close();
            handle_ = std::exchange(other.handle_, 0);
        }
        return *this;
    }

    void close() {
        if (!handle_) return;
        TermiteStatus status = termite_close(handle_);
        if (status != TERMITE_WRONG_THREAD) handle_ = 0;
        check(status);
    }

    void submit(std::span<const TermiteNode> nodes) {
        if (nodes.size() > UINT32_MAX) throw Error(TERMITE_INVALID_ARGUMENT);
        check(termite_submit(handle_, nodes.data(), static_cast<uint32_t>(nodes.size())));
    }

    void inject(uint32_t kind, uint16_t columns = 0, uint16_t rows = 0) {
        check(termite_inject(handle_, kind, columns, rows));
    }

    TermiteEvent poll(std::chrono::milliseconds timeout) {
        if (timeout.count() < 0 || timeout.count() > UINT32_MAX)
            throw Error(TERMITE_INVALID_ARGUMENT);
        TermiteEvent event{};
        check(termite_poll(handle_, static_cast<uint32_t>(timeout.count()), &event));
        return event;
    }

    void draw() { check(termite_draw(handle_)); }

    std::vector<uint8_t> snapshot() {
        size_t size = 0;
        check(termite_snapshot(handle_, nullptr, 0, &size));
        std::vector<uint8_t> bytes(size);
        check(termite_snapshot(handle_, bytes.data(), bytes.size(), &size));
        return bytes;
    }

    static uint64_t capabilities() { return termite_capabilities(); }
    static uint32_t abi_version() { return termite_abi_version(); }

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

    // ABI 1.NEXT. Owner thread: enable wakeups and return a thread-safe waker.
    Waker waker() {
        TermiteWaker id = 0;
        check(termite_waker(handle_, &id));
        return Waker(id);
    }

    // ABI 1.NEXT. Owner thread: the OS readiness handle (fd or HANDLE).
    intptr_t wait_handle() {
        intptr_t handle = -1;
        check(termite_wait_handle(handle_, &handle));
        return handle;
    }

    // ABI 1.NEXT. Owner thread: time until the session needs servicing.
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
