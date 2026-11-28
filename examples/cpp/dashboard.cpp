#include "termite.hpp"

#include <iostream>

int main(int argc, char **argv) try {
    auto session = argc > 1 ? termite::Session::with_options(argv[1])
                            : termite::Session(true, 18, 6);
    for (std::string command; std::getline(std::cin, command);)
        std::cout << session.runtime(command) << '\n';
    session.close();
    return std::cin.bad() || !std::cout ? 1 : 0;
} catch (const std::exception &error) {
    std::cerr << error.what() << '\n';
    return 1;
}
