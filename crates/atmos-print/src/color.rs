use crate::math::{clamp, js_round, lerp};

pub type Lab = [f64; 3];
pub type Rgb = [u8; 3];
pub type Tone = [f64; 11];

#[derive(Debug, Clone, Copy)]
pub struct InkSet {
    pub lab: [Lab; 5],
    pub rgb: [Rgb; 6],
    pub tone: Tone,
}

#[derive(Debug, Clone, Copy)]
pub struct Stop {
    pub h: f64,
    pub lab: [Lab; 5],
    pub rgb: [Rgb; 6],
    pub tone: Tone,
}

impl Stop {
    pub fn from_set(set: InkSet, h: f64) -> Self {
        Self {
            h,
            lab: set.lab,
            rgb: set.rgb,
            tone: set.tone,
        }
    }
}

#[derive(Debug, Clone, Copy)]
pub struct Palette {
    pub a: [Rgb; 6],
    pub b: [Rgb; 6],
    pub wave: f64,
    pub mix: [Rgb; 5],
    pub tone: Tone,
}

#[inline]
fn to_linear(c: f64) -> f64 {
    if c <= 0.04045 {
        c / 12.92
    } else {
        libm::pow((c + 0.055) / 1.055, 2.4)
    }
}

#[inline]
fn to_gamma(c: f64) -> f64 {
    if c <= 0.0031308 {
        c * 12.92
    } else {
        1.055 * libm::pow(c, 1.0 / 2.4) - 0.055
    }
}

fn parse_hex_byte(s: &str, idx: usize) -> u8 {
    // Never panic on malformed input: out-of-range/non-hex bytes read as 0.
    s.get(idx..idx + 2)
        .and_then(|b| u8::from_str_radix(b, 16).ok())
        .unwrap_or(0)
}

pub fn hex_to_lab(hex: &str) -> Lab {
    let r = to_linear(parse_hex_byte(hex, 0) as f64 / 255.0);
    let g = to_linear(parse_hex_byte(hex, 2) as f64 / 255.0);
    let b = to_linear(parse_hex_byte(hex, 4) as f64 / 255.0);
    let l = libm::cbrt(0.4122214708 * r + 0.5363325363 * g + 0.0514459929 * b);
    let m = libm::cbrt(0.2119034982 * r + 0.6806995451 * g + 0.1073969566 * b);
    let s = libm::cbrt(0.0883024619 * r + 0.2817188376 * g + 0.6299787005 * b);
    [
        0.2104542553 * l + 0.793617785 * m - 0.0040720468 * s,
        1.9779984951 * l - 2.428592205 * m + 0.4505937099 * s,
        0.0259040371 * l + 0.7827717662 * m - 0.808675766 * s,
    ]
}

pub fn lab_to_rgb(lab: Lab) -> Rgb {
    let [cap_l, a, b] = lab;
    let l = {
        let v = cap_l + 0.3963377774 * a + 0.2158037573 * b;
        v * v * v
    };
    let m = {
        let v = cap_l - 0.1055613458 * a - 0.0638541728 * b;
        v * v * v
    };
    let s = {
        let v = cap_l - 0.0894841775 * a - 1.291485548 * b;
        v * v * v
    };
    let ch = |lin: f64| -> u8 {
        js_round(255.0 * clamp(to_gamma(clamp(lin, 0.0, 1.0)), 0.0, 1.0)) as u8
    };
    [
        ch(4.0767416621 * l - 3.3077115913 * m + 0.2309699292 * s),
        ch(-1.2684380046 * l + 2.6097574011 * m - 0.3413193965 * s),
        ch(-0.0041960863 * l - 0.7034186147 * m + 1.707614701 * s),
    ]
}

#[inline]
pub fn mix_lab(a: Lab, b: Lab, t: f64) -> Lab {
    [
        lerp(a[0], b[0], t),
        lerp(a[1], b[1], t),
        lerp(a[2], b[2], t),
    ]
}

pub fn make_inks(hexes: &str, tone: Tone) -> InkSet {
    let parts: Vec<&str> = hexes.split(' ').collect();
    let lab = [
        hex_to_lab(parts[0]),
        hex_to_lab(parts[1]),
        hex_to_lab(parts[2]),
        hex_to_lab(parts[3]),
        hex_to_lab(parts[4]),
    ];
    let ground = lab[4];
    let light = ground[0] > 0.5;
    let shadow = mix_lab(
        ground,
        lab[if light { 1 } else { 0 }],
        if light { 0.26 } else { 0.6 },
    );
    let rgb = [
        lab_to_rgb(lab[0]),
        lab_to_rgb(lab[1]),
        lab_to_rgb(lab[2]),
        lab_to_rgb(lab[3]),
        lab_to_rgb(lab[4]),
        lab_to_rgb(shadow),
    ];
    InkSet { lab, rgb, tone }
}

const NIGHT: &str = "0a1526 17375a 5b8fa8 f7e6b4 14293f";

