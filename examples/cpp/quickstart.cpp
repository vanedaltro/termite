#include "termite.hpp"

#include <array>
#include <iostream>
#include <string>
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

int main() try {
    auto session = termite::Session::live();
    int64_t count = 0;
    submit(session, count);
    while (true) {
        session.draw();
        auto event = session.poll(250ms);
        if (event.kind == TERMITE_QUIT) break;
        if (event.kind == TERMITE_ACTION) {
            count += event.action == 2 ? 1 : -1;
            submit(session, count);
        }
    }
    session.close();
    return 0;
} catch (const termite::Error &error) {
    std::cerr << error.what() << '\n';
    return 1;
}
