"""Line-by-line Python port of unicode-width 0.2.3 `str.width()` / `width_cjk()`.

Reads the generated tables from the crate source so the result matches the
dependency in Cargo.lock. Used only to compute expected corpus widths.
"""
import glob
import os
import re

CARGO_HOME = os.environ.get("CARGO_HOME", os.path.expanduser("~/.cargo"))
# Run `cargo fetch` first so the crate source is in the registry cache.
SRC = glob.glob(f"{CARGO_HOME}/registry/src/*/unicode-width-0.2.3/src")[0]
TABLES = open(f"{SRC}/gen/tables.rs").read()


def _array(name):
    m = re.search(r"static " + name + r"\b[^=]*=\s*(?:Align\d+\()?\[(.*?)\]\)?;\n", TABLES, re.S)
    body = re.sub(r"#\[cfg\([^]]*\)\]", "", m.group(1))
    return body


def _bytes(body):
    return [int(x, 16) for x in re.findall(r"0x[0-9A-Fa-f]+", body)]


WIDTH_ROOT = _bytes(_array("WIDTH_ROOT"))
WIDTH_ROOT_CJK = _bytes(_array("WIDTH_ROOT_CJK"))
_mid = _bytes(_array("WIDTH_MIDDLE"))
WIDTH_MIDDLE = [_mid[i:i + 64] for i in range(0, len(_mid), 64)]
_leaves = _bytes(_array("WIDTH_LEAVES"))
WIDTH_LEAVES = [_leaves[i:i + 32] for i in range(0, len(_leaves), 32)]
assert len(WIDTH_ROOT) == 256 and len(WIDTH_ROOT_CJK) == 256
assert len(WIDTH_MIDDLE) == 20 and len(WIDTH_LEAVES) == 188, (len(WIDTH_MIDDLE), len(WIDTH_LEAVES))
_ep = _bytes(_array("EMOJI_PRESENTATION_LEAVES"))
EMOJI_PRESENTATION_LEAVES = [_ep[i:i + 128] for i in range(0, len(_ep), 128)]


def _pairs(name):
    return [(int(a, 16), int(b, 16)) for a, b in re.findall(r"\((0x[0-9A-Fa-f]+),\s*(0x[0-9A-Fa-f]+)\)", _array(name))]


def _triples(name):
    out = []
    for lo, hi in re.findall(r"\(\[([^]]*)\],\s*\[([^]]*)\]\)", _array(name)):
        lo = _bytes(lo)
        hi = _bytes(hi)
        out.append((lo[0] | lo[1] << 8 | lo[2] << 16, hi[0] | hi[1] << 8 | hi[2] << 16))
    return out


NON_TRANSPARENT_ZERO_WIDTHS = _triples("NON_TRANSPARENT_ZERO_WIDTHS")
SOLIDUS_TRANSPARENT = _triples("SOLIDUS_TRANSPARENT")
TEXT_LEAVES = {k: _pairs(f"TEXT_PRESENTATION_LEAF_{i}") for i, k in enumerate(
    [0x23, 0x25, 0x26, 0x27, 0x2B, 0x1F0, 0x1F3, 0x1F4, 0x1F5, 0x1F6])}
MOD_LEAVES = {k: _pairs(f"EMOJI_MODIFIER_LEAF_{i}") for i, k in enumerate(
    [0x26, 0x27, 0x1F3, 0x1F4, 0x1F5, 0x1F6, 0x1F9, 0x1FA])}

W = re.findall(r"const (\w+): Self = Self\((0b[01]+)\);", open(f"{SRC}/gen/width_info.rs").read())
I = {k: int(v, 2) for k, v in W}
I["DEFAULT"] = 0
VS16 = I["VARIATION_SELECTOR_16"]
VS15 = I["VARIATION_SELECTOR_15"]
VS123 = I["VARIATION_SELECTOR_1_2_OR_3"]
LIG = 0b0010_0000_0000_0000


