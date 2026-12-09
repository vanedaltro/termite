#ifndef TERMITE_AUTHORING_HPP
#define TERMITE_AUTHORING_HPP

#include "termite_authoring.h"
#include <functional>
#include <span>
#include <streambuf>
#include <stdexcept>
#include <string>
#include <utility>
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

/// One captured write for "stdout" or "stderr" as a `write_output` request.
inline std::string write_output(const std::string &stream, const std::string &text) {
    return detail::write([&](auto writer) {
        termite_document_write_output(writer, stream.c_str(), text.c_str());
    });
}

/// ABI 1.141. An `inject_interaction` request with committed text that no
/// single key carries (an emoji, an input-method commit).
inline std::string text_input(const std::string &text) {
    return detail::write([&](auto writer) { termite_document_text_input(writer, text.c_str()); });
}

/// ABI 1.141. An `inject_interaction` request with one input-method
/// composition step: `phase` is "start", "update", "commit" or "cancel" and
/// `caret` a byte offset into `text` (negative for the end of the preedit).
inline std::string compose(const std::string &phase, const std::string &text = "",
                           int64_t caret = -1) {
    return detail::write([&](auto writer) {
        termite_document_compose(writer, phase.c_str(), text.c_str(), caret);
    });
}

/// A stream buffer that turns each flush of an attached std::ostream into one
/// `write_output` request and hands it to `sink`, for example a lambda that
/// calls Session::runtime. Text is buffered until the stream flushes.
class OutputBuffer : public std::streambuf {
public:
    OutputBuffer(std::string stream, std::function<void(const std::string &)> sink)
        : stream_(std::move(stream)), sink_(std::move(sink)) {}
    ~OutputBuffer() override { try { sync(); } catch (...) {} }

protected:
    int_type overflow(int_type ch) override {
        if (!traits_type::eq_int_type(ch, traits_type::eof()))
            pending_.push_back(traits_type::to_char_type(ch));
        return traits_type::not_eof(ch);
    }

    std::streamsize xsputn(const char *data, std::streamsize count) override {
        pending_.append(data, static_cast<size_t>(count));
        return count;
    }

    int sync() override {
        if (pending_.empty()) return 0;
        std::string text;
        text.swap(pending_);
        sink_(write_output(stream_, text));
        return 0;
    }

private:
    std::string stream_;
    std::function<void(const std::string &)> sink_;
    std::string pending_;
};

}
#endif
