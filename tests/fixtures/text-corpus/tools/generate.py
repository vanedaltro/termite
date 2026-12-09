"""Generate tests/fixtures/text-corpus from the entry list below.

Graphemes: Intl.Segmenter (Node, ICU) cross-checked with the `regex` module's
\\X. Widths: a line-by-line port of unicode-width 0.2.3 (uwidth.py), applied
per grapheme the way termite_render::rendered_graphemes does (control
graphemes shown as U+FFFD, tabs expanded to 8-column stops). wcwidth_sum is
the per-code-point wcwidth(3) total (python wcwidth package), the model of a
terminal that does not segment graphemes.

Usage (needs Node 22, `pip install regex wcwidth` and a fetched Cargo registry):

    python3 tests/fixtures/text-corpus/tools/generate.py
    node tests/verify_text_corpus.cjs
"""
import json
import subprocess
import sys
import unicodedata
from pathlib import Path

import regex
import wcwidth

sys.path.insert(0, str(Path(__file__).parent))
import unicode_width_port as uwidth  # noqa: E402

OUT = Path(sys.argv[1]) if len(sys.argv) > 1 else Path(__file__).resolve().parent.parent

# (id, file, language/script, text, disagree, note, source)
E = []


def e(id, file, script, text, note, source, disagree=None):
    E.append(dict(id=id, file=file, script=script, text=text, note=note, source=source,
                  disagree=disagree))


UCD_EAW = "EastAsianWidth.txt (UAX #11)"
UCD_GCB = "GraphemeBreakProperty.txt and emoji-data.txt (UAX #29 rules GB9, GB9a, GB11, GB12/13)"

# --- Latin with combining marks -------------------------------------------
e("latin-decomposed", "latin.txt", "Latin (French, NFD)", "café naïve",
  "e + U+0301 and i + U+0308 are single clusters; combining marks are Mn (Grapheme_Extend) and have width 0.",
  f"{UCD_GCB}; General_Category=Mn in UnicodeData.txt")
e("latin-precomposed", "latin.txt", "Latin (French, NFC)", "café naïve",
  "Same text in NFC: same clusters and widths as the decomposed line, fewer bytes.",
  "UnicodeData.txt canonical decompositions")
e("latin-stacked-marks", "latin.txt", "Latin (stacked marks)", "Z͑ͫ̓ͪ̂o̗͇",
  "Five and two marks stack on one base each; two clusters of width 1.",
  UCD_GCB, disagree="Rendering varies (marks may overflow into the row above); the column count is stable in every tested terminal.")
e("latin-ligature-and-nbsp", "latin.txt", "Latin (compatibility)", "ﬁle 10 %",
  "U+FB01 is one cluster of width 1; U+00A0 and U+202F are narrow non-breaking spaces (width 1) that word wrapping must not break at.",
  f"{UCD_EAW}; LineBreak.txt (GL)")

# --- Vietnamese --------------------------------------------------------------
e("vietnamese-nfc", "vietnamese.txt", "Vietnamese (NFC)", "Tiếng Việt có dấu",
  "Precomposed letters with two diacritics (U+1EBF, U+1EC7) are single code points of width 1.",
  "UnicodeData.txt")
e("vietnamese-nfd", "vietnamese.txt", "Vietnamese (NFD)", unicodedata.normalize("NFD", "Tiếng Việt"),
  "NFD form: base + U+0302 + U+0301 (and U+0323 + U+0302) form one cluster each; widths equal the NFC line.",
  UCD_GCB)

# --- Hindi / Devanagari ------------------------------------------------------
e("hindi-namaste", "hindi.txt", "Hindi (Devanagari)", "नमस्ते",
  "स्ते is one cluster under the Unicode 15.1 conjunct rule GB9c (consonant + virama + consonant). unicode-width sums code points: स(1) ्(0) त(1) े(0) = 2.",
  f"{UCD_GCB}; DerivedCoreProperties.txt InCB=Linker/Consonant (GB9c)",
  disagree="Terminals without shaping draw each consonant in its own cell (width 2 for स्ते); shaping terminals (Kitty with ligatures, WezTerm with HarfBuzz) may draw the conjunct narrower or overflow. Treat Indic conjunct widths as uncertain.")
