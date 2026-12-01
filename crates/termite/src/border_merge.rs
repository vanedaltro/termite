/// The policy for combining two box-drawing cells at the same position.
#[derive(Clone, Copy, PartialEq)]
pub(crate) enum BorderMerge {
    Exact,
    Fuzzy,
}

const FIRST: u32 = 0x2500;
const THIN: u16 = 1;
const HEAVY: u16 = 2;
const DOUBLE: u16 = 3;
const ROUND: u16 = 4;

// Unicode Box Drawing (U+2500–U+257F), from the Unicode character names.
// One nibble for each of north, east, south, west, from low to high.
// 5 through 10 are light/heavy double, triple, and quadruple dashes.
// Diagonal strokes have no orthogonal representation.
const CONNECTIONS: [u16; 128] = [
    0x1010, 0x2020, 0x0101, 0x0202, 0x7070, 0x8080, 0x0707, 0x0808, // U+2500
    0x9090, 0xa0a0, 0x0909, 0x0a0a, 0x0110, 0x0120, 0x0210, 0x0220, // U+2508
    0x1100, 0x2100, 0x1200, 0x2200, 0x0011, 0x0021, 0x0012, 0x0022, // U+2510
    0x1001, 0x2001, 0x1002, 0x2002, 0x0111, 0x0121, 0x0112, 0x0211, // U+2518
    0x0212, 0x0122, 0x0221, 0x0222, 0x1101, 0x2101, 0x1102, 0x1201, // U+2520
    0x1202, 0x2102, 0x2201, 0x2202, 0x1110, 0x2110, 0x1120, 0x2120, // U+2528
    0x1210, 0x2210, 0x1220, 0x2220, 0x1011, 0x2011, 0x1021, 0x2021, // U+2530
    0x1012, 0x2012, 0x1022, 0x2022, 0x1111, 0x2111, 0x1121, 0x2121, // U+2538
    0x1112, 0x1211, 0x1212, 0x2112, 0x1122, 0x2211, 0x1221, 0x2122, // U+2540
    0x2221, 0x2212, 0x1222, 0x2222, 0x5050, 0x6060, 0x0505, 0x0606, // U+2548
    0x3030, 0x0303, 0x0130, 0x0310, 0x0330, 0x3100, 0x1300, 0x3300, // U+2550
    0x0031, 0x0013, 0x0033, 0x3001, 0x1003, 0x3003, 0x0131, 0x0313, // U+2558
    0x0333, 0x3101, 0x1303, 0x3303, 0x3130, 0x1310, 0x3330, 0x3031, // U+2560
    0x1013, 0x3033, 0x3131, 0x1313, 0x3333, 0x0440, 0x4400, 0x4004, // U+2568
    0x0044, 0x0000, 0x0000, 0x0000, 0x1000, 0x0001, 0x0010, 0x0100, // U+2570
    0x2000, 0x0002, 0x0020, 0x0200, 0x1020, 0x0201, 0x2010, 0x0102, // U+2578
];

impl BorderMerge {
    pub(crate) fn merge(self, previous: char, next: char) -> char {
        if previous == next {
            return next;
        }
        let (Some(previous), Some(next_lines)) = (connections(previous), connections(next)) else {
            return next;
        };
        let merged = (0..4).fold(0, |lines, direction| {
            let mask = 0xf << (direction * 4);
            let incoming = next_lines & mask;
            lines
                | if incoming == 0 {
                    previous & mask
                } else {
                    incoming
                }
        });
        match self {
            Self::Exact => symbol(merged).unwrap_or(next),
            Self::Fuzzy => symbol(merged)
                .or_else(|| fuzzy_symbol(merged, next_lines))
                .unwrap_or(next),
        }
    }
}

fn connections(symbol: char) -> Option<u16> {
    let index = (symbol as u32).checked_sub(FIRST)? as usize;
    CONNECTIONS.get(index).copied().filter(|&lines| lines != 0)
}

fn symbol(lines: u16) -> Option<char> {
    let index = CONNECTIONS
        .iter()
        .position(|&candidate| candidate == lines && lines != 0)?;
    char::from_u32(FIRST + index as u32)
}

fn map_weights(lines: u16, map: impl Fn(u16) -> u16) -> u16 {
    (0..4).fold(0, |result, direction| {
        let shift = direction * 4;
        result | (map((lines >> shift) & 0xf) << shift)
    })
}

fn contains(lines: u16, weight: u16) -> bool {
    (0..4).any(|direction| (lines >> (direction * 4)) & 0xf == weight)
}

fn fuzzy_symbol(lines: u16, incoming: u16) -> Option<char> {
    let lines = map_weights(lines, |weight| match weight {
        ROUND | 5 | 7 | 9 => THIN,
        6 | 8 | 10 => HEAVY,
        other => other,
    });
    let use_double = contains(incoming, DOUBLE);
    let lines = if contains(lines, DOUBLE) && contains(lines, HEAVY) {
        let (from, to) = if use_double {
            (HEAVY, DOUBLE)
        } else {
            (DOUBLE, HEAVY)
        };
        map_weights(lines, |weight| if weight == from { to } else { weight })
    } else {
        lines
    };
    symbol(lines).or_else(|| {
        let (from, to) = if use_double {
            (THIN, DOUBLE)
        } else {
            (DOUBLE, THIN)
        };
        symbol(map_weights(
            lines,
            |weight| if weight == from { to } else { weight },
        ))
    })
}
