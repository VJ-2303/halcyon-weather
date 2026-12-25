use halcyon_print::{
    palette_at, resample_print_bgra, resample_print_rgba, Day, DayOptions, FrameState, HourSpec,
    Painter, SceneEngine,
};

fn fnv1a64(bytes: &[u8]) -> u64 {
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    for &b in bytes {
        h ^= b as u64;
        h = h.wrapping_mul(0x0100_0000_01b3);
    }
    h
}

/// Frozen bit-exact checksums captured at tag `baseline-pre-polish` (commit ecb62c8).
/// Any optimization to `resampler.rs` or `painter.rs` MUST keep all 24 hashes identical.
#[test]
fn resampler_matches_baseline_zero_byte_diff() {
    let hourly: Vec<HourSpec> = (0..25)
        .map(|i| match i {
            14..=16 => HourSpec::new(Some(14.0), "storm", Some(1.0)),
            10..=12 => HourSpec::new(Some(12.0), "rain", Some(0.75)),
            6..=8 => HourSpec::new(Some(7.0), "fog", Some(0.9)),
            _ => HourSpec::new(Some(10.0), "clear", None),
        })
        .collect();
    let day = Day::new(
        &hourly,
        DayOptions {
            sunrise: Some(6.5),
            sunset: Some(19.5),
            from: 24.0,
            snowed: 0.0,
        },
    );
    let mut scene = SceneEngine::new(276, 75);
    let mut painter = Painter::new(276, 75, 291);
    let p = palette_at(&day, 14.5);
    scene.render(
        1,
        &day,
        &p,
        FrameState {
            h: 14.5,
            t: 0.5,
            rain_t: 0.25,
            flash: 0.0,
            bolt: false,
        },
    );
    let mut rgba = Vec::new();
    painter.paint_rgba(&day, &p, 14.5, &scene.idx, false, &mut rgba);

    const EXPECTED: &[(f64, usize, usize, u64, u64)] = &[
        (0.50, 138, 146, 0x4ef4_b22b_9a11_afec, 0xba49_14e5_c68a_d8cc),
        (0.75, 207, 218, 0x7ad9_70a0_de2c_6be6, 0xcaba_910d_d5be_7a3e),
        (1.00, 276, 291, 0x5b0b_b043_00f5_6aa3, 0x77dd_d6b4_12b1_7093),
        (1.25, 345, 364, 0x4af1_5d65_df7f_fc45, 0x6701_ae18_6373_54e1),
        (1.37, 378, 399, 0x9e40_6edc_f5b2_b288, 0xa041_3ad4_41d4_f5e0),
        (1.50, 414, 437, 0x5831_f0ba_4284_b8cb, 0x9c27_7a08_6509_7dab),
        (1.75, 483, 509, 0x3473_55c4_9748_0ebb, 0x1902_4c42_57df_f473),
        (2.00, 552, 582, 0x95d9_74c0_8586_fa35, 0x0b4f_cd4a_04d0_16d5),
        (2.50, 690, 728, 0xd3bb_4b3a_fe45_c9a2, 0x0098_a072_280d_f9b2),
        (3.00, 828, 873, 0xe17e_285a_46a5_281f, 0x57fe_4dd3_b2e0_256f),
        (3.42, 944, 995, 0xbbea_0dad_f9ee_f720, 0xb7d3_4671_b46d_0e24),
        (
            4.00,
            1104,
            1164,
            0x1f12_1b22_4072_45e5,
            0xfc9d_3b1e_64eb_9965,
        ),
    ];

    let mut out = Vec::new();
    for &(scale, ew, eh, exp_rgba, exp_bgra) in EXPECTED {
        let (w, h) = resample_print_rgba(&rgba, 276, 291, scale, &mut out);
        assert_eq!((w, h), (ew, eh), "scale {scale} rgba dims");
        assert_eq!(fnv1a64(&out), exp_rgba, "scale {scale} rgba checksum");

        let (wb, hb) = resample_print_bgra(&rgba, 276, 291, scale, &mut out);
        assert_eq!((wb, hb), (ew, eh), "scale {scale} bgra dims");
        assert_eq!(fnv1a64(&out), exp_bgra, "scale {scale} bgra checksum");
    }
}