pub fn clear_day_stops() -> Vec<(f64, InkSet)> {
    vec![
        (
            0.0,
            make_inks(
                NIGHT,
                [0.04, 1.95, 1.75, 0.62, 0.0, 0.06, 0.0, 10.0, 1.1, 1.4, 1.0],
            ),
        ),
        (
            4.2,
            make_inks(
                "0c1a30 1b4268 6a9db3 f8e4b9 1b3850",
                [0.2, 2.0, 1.6, 0.6, 0.03, 0.1, 0.2, 12.0, 1.3, 1.7, 1.0],
            ),
        ),
        (
            5.6,
            make_inks(
                "14233c 2f5d7e e79a86 ffe2bb 6f8796",
                [0.75, 2.15, 1.6, 0.46, 0.05, 0.2, 0.8, 14.0, 1.7, 2.1, 0.8],
            ),
        ),
        (
            7.0,
            make_inks(
                "26304a c5545a f9a47c ffeac4 f5cba9",
                [1.0, 2.3, 1.5, 0.68, 0.1, 0.2, 0.9, 10.0, 2.5, 2.6, 1.1],
            ),
        ),
        (
            8.2,
            make_inks(
                "1c4049 4f9585 f5c389 fff1cb f3dcb0",
                [1.0, 2.45, 1.45, 0.78, 0.1, 0.24, 0.9, 11.0, 2.7, 2.7, 1.0],
            ),
        ),
        (
            9.6,
            make_inks(
                "133e49 168a94 86cfc2 fff2ce f0e4ba",
                [1.0, 2.5, 1.5, 0.95, 0.1, 0.22, 0.8, 10.0, 3.0, 2.7, 1.0],
            ),
        ),
        (
            12.0,
            make_inks(
                "10394c 1576a8 78c4cb fff6da ebe2c0",
                [1.0, 2.4, 1.6, 1.0, 0.05, 0.15, 0.75, 9.0, 3.1, 2.6, 0.9],
            ),
        ),
        (
            15.2,
            make_inks(
                "15414c 1c7f93 8accbd fff3cf ede3bb",
                [1.0, 2.45, 1.55, 0.95, 0.08, 0.2, 0.8, 10.0, 3.0, 2.6, 1.0],
            ),
        ),
        (
            17.7,
            make_inks(
                "1a3138 2c7a74 ecb559 fff1c0 efcf93",
                [1.0, 2.4, 1.3, 0.75, 0.05, 0.15, 0.9, 12.0, 2.5, 2.4, 1.1],
            ),
        ),
        (
            19.0,
            make_inks(
                "2b1a20 a9372b f3923a ffe196 f1b871",
                [1.0, 2.3, 1.3, 0.56, 0.0, 0.12, 1.0, 12.0, 2.3, 2.4, 1.2],
            ),
        ),
        (
            20.3,
            make_inks(
                "141c2e 30506f e07a66 ffd9a2 c98873",
                [0.7, 2.35, 1.7, 0.42, 0.0, 0.08, 0.6, 14.0, 1.6, 2.0, 0.9],
            ),
        ),
        (
            21.5,
            make_inks(
                "0b1628 193b60 5f94ad f9e6b2 172e47",
                [0.08, 2.0, 1.75, 0.62, 0.0, 0.06, 0.0, 10.0, 1.2, 1.5, 1.0],
            ),
        ),
        (
            24.0,
            make_inks(
                NIGHT,
                [0.04, 1.95, 1.75, 0.62, 0.0, 0.06, 0.0, 10.0, 1.1, 1.4, 1.0],
            ),
        ),
    ]
}

pub fn overcast_inks() -> InkSet {
    make_inks(
        "17394a 2b7293 86b9bb fbf0d4 d9d5b9",
        [1.0, 2.3, 1.5, 0.92, 0.05, 0.2, 0.7, 10.0, 2.8, 2.5, 0.8],
    )
}

pub fn wet_inks() -> InkSet {
    make_inks(
        "13222b 35575f 82a39b eae7c8 93a79c",
        [0.8, 1.92, 1.0, 0.66, 0.05, 0.3, 0.3, 10.0, 1.9, 2.0, 0.3],
    )
}

pub fn drying_inks() -> InkSet {
    make_inks(
        "14272c 36625e 9bae86 f3eabd aeb78f",
        [0.85, 2.3, 1.0, 0.72, 0.05, 0.25, 0.5, 12.0, 2.0, 2.0, 0.5],
    )
}

pub fn snowy_inks() -> InkSet {
    make_inks(
        "1a2c40 4b6d8c a9c4d3 fbf8ee cddae2",
        [0.8, 2.1, 1.1, 0.8, 0.12, 0.3, 0.3, 10.0, 2.2, 2.4, 0.3],
    )
}

pub fn foggy_inks() -> InkSet {
    make_inks(
        "22313a 5a757f b3c1bd f4f0df c8cfc8",
        [0.9, 2.2, 1.1, 0.7, 0.12, 0.4, 0.3, 12.0, 2.2, 2.4, 0.3],
    )
}
