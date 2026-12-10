// Register a separately built grammar module and replay runtime requests.
// The line protocol matches syntax_grammar.c.
#include "termite.hpp"

#include <dlfcn.h>

#include <cstring>
#include <iostream>
#include <string>

int main(int argc, char **argv) try {
    if (argc != 3) return 1;
    // The module stays loaded until the session closes.
    void *module = dlopen(argv[1], RTLD_NOW | RTLD_LOCAL);
    void *symbol = module ? dlsym(module, argv[2]) : nullptr;
    if (!symbol) {
        std::cerr << dlerror() << '\n';
        return 1;
    }
    TermiteSyntaxLanguage language;
    std::memcpy(&language, &symbol, sizeof language);
    {
        auto session = termite::Session::headless(20, 2);
        for (std::string line; std::getline(std::cin, line);) {
            try {
                if (line.rfind("register ", 0) == 0) {
                    session.register_syntax_grammar(std::string_view(line).substr(9), language);
                    std::cout << "{\"status\":0}\n";
                } else {
                    std::cout << session.runtime(line) << '\n';
                }
            } catch (const termite::Error &error) {
                std::cout << "{\"status\":" << static_cast<int>(error.status) << "}\n";
            }
        }
        session.close();
    }
    dlclose(module);
    return std::cin.bad() || !std::cout ? 1 : 0;
} catch (const std::exception &error) {
    std::cerr << error.what() << '\n';
    return 1;
}