e("hindi-hindi", "hindi.txt", "Hindi (Devanagari)", "हिन्दी",
  "Two clusters: हि (ह 1 + ि 1 = 2) and न्दी (न 1 + ् 0 + द 1 + ी 1 = 3); GB9c joins न्द. The spacing vowel signs ि and ी are Mc (SpacingMark), width 1 each in unicode-width.",
  f"{UCD_GCB}; UnicodeData.txt General_Category=Mc",
  disagree="Spacing marks are width 1 in wcwidth and unicode-width, but some terminals give them 0 and overlap the base. GB9c is Unicode 15.1+; older segmenters (wcwidth-era terminals, ICU < 74) split न्दी into न् and दी.")

# --- Thai ------------------------------------------------------------------
e("thai-greeting", "thai.txt", "Thai", "สวัสดีครับ",
  "Above-base vowels and tone marks (U+0E31, U+0E35) are Mn and join their consonant: 7 clusters, width 7. There are no spaces, so word wrapping needs dictionary line breaking (UAX #14 + a Thai dictionary) to break between words.",
  UCD_GCB)
e("thai-sara-am", "thai.txt", "Thai", "น้ำ",
  "One cluster: น + U+0E49 (Mn, width 0) + U+0E33 SARA AM (GCB=SpacingMark, East_Asian_Width=N, width 1) = width 2.",
  f"{UCD_GCB}; {UCD_EAW}",
  disagree="SARA AM is drawn as a ring on the previous cell plus a spacing part; VTE and xterm use 2 cells, some fonts and terminals draw it in 1 and leave a gap.")

# --- Arabic ----------------------------------------------------------------
e("arabic-greeting", "arabic.txt", "Arabic (RTL)", "السلام عليكم",
  "Contains the lam-alef pair لا. Each letter is its own cluster of width 1 (12 clusters). unicode-width gives the whole string 11 because it treats lam + alef as one ligature column, but Termite measures per cluster.",
  f"{UCD_GCB}; ArabicShaping.txt Joining_Group=Lam/Alef (unicode-width ligature rule)",
  disagree="Terminals that do not shape draw لا as two cells (logical order, often left to right). mlterm and Konsole with bidi enabled shape it into one ligature column and reorder the line. Never rely on the ligature width.")
e("arabic-harakat", "arabic.txt", "Arabic (RTL, vocalised)", "مَرْحَبًا",
  "Harakat (U+064E, U+0652, U+064B) are Mn and join the preceding letter: 5 clusters, width 5.",
  UCD_GCB)
e("arabic-digits", "arabic.txt", "Arabic (RTL) with Arabic-Indic digits", "العدد ٤٢ من ١٠٠",
  "Arabic-Indic digits U+0660..U+0669 have bidi class AN; the bidi algorithm keeps them left to right inside the right-to-left run.",
  "UnicodeData.txt Bidi_Class=AN (UAX #9)")

# --- Hebrew ----------------------------------------------------------------
e("hebrew-numbers", "hebrew.txt", "Hebrew (RTL) with numbers", "גרסה 2.5 שוחררה ב-2026",
  "European digits (Bidi_Class=EN) and the separators . and - stay left to right inside the right-to-left paragraph. Every cluster is width 1.",
  "UnicodeData.txt Bidi_Class (UAX #9 rules W1-W7, N1-N2)",
  disagree="Terminals that apply bidi themselves (mlterm, Konsole, GNOME Terminal/VTE 0.76+ with BiDi enabled) reorder this line on display; terminals without bidi show logical order. See design.md 'Terminals that do their own bidi'.")
e("hebrew-niqqud", "hebrew.txt", "Hebrew (RTL, pointed)", "שָׁלוֹם",
  "Points (U+05B8, U+05C1, U+05B9) are Mn and join their letter: 4 clusters, width 4.",
  UCD_GCB)
e("hebrew-mixed-latin", "hebrew.txt", "Hebrew + Latin", "קובץ README.md נשמר",
  "A left-to-right Latin run inside a right-to-left paragraph; the visual order puts the Hebrew words at the ends.",
  "UAX #9")

# --- Chinese ---------------------------------------------------------------
e("chinese-fullwidth-punct", "chinese.txt", "Chinese (Simplified)", "中文测试，你好！",
  "Han ideographs and the fullwidth comma/exclamation (U+FF0C, U+FF01) are East_Asian_Width W/F: width 2 each.",
  UCD_EAW)
