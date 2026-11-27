#ifndef TERMITE_HPP
#define TERMITE_HPP
#include "termite.h"

#include <chrono>
#include <span>
#include <stdexcept>
#include <string>
#include <utility>
#include <vector>

namespace termite {
class Error : public std::runtime_error {
public:
    explicit Error(TermiteStatus value)
        : std::runtime_error("Termite error " + std::to_string(value)), status(value) {}
    TermiteStatus status;
};

class Session {
public:
    Session(bool headless, uint16_t columns = 0, uint16_t rows = 0) {
        if (termite_abi_version() >> 16 != 1) throw Error(TERMITE_INVALID_ARGUMENT);
        check(termite_open(headless, columns, rows, &handle_));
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

private:
    TermiteHandle handle_ = 0;

    static void check(TermiteStatus status) {
        if (status != TERMITE_OK) throw Error(status);
    }
};
}
#endif
