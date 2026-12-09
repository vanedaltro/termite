// Check the mixed-script text corpus: every manifest entry matches its corpus
// file line, its grapheme byte ranges tile the text, its widths add up, and
// its clusters equal the UAX #29 extended grapheme clusters of the running
// ICU (Intl.Segmenter). Widths themselves are checked by the Rust corpus
// tests, which use the same unicode-width crate as the renderer.
//
//   node tests/verify_text_corpus.cjs

"use strict";
const fs = require("fs");
const path = require("path");

const root = path.join(__dirname, "fixtures", "text-corpus");
const manifest = JSON.parse(fs.readFileSync(path.join(root, "manifest.json"), "utf8"));
const segmenter = new Intl.Segmenter("und", {granularity: "grapheme"});
const encoder = new TextEncoder();
const files = new Map();
const failures = [];
const ids = new Set();

function lines(name) {
    if (!files.has(name)) {
        const text = fs.readFileSync(path.join(root, name), "utf8");
        if (!text.endsWith("\n")) failures.push(`${name}: missing final newline`);
        files.set(name, text.slice(0, -1).split("\n"));
    }
    return files.get(name);
}

for (const entry of manifest.entries) {
    const where = entry.id;
    if (ids.has(entry.id)) failures.push(`${where}: duplicate id`);
    ids.add(entry.id);
    if (entry.file !== undefined) {
        const line = lines(entry.file)[entry.line - 1];
        if (line !== entry.text) failures.push(`${where}: ${entry.file}:${entry.line} differs from the manifest text`);
    }
    const codepoints = [...entry.text].map((ch) => "U+" + ch.codePointAt(0).toString(16).toUpperCase().padStart(4, "0"));
    if (codepoints.join(" ") !== entry.codepoints) failures.push(`${where}: codepoints field is stale`);
    let offset = 0;
    let width = 0;
    let wide = 0;
    for (const grapheme of entry.graphemes) {
        const length = encoder.encode(grapheme.text).length;
        if (grapheme.bytes[0] !== offset || grapheme.bytes[1] !== offset + length) {
            failures.push(`${where}: byte range ${grapheme.bytes} of ${JSON.stringify(grapheme.text)} should start at ${offset} and span ${length}`);
        }
        offset += length;
        width += grapheme.width;
        wide += grapheme.width_ambiguous_wide ?? grapheme.width;
    }
    if (offset !== encoder.encode(entry.text).length) failures.push(`${where}: graphemes do not cover the text`);
    if (entry.graphemes.map((g) => g.text).join("") !== entry.text) failures.push(`${where}: graphemes do not concatenate to the text`);
    if (width !== entry.width) failures.push(`${where}: width ${entry.width} is not the sum ${width}`);
    if (wide !== entry.width_ambiguous_wide) failures.push(`${where}: width_ambiguous_wide ${entry.width_ambiguous_wide} is not the sum ${wide}`);
    if (entry.terminals_disagree !== Boolean(entry.terminal_notes)) failures.push(`${where}: terminals_disagree and terminal_notes disagree`);
    if (!entry.note || !entry.source) failures.push(`${where}: note and source are required`);
    const icu = [...segmenter.segment(entry.text)].map((s) => s.segment);
    const expected = entry.graphemes.map((g) => g.text);
    if (JSON.stringify(icu) !== JSON.stringify(expected)) {
        failures.push(`${where}: ICU ${process.versions.icu} segments ${JSON.stringify(icu)}, manifest has ${JSON.stringify(expected)}`);
    }
}
for (const name of fs.readdirSync(root).filter((name) => name.endsWith(".txt"))) {
    const used = manifest.entries.filter((entry) => entry.file === name).length;
    if (lines(name).length !== used) failures.push(`${name}: ${lines(name).length} lines but ${used} manifest entries`);
}

if (failures.length) {
    console.error(failures.join("\n"));
    process.exit(1);
}
console.log(`text corpus: ${manifest.entries.length} entries in ${files.size} files match the manifest and ICU ${process.versions.icu} grapheme clusters`);