e("chinese-mixed-ascii", "chinese.txt", "Chinese + ASCII", "混合 ASCII 与中文 2026",
  "Wide and narrow clusters mix on one line; a wrap or truncation must never split a wide cell.",
  UCD_EAW)
e("chinese-ambiguous", "chinese.txt", "Chinese with ambiguous-width symbols", "温度 ±3°C · 第①章 “引号”",
  "±, °, ·, ① and curly quotes are East_Asian_Width=A: width 1 by default, 2 with the East Asian ambiguous option (width_cjk).",
  f"{UCD_EAW} (A)",
  disagree="Ambiguous width depends on the terminal setting (iTerm2 'ambiguous characters are double-width', VTE cjk-ambiguous-width, Windows Terminal always 1, CJK locales of xterm 2). This is the reason for the ambiguous_width option.")

# --- Japanese --------------------------------------------------------------
e("japanese-kana-kanji", "japanese.txt", "Japanese (hiragana, katakana, kanji)", "ひらがなとカタカナと漢字ー",
  "Kana, kanji and the prolonged sound mark U+30FC are all width 2.",
  UCD_EAW)
e("japanese-halfwidth-voiced", "japanese.txt", "Japanese (halfwidth katakana)", "ﾊﾝｶｸｶﾞ",
  "Halfwidth katakana are width 1. U+FF9E (halfwidth voiced mark) is Grapheme_Extend, so ｶﾞ is one cluster, but it is a spacing character of width 1, so that cluster is width 2.",
  f"{UCD_GCB}; {UCD_EAW} (H); unicode-width rule for U+FF9E/U+FF9F",
  disagree="Terminals draw U+FF9E in its own cell (2 cells for ｶﾞ), which matches; segmenters older than Unicode 6.1 split the cluster.")

# --- Korean ----------------------------------------------------------------
e("korean-syllables", "korean.txt", "Korean (precomposed syllables)", "한국어 키보드",
  "Precomposed Hangul syllables (U+AC00..U+D7A3) are width 2.",
  UCD_EAW)
e("korean-conjoining-jamo", "korean.txt", "Korean (conjoining jamo)", "한글",
  "L+V+T jamo sequences form one cluster each (GB6-GB8): 한 and 글 written with conjoining jamo. The leading jamo is W (2); vowel and trailing jamo (Hangul_Syllable_Type V/T) are width 0.",
  f"{UCD_GCB} (L/V/T); HangulSyllableType.txt",
  disagree="Many terminals (xterm, older VTE, Windows Terminal) draw each jamo in its own cells (width 4 per syllable or worse); Kitty, WezTerm and foot compose them. Conjoining jamo should be probed.")
e("korean-nfd", "korean.txt", "Korean (NFD of precomposed)", unicodedata.normalize("NFD", "한글"),
  "NFD decomposes syllables into conjoining jamo; same clusters and widths as the previous line. Input from macOS file names often arrives in this form.",
  "UnicodeData.txt Hangul decomposition (Unicode chapter 3.12)",
  disagree="As for conjoining jamo.")

# --- Emoji -----------------------------------------------------------------
e("emoji-zwj-family", "emoji.txt", "Emoji ZWJ sequence", "👨‍👩‍👧‍👦",
  "Man ZWJ woman ZWJ girl ZWJ boy: one cluster (GB11), width 2 (fully-qualified RGI ZWJ sequence).",
  f"{UCD_GCB}; emoji-zwj-sequences.txt (UTS #51)",
  disagree="Terminals without ZWJ support (xterm, older VTE, tmux < 3.4 in many setups, Windows conhost) draw 4 emoji = 8 cells; Kitty, WezTerm, foot, Ghostty, iTerm2 and Windows Terminal draw 2.")
e("emoji-zwj-profession", "emoji.txt", "Emoji ZWJ sequence", "🧑‍💻 🏳️‍🌈",
  "Technologist (person ZWJ laptop) and rainbow flag (white flag VS16 ZWJ rainbow): one cluster each, width 2.",
  f"{UCD_GCB}; emoji-zwj-sequences.txt",
  disagree="As for the family: 4 cells each without ZWJ support (the white flag U+1F3F3 is text-default, so some terminals draw it 1 cell).")
