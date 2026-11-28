#include "termite.hpp"
#include "termite_authoring.hpp"

#include <array>
#include <iostream>

static void compose(termite::Session &session) {
    using namespace termite::authoring;
    const TermiteStyle style{2, 0, 1};
    const std::array labels{label(3, "TUI \"界\"", &style)};
    const std::array values{TermiteTableCell{1, "a\\b"}};
    const auto table = R"({"kind":"table","key":4,"columns":[{"key":1,"header":"Value","width":8}],"rows":[)"
        + table_row(10, values) + R"(],"options":{"height":2}})";
    const std::array children{group(2, false, labels), table};
    session.runtime(submit(group(1, true, children)));
}

int main(int argc, char **argv) try {
    bool composing = argc > 1 && std::string_view(argv[1]) == "--compose";
    auto session = argc > 1 && !composing ? termite::Session::with_options(argv[1])
                                          : termite::Session(true, 18, 6);
    if (composing) compose(session);
    for (std::string command; std::getline(std::cin, command);)
        std::cout << session.runtime(command) << '\n';
    session.close();
    return std::cin.bad() || !std::cout ? 1 : 0;
} catch (const std::exception &error) {
    std::cerr << error.what() << '\n';
    return 1;
}