def is_lig_transparent_info(i): return i & 0b0000_1000_0000_0000 == 0b0000_1000_0000_0000
def set_zwj_bit(i): return i | 0b0000_0100_0000_0000
def is_emoji_presentation(i): return i & VS16 == VS16
def is_zwj_emoji_presentation(i): return i & 0b1011_0000_0000_0000 == 0b1001_0000_0000_0000


def set_emoji_presentation(i):
    if i & LIG == LIG or i & 0b1001_0000_0000_0000 == 0b0001_0000_0000_0000:
        return i | (VS16 & ~VS15 & ~VS123)
    return VS16


def unset_emoji_presentation(i):
    return i & ~VS16 if i & LIG == LIG else 0


def is_text_presentation(i): return i & VS15 == VS15


def set_text_presentation(i):
    return i | (VS15 & ~VS16 & ~VS123) if i & LIG == LIG else VS15


def unset_text_presentation(i): return i & ~VS15
def is_vs123(i): return i & VS123 == VS123


def set_vs123(i):
    return i | (VS123 & ~VS15 & ~VS16) if i & LIG == LIG else VS123


def unset_vs123(i): return i & ~VS123


def lookup(c, cjk):
    cp = ord(c)
    root = WIDTH_ROOT_CJK if cjk else WIDTH_ROOT
    t1 = root[cp >> 13]
    t2 = WIDTH_MIDDLE[t1][cp >> 7 & 0x3F]
    packed = WIDTH_LEAVES[t2][cp >> 2 & 0x1F]
    w = packed >> (2 * (cp & 3)) & 3
    if w < 3:
        return w, 0
    if cp == 0xA: return 1, I["LINE_FEED"]
    if cjk and cp == 0x338: return 0, I["COMBINING_LONG_SOLIDUS_OVERLAY"]
    if cp == 0x5DC: return 1, I["HEBREW_LETTER_LAMED"]
    if 0x622 <= cp <= 0x882: return 1, I["JOINING_GROUP_ALEF"]
    if 0x1780 <= cp <= 0x17AF: return 1, I["KHMER_COENG_ELIGIBLE_LETTER"]
    if cp == 0x17D8: return 3, 0
    if cp == 0x1A10: return 1, I["BUGINESE_LETTER_YA"]
    if 0x2D31 <= cp <= 0x2D6F: return 1, I["TIFINAGH_CONSONANT"]
    if 0xA4FC <= cp <= 0xA4FD: return 1, I["LISU_TONE_LETTER_MYA_NA_JEU"]
    if cjk and 0xFE00 <= cp <= 0xFE02: return 0, VS123
    if not cjk and cp == 0xFE01: return 0, VS123
    if not cjk and cp == 0xFE0E: return 0, VS15
    if cp == 0xFE0F: return 0, VS16
    if cp == 0x10C03: return 1, I["OLD_TURKIC_LETTER_ORKHON_I"]
    if cp == 0x16D67: return 1, I["KIRAT_RAI_VOWEL_SIGN_E"]
    if cp == 0x16D68: return 1, I["KIRAT_RAI_VOWEL_SIGN_AI"]
    if 0x1F1E6 <= cp <= 0x1F1FF: return 1, I["REGIONAL_INDICATOR"]
    if 0x1F3FB <= cp <= 0x1F3FF: return 2, I["EMOJI_MODIFIER"]
    return 2, I["EMOJI_PRESENTATION"]


def _in(ranges, v):
    return any(lo <= v <= hi for lo, hi in ranges)


def is_joining_group_lam(c):
    cp = ord(c)
    return cp == 0x644 or 0x6B5 <= cp <= 0x6B8 or cp in (0x76A, 0x8A6, 0x8C7)


def is_ligature_transparent(c):
    cp = ord(c)
    return (cp == 0x34F or 0x17B4 <= cp <= 0x17B5 or 0x180B <= cp <= 0x180D or cp == 0x180F
            or cp == 0x200D or 0xFE00 <= cp <= 0xFE0F or 0xE0100 <= cp <= 0xE01EF)