e("emoji-skin-tones", "emoji.txt", "Emoji modifier sequences", "👍🏽 👋🏿 🏽",
  "Base + Fitzpatrick modifier is one cluster (modifiers have Grapheme_Cluster_Break=Extend since Unicode 11), width 2. Because a modifier is Extend, the last modifier joins the preceding space: the cluster ' 🏽' is width 3 (space 1 + a modifier without a base, 2).",
  f"{UCD_GCB}; emoji-data.txt Emoji_Modifier/Emoji_Modifier_Base",
  disagree="Terminals that do not merge modifiers draw base + swatch = 4 cells.")
e("emoji-skin-tone-couple", "emoji.txt", "Emoji ZWJ + modifiers", "🧑🏻‍🤝‍🧑🏿",
  "People holding hands with two skin tones: one cluster, width 2.",
  "emoji-zwj-sequences.txt",
  disagree="Up to 8 cells without ZWJ and modifier support.")
e("emoji-flags", "emoji.txt", "Regional indicator flags", "🇧🇷🇯🇵🇺🇦",
  "Regional indicators pair up (GB12/GB13): three clusters, each width 2 (two RIs of width 1).",
  f"{UCD_GCB} (Regional_Indicator)",
  disagree="Most terminals draw a flag in 2 cells; some (older VTE, conhost) draw two letter boxes of 1 or 2 cells each.")
e("emoji-flag-odd", "emoji.txt", "Regional indicators (odd count)", "🇦🇧🇨",
  "Three RIs: the first two pair into one cluster (width 2), the third stands alone (width 1).",
  f"{UCD_GCB} (GB12/GB13)",
  disagree="A lone regional indicator is drawn 1 or 2 cells wide depending on the terminal and font.")
e("emoji-tag-flag", "emoji.txt", "Emoji tag sequence", "🏴󠁧󠁢󠁳󠁣󠁴󠁿",
  "Black flag + tag characters g b s c t + cancel tag (Scotland): one cluster, width 2; tags are default-ignorable (width 0).",
  "emoji-sequences.txt RGI_Emoji_Tag_Sequence; DerivedCoreProperties.txt Default_Ignorable_Code_Point",
  disagree="Terminals without tag support draw a black flag (2 cells) and nothing for the tags, which matches; a few draw tag boxes.")
e("emoji-keycaps", "emoji.txt", "Emoji keycap sequences", "1️⃣ #️⃣ *️⃣ 1⃣",
  "Digit/#/* + VS16 + U+20E3 is an emoji keycap: width 2. Without VS16 (last one) it is a text keycap of width 1.",
  "emoji-sequences.txt Emoji_Keycap_Sequence; emoji-variation-sequences.txt",
  disagree="Terminals that ignore VS16 draw keycaps in 1 cell, and emoji fonts may still draw a wide glyph that overlaps the next cell.")
e("emoji-vs16-vs15", "emoji.txt", "Variation selectors", "❤ ❤️ ✈ ✈️ ⌚ ⌚︎ ↔️",
  "Text-default symbols (U+2764, U+2708, U+2194) are width 1 alone and width 2 with VS16. U+231A has Emoji_Presentation (width 2) and becomes width 1 with VS15.",
  "emoji-variation-sequences.txt; emoji-data.txt Emoji_Presentation; unicode-width presentation-sequence rules",
  disagree="The most inconsistent case: many terminals ignore VS16/VS15 and keep the base width (❤️ in 1 cell), others honour it. This is what the width probe measures first.")
e("emoji-in-text", "emoji.txt", "Emoji in Latin text", "Done ✅ in 3s 🚀",
  "U+2705 and U+1F680 have Emoji_Presentation and are East_Asian_Width W: width 2.",
  UCD_EAW)

# --- Zero-width joiners and non-joiners in text ---------------------------
e("zwj-in-latin", "joiners.txt", "Latin with ZWJ", "a‍b c‌d",
  "ZWJ and ZWNJ are Extend (ZWNJ) / ZWJ in UAX #29 and join the preceding cluster; both are default-ignorable, width 0. b and d start their own clusters because GB11 applies only between pictographs.",
  f"{UCD_GCB}; DerivedCoreProperties.txt Default_Ignorable_Code_Point",
  disagree="Some terminals print a visible box or a space for ZWJ/ZWNJ.")
