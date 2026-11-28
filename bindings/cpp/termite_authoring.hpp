#ifndef TERMITE_AUTHORING_HPP
#define TERMITE_AUTHORING_HPP

#include "termite_authoring.h"
#include <span>
#include <stdexcept>
#include <string>
#include <vector>

namespace termite::authoring {

namespace detail {
template<class Compose>
std::string write(Compose compose) {
    TermiteDocument measurement{nullptr, 0, 0};
    compose(&measurement);
    if (measurement.length == SIZE_MAX) throw std::length_error("Termite document");
    std::string result(measurement.length + 1, '\0');
    TermiteDocument document{result.data(), result.size(), 0};
    compose(&document);
    if (!termite_document_finish(&document)) throw std::length_error("Termite document");
    result.resize(document.length);
    return result;
}
}

inline std::string label(uint64_t key, const std::string &text,
                         const TermiteStyle *style = nullptr) {
    return detail::write([&](auto writer) { termite_document_label(writer, key, text.c_str(), style); });
}

inline std::string group(uint64_t key, bool vertical, std::span<const std::string> nodes) {
    std::vector<const char *> children;
    for (const auto &node : nodes) children.push_back(node.c_str());
    return detail::write([&](auto writer) {
        termite_document_group(writer, key, vertical, children.data(), children.size());
    });
}

inline std::string table_row(uint64_t key, std::span<const TermiteTableCell> cells) {
    return detail::write([&](auto writer) {
        termite_document_table_row(writer, key, cells.data(), cells.size());
    });
}

inline std::string submit(const std::string &root) {
    return detail::write([&](auto writer) { termite_document_submit(writer, root.c_str()); });
}

}
#endif