def starts_emoji_presentation_seq(c):
    cp = ord(c)
    idx = {0x0: 0, 0x8: 1, 0x9: 2, 0xA: 3, 0xC: 4, 0x7C: 5, 0x7D: 6}.get(cp >> 10)
    if idx is None:
        return False
    return (EMOJI_PRESENTATION_LEAVES[idx][(cp >> 3) & 0x7F] >> (cp & 7)) & 1 == 1


def starts_non_ideographic_text_presentation_seq(c):
    cp = ord(c)
    leaf = TEXT_LEAVES.get(cp >> 8)
    return leaf is not None and _in(leaf, cp & 0xFF)


def is_emoji_modifier_base(c):
    cp = ord(c)
    leaf = MOD_LEAVES.get(cp >> 8)
    return leaf is not None and _in(leaf, cp & 0xFF)


def is_transparent_zero_width(c):
    if lookup(c, False)[0] != 0:
        return False
    return not _in(NON_TRANSPARENT_ZERO_WIDTHS, ord(c))


def is_solidus_transparent(c):
    return is_ligature_transparent(c) or _in(SOLIDUS_TRANSPARENT, ord(c))


def width_in_str(c, nxt, cjk):
    cp = ord(c)
    if is_emoji_presentation(nxt):
        if starts_emoji_presentation_seq(c):
            return (0 if is_zwj_emoji_presentation(nxt) else 2), I["EMOJI_PRESENTATION"]
        nxt = unset_emoji_presentation(nxt)
    if cjk and nxt in (I["COMBINING_LONG_SOLIDUS_OVERLAY"], I["SOLIDUS_OVERLAY_ALEF"]) and c in "<=>":
        return 2, 0
    if cp <= 0xA0:
        if c == "\n": return 1, I["LINE_FEED"]
        if c == "\r" and nxt == I["LINE_FEED"]: return 0, 0
        return 1, 0
    if nxt != 0:
        if cp == 0xFE0F:
            return 0, set_emoji_presentation(nxt)
        if cjk:
            if cp in (0xFE00, 0xFE02):
                return 0, set_vs123(nxt)
        else:
            if cp == 0xFE01:
                return 0, set_vs123(nxt)
            if cp == 0xFE0E:
                return 0, set_text_presentation(nxt)
            if is_text_presentation(nxt):
                if starts_non_ideographic_text_presentation_seq(c):
                    return 1, 0
                nxt = unset_text_presentation(nxt)
        if is_vs123(nxt):
            if cp in (0x2018, 0x2019, 0x201C, 0x201D):
                return (1 if cjk else 2), 0
            nxt = unset_vs123(nxt)
        if is_lig_transparent_info(nxt):
            if cp == 0x200D:
                return 0, set_zwj_bit(nxt)
            if is_ligature_transparent(c):
                return 0, nxt
        RI = 0x1F1E6 <= cp <= 0x1F1FF
        TAGA = 0xE0061 <= cp <= 0xE007A
        TAGD = 0xE0030 <= cp <= 0xE0039
        n = nxt
        if cjk and n == I["COMBINING_LONG_SOLIDUS_OVERLAY"] and is_solidus_transparent(c):
            return lookup(c, cjk)[0], I["COMBINING_LONG_SOLIDUS_OVERLAY"]
        if n == I["JOINING_GROUP_ALEF"] and cp == 0x338 and cjk: return 0, I["SOLIDUS_OVERLAY_ALEF"]
        if n == I["JOINING_GROUP_ALEF"] and is_joining_group_lam(c): return 0, 0
        if n == I["SOLIDUS_OVERLAY_ALEF"] and cjk and is_joining_group_lam(c): return 0, 0
        if n == I["JOINING_GROUP_ALEF"] and is_transparent_zero_width(c): return 0, I["JOINING_GROUP_ALEF"]
        if n == I["ZWJ_HEBREW_LETTER_LAMED"] and cp == 0x5D0: return 0, 0
        if n == I["KHMER_COENG_ELIGIBLE_LETTER"] and cp == 0x17D2: return -1, 0
        if n == I["ZWJ_BUGINESE_LETTER_YA"] and cp == 0x1A17: return 0, I["BUGINESE_VOWEL_SIGN_I_ZWJ_LETTER_YA"]
        if n == I["BUGINESE_VOWEL_SIGN_I_ZWJ_LETTER_YA"] and cp == 0x1A15: return 0, 0
        if n in (I["TIFINAGH_CONSONANT"], I["ZWJ_TIFINAGH_CONSONANT"]) and cp == 0x2D7F: return 1, I["TIFINAGH_JOINER_CONSONANT"]
        tif = 0x2D31 <= cp <= 0x2D65 or cp == 0x2D6F
        if n == I["ZWJ_TIFINAGH_CONSONANT"] and tif: return 0, 0
        if n == I["TIFINAGH_JOINER_CONSONANT"] and tif: return -1, 0
        if n == I["LISU_TONE_LETTER_MYA_NA_JEU"] and 0xA4F8 <= cp <= 0xA4FB: return 0, 0
        if n == I["ZWJ_OLD_TURKIC_LETTER_ORKHON_I"] and cp == 0x10C32: return 0, 0
        if n == I["EMOJI_MODIFIER"] and is_emoji_modifier_base(c): return 0, I["EMOJI_PRESENTATION"]
        if n in (I["REGIONAL_INDICATOR"], I["SEVERAL_REGIONAL_INDICATOR"]) and RI: return 1, I["SEVERAL_REGIONAL_INDICATOR"]
        if n in (I["EMOJI_PRESENTATION"], I["SEVERAL_REGIONAL_INDICATOR"], I["EVEN_REGIONAL_INDICATOR_ZWJ_PRESENTATION"],
                 I["ODD_REGIONAL_INDICATOR_ZWJ_PRESENTATION"], I["EMOJI_MODIFIER"]) and cp == 0x200D:
            return 0, I["ZWJ_EMOJI_PRESENTATION"]
        if n == I["ZWJ_EMOJI_PRESENTATION"] and cp == 0x20E3: return 0, I["KEYCAP_ZWJ_EMOJI_PRESENTATION"]
        if n == I["VS16_ZWJ_EMOJI_PRESENTATION"] and starts_emoji_presentation_seq(c): return 0, I["EMOJI_PRESENTATION"]
        if n == I["VS16_KEYCAP_ZWJ_EMOJI_PRESENTATION"] and c in "0123456789#*": return 0, I["EMOJI_PRESENTATION"]
        if n == I["ZWJ_EMOJI_PRESENTATION"] and RI: return 1, I["REGIONAL_INDICATOR_ZWJ_PRESENTATION"]
        if n in (I["REGIONAL_INDICATOR_ZWJ_PRESENTATION"], I["ODD_REGIONAL_INDICATOR_ZWJ_PRESENTATION"]) and RI:
            return -1, I["EVEN_REGIONAL_INDICATOR_ZWJ_PRESENTATION"]
        if n == I["EVEN_REGIONAL_INDICATOR_ZWJ_PRESENTATION"] and RI: return 3, I["ODD_REGIONAL_INDICATOR_ZWJ_PRESENTATION"]
        if n == I["ZWJ_EMOJI_PRESENTATION"] and 0x1F3FB <= cp <= 0x1F3FF: return 0, I["EMOJI_MODIFIER"]
        if n == I["ZWJ_EMOJI_PRESENTATION"] and cp == 0xE007F: return 0, I["TAG_END_ZWJ_EMOJI_PRESENTATION"]
        chain = ["TAG_END", "TAG_A1_END", "TAG_A2_END", "TAG_A3_END", "TAG_A4_END", "TAG_A5_END", "TAG_A6_END"]
        for a, b in zip(chain, chain[1:]):
            if n == I[a + "_ZWJ_EMOJI_PRESENTATION"] and TAGA: return 0, I[b + "_ZWJ_EMOJI_PRESENTATION"]
        if n in [I[x + "_ZWJ_EMOJI_PRESENTATION"] for x in chain[:5]] and TAGD: return 0, I["TAG_D1_END_ZWJ_EMOJI_PRESENTATION"]
        if n == I["TAG_D1_END_ZWJ_EMOJI_PRESENTATION"] and TAGD: return 0, I["TAG_D2_END_ZWJ_EMOJI_PRESENTATION"]
        if n == I["TAG_D2_END_ZWJ_EMOJI_PRESENTATION"] and TAGD: return 0, I["TAG_D3_END_ZWJ_EMOJI_PRESENTATION"]
        if n in [I[x + "_ZWJ_EMOJI_PRESENTATION"] for x in ["TAG_A3_END", "TAG_A4_END", "TAG_A5_END", "TAG_A6_END", "TAG_D3_END"]] and cp == 0x1F3F4:
            return 0, I["EMOJI_PRESENTATION"]
        if n == I["ZWJ_EMOJI_PRESENTATION"] and lookup(c, cjk)[1] == I["EMOJI_PRESENTATION"]:
            return 0, I["EMOJI_PRESENTATION"]
        if n == I["KIRAT_RAI_VOWEL_SIGN_E"] and cp == 0x16D63: return 0, 0
        if n == I["KIRAT_RAI_VOWEL_SIGN_E"] and cp == 0x16D67: return 0, I["KIRAT_RAI_VOWEL_SIGN_AI"]
        if n == I["KIRAT_RAI_VOWEL_SIGN_E"] and cp == 0x16D68: return 1, I["KIRAT_RAI_VOWEL_SIGN_E"]
        if n == I["KIRAT_RAI_VOWEL_SIGN_E"] and cp == 0x16D69: return 0, 0
        if n == I["KIRAT_RAI_VOWEL_SIGN_AI"] and cp == 0x16D63: return 0, 0
    return lookup(c, cjk)