e("zwnj-persian", "joiners.txt", "Persian with ZWNJ", "می‌خواهم",
  "The ZWNJ (U+200C) between می and خواهم prevents joining; it attaches to ی as Extend and has width 0.",
  UCD_GCB)
e("soft-hyphen-and-wj", "joiners.txt", "Default-ignorable format characters", "co­op⁠era​te",
  "U+00AD SOFT HYPHEN and U+200B ZERO WIDTH SPACE are their own clusters (GCB=Control) and U+2060 WORD JOINER too; all three are default-ignorable, width 0. U+200B is a break opportunity, U+2060 forbids one.",
  f"{UCD_GCB} (Control); DerivedCoreProperties.txt; LineBreak.txt (ZW, WJ)",
  disagree="Terminals often draw U+00AD as a hyphen (1 cell) and some draw U+200B as a space.")

# --- Tabs and control characters -------------------------------------------
e("tab-expansion", "controls.txt", "Tabs", "a\tbc\td",
  "Tabs are rendered as spaces to the next 8-column stop (rendered_graphemes): a(1) + tab(7) + bc(2) + tab(6) + d(1) = 17. The editor uses its own tab_width (default 4): 1+3+2+2+1 = 9.",
  "termite_render::rendered_graphemes (TAB_STOP = 8); editor tab_width",
  disagree="Context dependent: width depends on the starting column and the tab stop. unicode-width alone counts a tab as 1.")
e("control-escape", "controls.txt", "C0 controls", "\u001b[31mred\u0007",
  "ESC and BEL are their own clusters (GCB=Control) and are displayed as U+FFFD so they can never reach the terminal. U+FFFD is East Asian ambiguous, but Termite keeps it one cell in every profile.",
  f"{UCD_GCB} (Control); termite_render::display_symbol",
  disagree="Never written raw: a terminal would interpret them.")
e("control-c1-del", "controls.txt", "C1 controls and DEL", "x\u007fy\u0085z\u009b",
  "DEL and CSI (C1) are General_Category Cc: shown as U+FFFD, width 1 each in every profile. NEL (U+0085) is a hard break of width 0, like LF.",
  "UnicodeData.txt General_Category=Cc; termite_render::display_symbol")
E.append(dict(id="crlf-and-line-separators", file=None, script="Line breaks",
              text="one\r\ntwo three four\nfive",
              note="CR LF is one cluster (GB3) and a hard break of width 0. U+2028 and U+2029 are separate clusters (GCB=Control, General_Category Zl/Zp, not Cc) and hard breaks of width 0 too (UAX #14 class BK), so they are never drawn. Manifest-only entry because the line-oriented corpus files split on LF.",
              source=f"{UCD_GCB}; LineBreak.txt (BK)",
              disagree="Terminals print U+2028/U+2029 as a box, a space or nothing, which is why Termite breaks the line instead of writing them."))


HARD_BREAKS = ("\n", "\r\n", "\u0085", "\u2028", "\u2029")


def termite_widths(clusters, cjk):
    """Per-cluster rendered widths following termite_render::text::rendered_clusters."""
    out, column = [], 0
    for c in clusters:
        if c in HARD_BREAKS:
            column = 0
            out.append(0)
        elif c == "\t":
            spaces = 8 - column % 8
            column += spaces
            out.append(spaces)
        else:
            # Control clusters are drawn as U+FFFD, one cell in every profile.
            control = any(unicodedata.category(ch) == "Cc" for ch in c)
            w = 1 if control else uwidth.width(c, cjk)
            column += w
            out.append(w)
    return out


def wc_sum(text):
    total = 0
    for ch in text:
        w = wcwidth.wcwidth(ch)
        if w < 0:
            return None
        total += w
    return total


texts = [x["text"] for x in E]
node = subprocess.run(
    ["node", "-e", "const s=new Intl.Segmenter('und',{granularity:'grapheme'});"
     "const t=JSON.parse(require('fs').readFileSync(0,'utf8'));"
     "console.log(JSON.stringify({icu:process.versions.icu,unicode:process.versions.unicode,"
     "out:t.map(x=>[...s.segment(x)].map(g=>g.segment))}))"],
    input=json.dumps(texts), capture_output=True, text=True, check=True)
