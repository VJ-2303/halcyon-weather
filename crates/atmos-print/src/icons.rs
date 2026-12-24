use crate::math::js_round;

pub const GRID: usize = 16;
pub const SELF_LIT: &str = "MNOPYZK";
const NIGHT: [f64; 3] = [0.82, 0.86, 1.0];

pub const ICON_NAMES: &[&str] = &[
    "clear",
    "clear-night",
    "partly",
    "partly-night",
    "cloudy",
    "overcast",
    "fog",
    "drizzle",
    "rain",
    "heavy-rain",
    "showers",
    "showers-night",
    "sleet",
    "snow",
    "heavy-snow",
    "thunder",
    "hail",
];

pub fn palette_rgb(letter: char) -> Option<[u8; 3]> {
    match letter {
        'A' => Some([244, 246, 249]),
        'B' => Some([216, 220, 228]),
        'C' => Some([182, 188, 200]),
        'D' => Some([141, 148, 164]),
        'E' => Some([104, 110, 127]),
        'a' => Some([198, 202, 212]),
        'b' => Some([168, 173, 186]),
        'c' => Some([137, 143, 159]),
        'd' => Some([106, 112, 129]),
        'F' => Some([196, 222, 252]),
        'G' => Some([146, 188, 240]),
        'H' => Some([104, 152, 222]),
        'I' => Some([72, 116, 190]),
        'J' => Some([52, 86, 152]),
        'f' => Some([250, 252, 255]),
        'g' => Some([224, 236, 252]),
        'h' => Some([192, 212, 240]),
        'i' => Some([152, 178, 220]),
        'j' => Some([116, 142, 192]),
        'k' => Some([172, 170, 200]),
        'l' => Some([136, 132, 170]),
        'm' => Some([106, 101, 142]),
        'n' => Some([79, 74, 114]),
        'o' => Some([57, 52, 88]),
        'S' => Some([255, 247, 176]),
        'T' => Some([255, 206, 64]),
        'U' => Some([255, 152, 36]),
        'V' => Some([238, 108, 24]),
        'M' => Some([255, 249, 220]),
        'N' => Some([242, 228, 176]),
        'O' => Some([198, 180, 130]),
        'P' => Some([255, 244, 204]),
        'R' => Some([150, 218, 255]),
        'Q' => Some([62, 150, 240]),
        'W' => Some([255, 255, 255]),
        'X' => Some([190, 214, 245]),
        'Y' => Some([255, 250, 190]),
        'Z' => Some([255, 214, 50]),
        'K' => Some([240, 150, 20]),
        _ => None,
    }
}

pub fn colour_of(letter: char, night: bool) -> Option<[u8; 3]> {
    let day = palette_rgb(letter)?;
    if !night || SELF_LIT.contains(letter) {
        return Some(day);
    }
    Some([
        js_round((day[0] as f64 * NIGHT[0]).min(255.0)) as u8,
        js_round((day[1] as f64 * NIGHT[1]).min(255.0)) as u8,
        js_round((day[2] as f64 * NIGHT[2]).min(255.0)) as u8,
    ])
}

pub fn colour_hex(letter: char, night: bool) -> Option<String> {
    let [r, g, b] = colour_of(letter, night)?;
    Some(format!("#{r:02x}{g:02x}{b:02x}"))
}

