#ifndef TERMITE_AUTHORING_HPP
#define TERMITE_AUTHORING_HPP

#include "termite_authoring.h"
#include <functional>
#include <initializer_list>
#include <optional>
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

/// A label node document, styled when `style` is not null.
inline std::string label(uint64_t key, const std::string &text,
                         const TermiteStyle *style = nullptr) {
    return detail::write([&](auto writer) { termite_document_label(writer, key, text.c_str(), style); });
}

namespace detail {
inline std::string container(uint64_t key, bool vertical, std::span<const std::string> nodes) {
    std::vector<const char *> children;
    children.reserve(nodes.size());
    for (const auto &node : nodes) children.push_back(node.c_str());
    return write([&](auto writer) {
        if (vertical)
            termite_document_column(writer, key, children.data(), children.size());
        else
            termite_document_row(writer, key, children.data(), children.size());
    });
}
}

/// A row node document holding finished node documents, laid out side by side.
inline std::string row(uint64_t key, std::span<const std::string> nodes) {
    return detail::container(key, false, nodes);
}
/// A row from a braced list: `row(1, {label(2, "a"), label(3, "b")})`.
inline std::string row(uint64_t key, std::initializer_list<std::string> nodes) {
    return detail::container(key, false, std::span(nodes.begin(), nodes.size()));
}

/// A column node document holding finished node documents, stacked top to bottom.
inline std::string column(uint64_t key, std::span<const std::string> nodes) {
    return detail::container(key, true, nodes);
}
/// A column from a braced list: `column(1, {label(2, "a"), label(3, "b")})`.
inline std::string column(uint64_t key, std::initializer_list<std::string> nodes) {
    return detail::container(key, true, std::span(nodes.begin(), nodes.size()));
}

/// Deprecated since 0.6: use column() when `vertical` is true and row()
/// otherwise. Removed in 0.7.
[[deprecated("use termite::authoring::row or termite::authoring::column")]]
inline std::string group(uint64_t key, bool vertical, std::span<const std::string> nodes) {
    return detail::container(key, vertical, nodes);
}

/// A table row document whose cells are keyed by column.
inline std::string table_row(uint64_t key, std::span<const TermiteTableCell> cells) {
    return detail::write([&](auto writer) {
        termite_document_table_row(writer, key, cells.data(), cells.size());
    });
}
/// A table row from a braced list: `table_row(10, {{1, "a"}, {2, "b"}})`.
inline std::string table_row(uint64_t key, std::initializer_list<TermiteTableCell> cells) {
    return table_row(key, std::span(cells.begin(), cells.size()));
}

/// A `submit` request for a finished root node document.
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

/// ABI 1.140. How assistive technology sees a node, on top of the built-in
/// mapping. An absent string (`std::nullopt`) keeps the derived value, and
/// a present one is sent as it is, even when empty; a zero key keeps the
/// derived relationship. `role` is a WAI-ARIA 1.2 role name such as "img";
/// `live` is "off", "polite" or "assertive"; the relationships name other
/// mounted nodes by key. The chainable setters build one in an expression:
/// `Accessible().with_name("Play").with_description("Starts the track")`.
struct Accessible {
    std::optional<std::string> name;
    std::optional<std::string> description;
    std::optional<std::string> role;
    std::optional<std::string> live;
    std::optional<std::string> value_text;
    std::optional<std::string> role_description;
    uint64_t labelled_by = 0;
    uint64_t described_by = 0;
    uint64_t controls = 0;
    bool hidden = false;

    /// Set `name` and return this object, for chaining.
    Accessible &with_name(std::string value) { name = std::move(value); return *this; }
    /// Set `description` and return this object, for chaining.
    Accessible &with_description(std::string value) { description = std::move(value); return *this; }
    /// Set `role` and return this object, for chaining.
    Accessible &with_role(std::string value) { role = std::move(value); return *this; }
    /// Set `live` and return this object, for chaining.
    Accessible &with_live(std::string value) { live = std::move(value); return *this; }
    /// Set `value_text` and return this object, for chaining.
    Accessible &with_value_text(std::string value) { value_text = std::move(value); return *this; }
    /// Set `role_description` and return this object, for chaining.
    Accessible &with_role_description(std::string value) {
        role_description = std::move(value);
        return *this;
    }
    /// Set `labelled_by` and return this object, for chaining.
    Accessible &with_labelled_by(uint64_t key) { labelled_by = key; return *this; }
    /// Set `described_by` and return this object, for chaining.
    Accessible &with_described_by(uint64_t key) { described_by = key; return *this; }
    /// Set `controls` and return this object, for chaining.
    Accessible &with_controls(uint64_t key) { controls = key; return *this; }
    /// Set `hidden` and return this object, for chaining.
    Accessible &with_hidden(bool value = true) { hidden = value; return *this; }
};

