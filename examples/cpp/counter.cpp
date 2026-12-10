#include "termite.hpp"

#include <array>
#include <iomanip>
#include <iostream>
#include <limits>
#include <string_view>

using namespace std::chrono_literals;

static TermiteNode node(uint32_t kind, uint64_t key, uint32_t parent,
                        std::string_view text = {}, uint64_t action = 0) {
    return {key, action, reinterpret_cast<const uint8_t *>(text.data()),
            static_cast<uint32_t>(text.size()), parent, kind, 0, {}};
}

static void submit(termite::Session &session, int64_t count) {
    auto label = "Count: " + std::to_string(count);
    std::array nodes{
        node(TERMITE_COLUMN, 1, UINT32_MAX), node(TERMITE_LABEL, 2, 0, label),
        node(TERMITE_ROW, 3, 0), node(TERMITE_BUTTON, 4, 2, "[-]", 1),
        node(TERMITE_BUTTON, 5, 2, "[+]", 2),
    };
    session.submit(nodes);
}

int main(int argc, char **argv) try {
    const bool headless = argc == 2 && std::string_view(argv[1]) == "--headless";
    auto session = headless ? termite::Session::headless(16, 3) : termite::Session::live();
    auto draw = [&] {
        session.draw();
        if (headless) {
            for (auto byte : session.snapshot())
                std::cout << std::hex << std::setw(2) << std::setfill('0') << unsigned(byte);
            std::cout << '\n';
        }
    };
    constexpr std::array replay{TERMITE_TAB, TERMITE_ENTER, TERMITE_RESIZE,
                                TERMITE_BACK_TAB, TERMITE_ENTER, TERMITE_BACK_TAB,
                                TERMITE_ESCAPE};
    int64_t count = 0;
    size_t next = 0;
    submit(session, count);
    draw();
    while (true) {
        if (headless) session.inject(replay.at(next++), 12, 3);
        auto event = session.poll(headless ? 0ms : 250ms);
        if (headless) std::cout << std::dec << "event " << event.kind << " " << event.action << '\n';
        if (event.kind == TERMITE_QUIT) break;
        if (event.kind == TERMITE_IDLE) continue;
        if (event.kind == TERMITE_ACTION) {
            if (event.action == 1 && count > std::numeric_limits<int64_t>::min()) --count;
            if (event.action == 2 && count < std::numeric_limits<int64_t>::max()) ++count;
            submit(session, count);
        }
        draw();
    }
    session.close();
    return 0;
} catch (const std::exception &error) {
    std::cerr << error.what() << '\n';
    return 1;
}