pub fn icon_grid(name: &str) -> &'static [&'static str; 16] {
    match name {
        "clear" => &[
            "................",
            ".......UU.......",
            ".......TT.......",
            "..U..........U..",
            "...T..TTTT..T...",
            ".....TSSTTT.....",
            "....TSSSTTTU....",
            "UT..TSSTTTTU..TU",
            "UT..TTTTTTUU..TU",
            "....TTTTTUUU....",
            ".....TTUUUV.....",
            "...T..UUVV..T...",
            "..U..........U..",
            ".......TT.......",
            ".......UU.......",
            "................",
        ],
        "clear-night" => &[
            "................",
            "................",
            "......MNN.......",
            ".....MNO....P...",
            "....MNO.........",
            "...MNNO.........",
            "...MNNO.........",
            "..MNNNO.........",
            "..MNNNO.......P.",
            "..MNNNNO........",
            "...MNNNNO.......",
            "...MNNNNNOOO....",
            "....MMNNNNNP....",
            "......NNNN......",
            "................",
            "................",
        ],
        "partly" => &[
            "................",
            "....U..U........",
            "..U.TTTT.U......",
            "...TSSTTT.......",
            ".UTSSTTTTU......",
            ".UTSTTTTU.......",
            "..TTTTTUU.AAA...",
            ".U.TUAAV.ABBBB..",
            "....ABBAABBBBBC.",
            "...ABBBBBBBBBBCC",
            "...BBBBBBBBBBBCD",
            "...CCCCCCCCCCDDD",
            "....DDDDDDDDDDD.",
            ".....EEEEEEEEE..",
            "................",
            "................",
        ],
        "partly-night" => &[
            "................",
            "....MN..........",
            "...MNO.....P....",
            "..MNO...........",
            "..MNO...........",
            "..MNNO..O.......",
            "...MNNOO..AAA...",
            "....NAA..ABBBB..",
            "....ABBAABBBBBC.",
            "...ABBBBBBBBBBCC",
            "...BBBBBBBBBBBCD",
            "...CCCCCCCCCCDDD",
            "....DDDDDDDDDDD.",
            ".....EEEEEEEEE..",
            "................",
            "................",
        ],
        "overcast" => &[
            "................",
            "................",
            "..........aaa...",
            "........aabbbb..",
            "......aabbbbbbc.",
            ".....abbbbbbbbcc",
            "....abbbAAAbbbcd",
            "...AAccABBBBcddd",
            "..ABBAABBBBBCdd.",
            ".ABBBBBBBBBBCC..",
            ".BBBBBBBBBBBCD..",
            ".CCCCCCCCCCDDD..",
            "..DDDDDDDDDDD...",
            "...EEEEEEEEE....",
            "................",
            "................",
        ],
        "fog" => &[
            "................",
            ".........AAA....",
            "....AA..ABBBB...",
            "...ABBAABBBBBC..",
            "..ABBBBBBBBBBCC.",
            "..BBBBBBBBBBBCD.",
            "..CCCCCCCCCCDDD.",
            "...DDDDDDDDDDD..",
            "....EEEEEEEEE...",
            "................",
            "..B.BBBBBBBB....",
            "................",
            ".C.CCCCCCCCCCC..",
            "................",
            "..D.DDDDDDDD.D..",
            "................",
        ],
        "drizzle" => &[
            "................",
            "................",
            "................",
            "........FFF.....",
            "...FF..FGGGG....",
            "..FGGFFGGGGGH...",
            ".FGGGGGGGGGGHH..",
            ".GGGGGGGGGGGHI..",
            ".HHHHHHHHHHIII..",
            "..IIIIIIIIIII...",
            "...JJJJJJJJJ....",
            "...........R....",
            "....R......Q....",
            "....Q...R.......",
            "........Q.......",
            "................",
        ],
        "rain" => &[
            "................",
            "................",
            "........FFF.....",
            "...FF..FGGGG....",
            "..FGGFFGGGGGH...",
            ".FGGGGGGGGGGHH..",
            ".GGGGGGGGGGGHI..",
            ".HHHHHHHHHHIII..",
            "..IIIIIIIIIII...",
            "...JJJJJJJJJ....",
            "................",
            "....R.....R.....",
            "...RQ..R.RQ..R..",
            "...Q..RQ.Q..RQ..",
            ".....RQ....RQ...",
            "....RQ....RQ....",
        ],
        "heavy-rain" => &[
            "................",
            "........FFF.....",
            "...FF..FGGGG....",
            "..FGGFFGGGGGH...",
            ".FGGGGGGGGGGHH..",
            ".GGGGGGGGGGGHI..",
            ".HHHHHHHHHHIII..",
            "..IIIIIIIIIII...",
            "...JJJJJJJJJ....",
            "................",
            "...R.....R......",
            "..RQ..R.RQ..R...",
            "..Q..RQ.Q..RQ...",
            "....RQ....RQ....",
            "...RQ..R.RQ..R..",
            "...Q..RQ.Q..RQ..",
        ],
        "showers" => &[
            ".........U..U...",
            ".......U.TTTT.U.",
            "........TSSTTT..",
            "......UTFFFTTTU.",
            "...FF.UFGGGGTU..",
            "..FGGFFGGGGGHU..",
            ".FGGGGGGGGGGHHU.",
            ".GGGGGGGGGGGHI..",
            ".HHHHHHHHHHIII..",
            "..IIIIIIIIIII...",
            "...JJJJJJJJJ....",
            "................",
            ".....R.....R....",
            "....RQ..R.RQ....",
            "....Q..RQ.Q.....",
            ".......Q........",
        ],
        "showers-night" => &[
            "..........MN....",
            ".........MNO....",
            "........MNO.....",
            "........FFF.....",
            "...FF..FGGGG..O.",
            "..FGGFFGGGGGHO..",
            ".FGGGGGGGGGGHH..",
            ".GGGGGGGGGGGHI..",
            ".HHHHHHHHHHIII..",
            "..IIIIIIIIIII...",
            "...JJJJJJJJJ....",
            "................",
            ".....R.....R....",
            "....RQ..R.RQ....",
            "....Q..RQ.Q.....",
            ".......Q........",
        ],
        "sleet" => &[
            "................",
            "................",
            "........FFF.....",
            "...FF..FGGGG....",
            "..FGGFFGGGGGH...",
            ".FGGGGGGGGGGHH..",
            ".GGGGGGGGGGGHI..",
            ".HHHHHHHHHHIII..",
            "..IIIIIIIIIII...",
            "...JJJJJJJJJ....",
            "................",
            "....R......R....",
            "...RQ..W..RQ....",
            "...Q..WXW.Q.W...",
            ".......W...WXW..",
            "............W...",
        ],
        "snow" => &[
            "................",
            "................",
            "........fff.....",
            "...ff..fgggg....",
            "..fggffgggggh...",
            ".fgggggggggghh..",
            ".ggggggggggghi..",
            ".hhhhhhhhhhiii..",
            "..iiiiiiiiiii...",
            "...jjjjjjjjj....",
            "................",
            "...W.......W....",
            "..WXW.....WXW...",
            "...W...W...W....",
            "......WXW....W..",
            "....W..W........",
        ],
        "heavy-snow" => &[
            "................",
            "........fff.....",
            "...ff..fgggg....",
            "..fggffgggggh...",
            ".fgggggggggghh..",
            ".ggggggggggghi..",
            ".hhhhhhhhhhiii..",
            "..iiiiiiiiiii...",
            "...jjjjjjjjj....",
            "................",
            "..W.......W..W..",
            ".WXW.....WXW....",
            "..W...W...W.....",
            ".....WXW.....W..",
            "...W..W.....WXW.",
            "........W....W..",
        ],
        "thunder" => &[
            "................",
            "........kkk.....",
            "...kk..kllll....",
            "..kllkklllllm...",
            ".kllllllllllmm..",
            ".lllllllllllmn..",
            ".mmmmmmmmmmnnn..",
            "..nnnnnnnnnnn...",
            "...ooooooYZo....",
            "........YZ......",
            ".......YZ.......",
            "...R..YZZZZ.R...",
            "..RQ....ZK.RQ...",
            "..Q....ZK..Q....",
            ".......K........",
            "................",
        ],
        "hail" => &[
            "................",
            "................",
            "........kkk.....",
            "...kk..kllll....",
            "..kllkklllllm...",
            ".kllllllllllmm..",
            ".lllllllllllmn..",
            ".mmmmmmmmmmnnn..",
            "..nnnnnnnnnnn...",
            "...ooooooooo....",
            "................",
            "...WX......WX...",
            "...XX......XX...",
            ".......WX.......",
            ".....W.XX...W...",
            "................",
        ],
        _ => &[
            "................",
            "................",
            "................",
            "................",
            "........AAAA....",
            "...AA..ABBBBB...",
            "..ABBAABBBBBBC..",
            ".ABBBBBBBBBBBCC.",
            ".ABBBBBBBBBBBBCC",
            ".BBBBBBBBBBBBCCD",
            ".CCCCCCCCCCCCDDD",
            "..DDDDDDDDDDDDD.",
            "...EEEEEEEEEEE..",
            "................",
            "................",
            "................",
        ],
    }
}

