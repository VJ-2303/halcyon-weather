use std::collections::HashSet;

use halcyon_print::{
    colour_of, icon_grid, measure, palette_at, pixel_icon_size, resample_print, Day, DayOptions,
    FrameState, HourSpec, Painter, SceneEngine, GRID, ICON_NAMES, LAND,
};

#[test]
fn scene_any_width_light_and_determinism() {
    let hours: Vec<HourSpec> = (0..25)
        .map(|_| HourSpec::new(Some(5.0), "clear", None))
        .collect();
    let day = Day::new(
        &hours,
        DayOptions {
            sunrise: Some(8.4),
            sunset: Some(15.9),
            ..Default::default()
        },
    );
    let mean = |a: &[u8]| a.iter().map(|&v| v as f64).sum::<f64>() / a.len() as f64;

    for (cells, up) in [(276, 0), (276, 200), (500, 0), (900, 40)] {
        let mut s = SceneEngine::new(cells, up);
        let p_noon = palette_at(&day, 12.0);
        s.render(
            1,
            &day,
            &p_noon,
            FrameState {
                h: 12.0,
                t: 0.0,
                rain_t: 0.0,
                flash: 0.0,
                bolt: false,
            },
        );
        let noon = s.idx.clone();
        assert_eq!(noon.len(), cells * (LAND + up));
        assert!(noon.iter().all(|&k| k <= 3));

        let p_night = palette_at(&day, 23.0);
        s.render(
            1,
            &day,
            &p_night,
            FrameState {
                h: 23.0,
                t: 0.0,
                rain_t: 0.0,
                flash: 0.0,
                bolt: false,
            },
        );
        let night = s.idx.clone();
        assert!(mean(&noon) > mean(&night) + 0.4);

        s.render(
            1,
            &day,
            &p_noon,
            FrameState {
                h: 12.0,
                t: 0.0,
                rain_t: 0.0,
                flash: 0.0,
                bolt: false,
            },
        );
        assert_eq!(s.idx, noon);

        for x in [0, cells - 1] {
            let unique: HashSet<u8> = (0..(LAND + up)).map(|y| noon[y * cells + x]).collect();
            assert!(unique.len() > 2, "{cells}: column {x}");
        }
    }
}

#[test]
fn icons_match_color_and_dpr_contracts() {
    for &name in ICON_NAMES {
        let grid = icon_grid(name);
        assert_eq!(grid.len(), GRID);
        assert!(grid.iter().all(|r| r.len() == GRID));
        let drawn = grid
            .iter()
            .flat_map(|r| r.chars())
            .filter(|&c| c != '.')
            .count();
        assert!(
            drawn > 40 && drawn < GRID * GRID * 6 / 10,
            "{name}: {drawn}"
        );
        assert!(grid
            .iter()
            .flat_map(|r| r.chars())
            .all(|c| c == '.' || colour_of(c, false).is_some()));
    }

    let mean_rgb = |name: &str| {
        let (mut sr, mut sg, mut sb, mut n) = (0.0, 0.0, 0.0, 0.0);
        for row in icon_grid(name) {
            for ch in row.chars().filter(|&c| c != '.') {
                let [r, g, b] = colour_of(ch, false).unwrap();
                sr += r as f64;
                sg += g as f64;
                sb += b as f64;
                n += 1.0;
            }
        }
        (sr / n, sg / n, sb / n)
    };
    let (sr, _, sb) = mean_rgb("clear");
    let (rr, _, rb) = mean_rgb("rain");
    let (cr, _, cb) = mean_rgb("cloudy");
    assert!(sr - sb > 120.0);
    assert!(rb - rr > 60.0);
    assert!((cb - cr).abs() < 20.0);

    for dpr in [1.0, 1.25, 1.5, 2.0, 2.5] {
        let per_px = (pixel_icon_size(dpr) * dpr) / GRID as f64;
        assert!((per_px - per_px.round()).abs() < 1e-9 && per_px >= 1.0);
    }
    assert_eq!(pixel_icon_size(1.25), 25.6);
}

#[test]
fn resampler_bgra_and_integer_and_fractional() {
    // Source: 2×2 RGBA pixels (red, green, blue, white)
    let src: Vec<u32> = vec![
        0xFF00_00FF, // R=255, G=0, B=0, A=255
        0xFF00_FF00, // G=255
        0xFFFF_0000, // B=255
        0xFFFF_FFFF, // white
    ];
    let mut out_rgba = Vec::new();
    let (w, h) = resample_print::<false>(&src, 2, 2, 2.0, &mut out_rgba);
    assert_eq!((w, h), (4, 4));
    assert_eq!(&out_rgba[0..4], &[255, 0, 0, 255]); // RGBA red

    let mut out_bgra = Vec::new();
    let (wb, hb) = resample_print::<true>(&src, 2, 2, 2.0, &mut out_bgra);
    assert_eq!((wb, hb), (4, 4));
    assert_eq!(&out_bgra[0..4], &[0, 0, 255, 255]); // BGRA red

    // Fractional scale (1.5): no dropped pixels, valid dimensions
    let (wf, hf) = resample_print::<true>(&src, 2, 2, 1.5, &mut out_bgra);
    assert_eq!((wf, hf), (3, 3));
    assert_eq!(out_bgra.len(), 3 * 3 * 4);

    // Downscale (< 1.0): averages all pixels cleanly
    let (wd, hd) = resample_print::<false>(&src, 2, 2, 0.5, &mut out_rgba);
    assert_eq!((wd, hd), (1, 1));
    assert_eq!(out_rgba[0], 128); // avg(255, 0, 0, 255) = 127.5 -> 128
    assert_eq!(out_rgba[1], 128);
    assert_eq!(out_rgba[2], 128);
    assert_eq!(out_rgba[3], 255);

    // Check layout measure math
    let m = measure(420.0, 540.0, 1.25).unwrap();
    assert!(m.cells >= 276 && m.cells <= 900);
    assert!(m.rows >= m.up + LAND);
    assert!(m.days_height_px <= 240.0);

    // Also make sure Painter compiles cleanly in test context
    let _ = Painter::new(276, 0, 266);
}