def width(s, cjk=False):
    total, nxt = 0, 0
    for c in reversed(s):
        add, nxt = width_in_str(c, nxt, cjk)
        total += add
    return total


if __name__ == "__main__":
    # Assertions copied from unicode-width 0.2.3 tests/tests.rs.
    cases = [
        ("👩", 2, 2), ("👩‍🔬", 2, 2), ("ﾊﾟｸﾞ", 4, 4), ("क्ष", 2, 2), ("₁₂₃₄", 4, 8),
        ("#️", 2, 2), ("a#️a", 4, 4), ("#a️", 2, 2), ("a️", 1, 1),
        ("*́️", 1, 1), ("*‍️", 1, 1), ("*︎️", 1, 1),
        ("\U0001F700️", 1, 1), ("Ⓜ️", 2, 2),
        ("♈︎", 1, 2), ("♈︎️", 1, 2), ("♈️︎", 2, 2),
        ("\U0001F21A︎", 2, 2), ("♈́︎", 2, 2), ("♈‍︎", 2, 2),
        ("\r", 1, 1), ("\n", 1, 1), ("\r\n", 1, 1), ("\0", 1, 1), ("1\t2\r\n3\u00854", 7, 7),
        ("\U0001F46A\U0001F3FB", 2, 2), ("\U0001F46A‍‍\U0001F3FB", 4, 4),
        ("🧑‍🤝‍🧑", 2, 2), ("🇮🇱🕊️🇵🇸", 6, 6), ("🇵🇸‍🕊️‍🇮🇱", 2, 2),
        ("🇦🇦‍🇦🇦🇦", 3, 3), ("🇦🇦‍🇦‍🇦🇦", 5, 5), ("🇦🇦‍🇦🇦🇦🇦🇦🇦🇦‍🇦🇦", 9, 9),
        ("🏴󠁧󠁢󠁷󠁬󠁳󠁿", 2, 2), ("🏴\U000E0031‍Ⓜ️", 4, 4), ("🏴\U000E0031\U000E0031\U000E0031\U000E007F‍Ⓜ️", 2, 2),
        ("\U0001F6F3️", 2, 2), ("“𘀀”", 4, 6), ("≠ا", 2, 3),
        ("ឤ", 2, 2), ("៘", 3, 3),
    ]
    bad = [(s, width(s), width(s, True), a, b) for s, a, b in cases if (width(s), width(s, True)) != (a, b)]
    print("port self-test:", "ok" if not bad else bad, len(cases), "cases")