/// Returns the luminance-quantized ink bucket (1, 2, or 3) for every cell of `name` (`0` = empty).
/// Matches `src/ui/pixel-icons.js:inkIcon`.
pub fn ink_icon_grid(name: &str) -> [u8; GRID * GRID] {
    let mut out = [0u8; GRID * GRID];
    let grid = icon_grid(name);
    for (y, row) in grid.iter().enumerate() {
        for (x, ch) in row.chars().enumerate() {
            if ch == '.' {
                continue;
            }
            if let Some([r, g, b]) = palette_rgb(ch) {
                let light = 0.3 * r as f64 + 0.59 * g as f64 + 0.11 * b as f64;
                out[y * GRID + x] = if light > 185.0 {
                    3
                } else if light > 120.0 {
                    2
                } else {
                    1
                };
            }
        }
    }
    out
}

/// Returns the full-color BGRA 16×16 pixel buffer for `name` (by day or night).
pub fn pixel_icon_bgra(name: &str, night: bool) -> [u8; GRID * GRID * 4] {
    let mut out = [0u8; GRID * GRID * 4];
    for (y, row) in icon_grid(name).iter().enumerate() {
        for (x, ch) in row.chars().enumerate() {
            if ch == '.' {
                continue;
            }
            if let Some([r, g, b]) = colour_of(ch, night) {
                let i = (y * GRID + x) * 4;
                out[i] = b;
                out[i + 1] = g;
                out[i + 2] = r;
                out[i + 3] = 255;
            }
        }
    }
    out
}

/// Exact port of `src/ui/pixel-icons.js:pixelIconSize`.
pub fn pixel_icon_size(dpr: f64) -> f64 {
    let ratio = if dpr.is_finite() && dpr > 0.0 {
        dpr
    } else {
        1.0
    };
    (GRID as f64 * js_round((24.0 * ratio) / GRID as f64).max(1.0)) / ratio
}