seg = json.loads(node.stdout)
for entry, icu in zip(E, seg["out"]):
    rx = regex.findall(r"\X", entry["text"])
    if rx != icu:
        print("SEGMENTER DISAGREEMENT", entry["id"], rx, icu, file=sys.stderr)
        sys.exit(1)
    entry["clusters"] = icu

files = {}
manifest = []
for entry in E:
    text = entry["text"]
    clusters = entry["clusters"]
    widths = termite_widths(clusters, False)
    widths_cjk = termite_widths(clusters, True)
    pos = 0
    graphemes = []
    for c, w, wc in zip(clusters, widths, widths_cjk):
        n = len(c.encode())
        g = {"text": c, "bytes": [pos, pos + n], "width": w}
        if wc != w:
            g["width_ambiguous_wide"] = wc
        graphemes.append(g)
        pos += n
    item = {"id": entry["id"]}
    if entry["file"]:
        files.setdefault(entry["file"], []).append(text)
        item["file"] = entry["file"]
        item["line"] = len(files[entry["file"]])
    item["script"] = entry["script"]
    item["text"] = text
    item["codepoints"] = " ".join(f"U+{ord(ch):04X}" for ch in text)
    item["graphemes"] = graphemes
    item["width"] = sum(widths)
    item["width_ambiguous_wide"] = sum(widths_cjk)
    sw = uwidth.width(text)
    if "\t" not in text and not any(unicodedata.category(ch) == "Cc" for ch in text) and sw != sum(widths):
        item["whole_string_width"] = sw
    item["wcwidth_sum"] = wc_sum(text)
    item["terminals_disagree"] = entry["disagree"] is not None
    if entry["disagree"]:
        item["terminal_notes"] = entry["disagree"]
    item["note"] = entry["note"]
    item["source"] = entry["source"]
    manifest.append(item)

OUT.mkdir(parents=True, exist_ok=True)
for name, lines in files.items():
    (OUT / name).write_text("".join(line + "\n" for line in lines), encoding="utf-8")
doc = {
    "description": "Mixed-script text corpus for grapheme segmentation and terminal width. See README.md.",
    "unicode": {
        "segmentation": f"UAX #29 extended grapheme clusters; generated with ICU {seg['icu']} (Unicode {seg['unicode']}) and checked against the Python regex module's \\X",
        "width": "unicode-width 0.2.3 (Cargo.lock) per grapheme, with control clusters shown as U+FFFD and tabs expanded to 8-column stops, as termite_render::rendered_graphemes does",
        "wcwidth_sum": f"sum of per-code-point wcwidth (python wcwidth {wcwidth.__version__}); null when the text contains a C0/C1 control",
    },
    "fields": {
        "file/line": "1-based line of the UTF-8 corpus file (split on U+000A only); absent for manifest-only entries",
        "graphemes[].bytes": "UTF-8 byte range [start, end) of the cluster in text",
        "graphemes[].width": "terminal cells of the cluster in Termite's default (ambiguous = narrow) profile",
        "width_ambiguous_wide": "the same with East Asian ambiguous characters as wide (unicode-width width_cjk)",
        "whole_string_width": "unicode-width of the whole string when it differs from the per-cluster sum (ligature rules that span clusters)",
        "wcwidth_sum": "cells used by a terminal that adds per-code-point wcwidth without segmenting clusters",
        "terminals_disagree": "true when real terminals are known to draw the line with other widths; terminal_notes explains",
    },
    "entries": manifest,
}
(OUT / "manifest.json").write_text(json.dumps(doc, ensure_ascii=False, indent=2) + "\n", encoding="utf-8")
print(len(manifest), "entries;", len(files), "files; ICU", seg["icu"])
for m in manifest:
    print(f'{m["id"]:28} clusters={len(m["graphemes"]):3} width={m["width"]:3} cjk={m["width_ambiguous_wide"]:3} '
          f'whole={m.get("whole_string_width", "-")!s:4} wc={m["wcwidth_sum"]!s:5} {[g["width"] for g in m["graphemes"]]}')