namespace detail {
inline TermiteAccessible native(const Accessible &accessible) {
    const auto text = [](const std::optional<std::string> &value) {
        return value ? value->c_str() : nullptr;
    };
    return TermiteAccessible{text(accessible.name), text(accessible.description), text(accessible.role),
                             text(accessible.live), text(accessible.value_text),
                             text(accessible.role_description), accessible.labelled_by,
                             accessible.described_by, accessible.controls, accessible.hidden ? 1 : 0};
}
}

/// The value of a node's "accessible" field, for nodes written by hand.
inline std::string accessible(const Accessible &accessible) {
    const TermiteAccessible native = detail::native(accessible);
    return detail::write([&](auto writer) { termite_document_accessible(writer, &native); });
}

/// A button node; `accessible` names an icon-only button for screen readers
/// without changing what is drawn.
inline std::string button(uint64_t key, const std::string &text, uint64_t action,
                          const Accessible *accessible = nullptr) {
    const TermiteAccessible native = accessible ? detail::native(*accessible) : TermiteAccessible{};
    return detail::write([&](auto writer) {
        termite_document_button(writer, key, text.c_str(), action, accessible ? &native : nullptr);
    });
}

/// ABI 1.140. An `announce` request: a message for screen readers that
/// interrupts them when `assertive`.
inline std::string announce(const std::string &text, bool assertive = false) {
    return detail::write([&](auto writer) { termite_document_announce(writer, text.c_str(), assertive); });
}

/// ABI 1.140. An `accessibility_tree` request for the active screen, or for
/// the component `root` when it is not zero.
inline std::string accessibility_tree(uint64_t root = 0, bool bounds = true) {
    return detail::write([&](auto writer) { termite_document_accessibility_tree(writer, root, bounds); });
}

/// ABI 1.140. An `accessibility_text` request, wrapped at `width` when not zero.
inline std::string accessibility_text(uint16_t width = 0) {
    return detail::write([&](auto writer) { termite_document_accessibility_text(writer, width); });
}

/// ABI 1.140. An `accessibility_events` request.
inline std::string accessibility_events() {
    return detail::write([](auto writer) { termite_document_accessibility_events(writer); });
}

/// A `reduced_motion` request that reads the flag (no argument) or sets it.
inline std::string reduced_motion(std::optional<bool> enabled = std::nullopt) {
    return detail::write([&](auto writer) {
        termite_document_reduced_motion(writer, enabled ? (*enabled ? 1 : 0) : -1);
    });
}

/// ABI 1.146. A `screen_reader` request that reads the mode (no argument) or
/// switches it in a headless session.
inline std::string screen_reader(std::optional<bool> enabled = std::nullopt) {
    return detail::write([&](auto writer) {
        termite_document_screen_reader(writer, enabled ? (*enabled ? 1 : 0) : -1);
    });
}

/// ABI 1.146. A `screen_reader_transcript` request.
inline std::string screen_reader_transcript() {
    return detail::write([](auto writer) { termite_document_screen_reader_transcript(writer); });
}

/// A stream buffer that turns each flush of an attached std::ostream into one
/// `write_output` request and hands it to `sink`, for example a lambda that
/// calls Session::runtime. Text is buffered until the stream flushes.
class OutputBuffer : public std::streambuf {
public:
    /// A buffer for `stream` ("stdout" or "stderr") that hands each request to `sink`.
    OutputBuffer(std::string stream, std::function<void(const std::string &)> sink)
        : stream_(std::move(stream)), sink_(std::move(sink)) {}
    /// Flushes pending text; a throwing sink is ignored here.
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
