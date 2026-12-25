//! Reproducible performance benchmark & bit-exact resampler checksum verifier.
//! Run with: `nice -n 15 cargo run -p halcyon-print --example perf_bench -j 2`
use std::time::Instant;

use halcyon_print::{
    measure, palette_at, resample_print_bgra, resample_print_rgba, Day, DayOptions, FrameState,
    HourSpec, Painter, Resampler, SceneEngine,
};

fn fnv1a64(bytes: &[u8]) -> u64 {
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    for &b in bytes {
        h ^= b as u64;
        h = h.wrapping_mul(0x0100_0000_01b3);
    }
    h
}

fn main() {
    let verify_mode = std::env::args().any(|a| a == "--checksums");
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

    if verify_mode {
        // Compute deterministic resampler checksums on realistic rendered scene pixels.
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
        let mut out = Vec::new();
        for scale in [
            0.5, 0.75, 1.0, 1.25, 1.37, 1.5, 1.75, 2.0, 2.5, 3.0, 3.42, 4.0,
        ] {
            let (w, h) = resample_print_rgba(&rgba, 276, 291, scale, &mut out);
            let hr = fnv1a64(&out);
            let (wb, hb) = resample_print_bgra(&rgba, 276, 291, scale, &mut out);
            let hb_hash = fnv1a64(&out);
            println!("scale={scale:.2} rgba={w}x{h}:{hr:016x} bgra={wb}x{hb}:{hb_hash:016x}");
        }
        return;
    }

    // Benchmark realistic desktop sizes & weather states.
    for (label, w, h, dpr, hour, rain_t) in [
        ("clear_night_944x994", 944.0, 994.0, 1.0, 22.0, 0.0),
        ("cloudy_eve_944x994", 944.0, 994.0, 1.0, 19.0, 0.0),
        ("storm_rain_944x994", 944.0, 994.0, 1.0, 15.0, 0.25),
        ("clear_noon_420x540_dpr1.5", 420.0, 540.0, 1.5, 12.0, 0.0),
        ("wide_fog_1280x720", 1280.0, 720.0, 1.0, 7.5, 0.0),
    ] {
        let layout = measure(w, h, dpr).unwrap();
        let mut scene = SceneEngine::new(layout.cells, layout.up);
        let mut painter = Painter::new(layout.cells, layout.up, layout.rows);
        let p = palette_at(&day, hour);
        let mut rgba = Vec::new();
        let mut bgra = Vec::new();

        let mut resampler = Resampler::new();
        // Warm up (populates `still` cache + `resampler` plan).
        scene.render(
            1,
            &day,
            &p,
            FrameState {
                h: hour,
                t: 0.0,
                rain_t: 0.0,
                flash: 0.0,
                bolt: false,
            },
        );
        painter.paint_rgba(&day, &p, hour, &scene.idx, false, &mut rgba);
        resampler.resample_bgra(&rgba, layout.cells, layout.rows, layout.scale, &mut bgra);

        // Measure 20 frames advancing `t` at 12 Hz (steady-state `moved` path).
        let iters = 20usize;
        let t_scene_start = Instant::now();
        for i in 0..iters {
            scene.render(
                1,
                &day,
                &p,
                FrameState {
                    h: hour,
                    t: (i as f64 + 1.0) / 12.0,
                    rain_t: if rain_t > 0.0 {
                        (i as f64 + 1.0) / 24.0
                    } else {
                        0.0
                    },
                    flash: 0.0,
                    bolt: false,
                },
            );
        }
        let scene_ms = t_scene_start.elapsed().as_secs_f64() * 1000.0 / iters as f64;

        let t_paint_start = Instant::now();
        for _ in 0..iters {
            painter.paint_rgba(&day, &p, hour, &scene.idx, false, &mut rgba);
        }
        let paint_ms = t_paint_start.elapsed().as_secs_f64() * 1000.0 / iters as f64;

        let t_res_start = Instant::now();
        for _ in 0..iters {
            resampler.resample_bgra(&rgba, layout.cells, layout.rows, layout.scale, &mut bgra);
        }
        let res_ms = t_res_start.elapsed().as_secs_f64() * 1000.0 / iters as f64;

        println!(
            "{label:26} ({}x{} -> scale {:.3}): scene={scene_ms:6.2}ms paint={paint_ms:5.2}ms resample={res_ms:6.2}ms total={:6.2}ms",
            layout.cells,
            layout.rows,
            layout.scale,
            scene_ms + paint_ms + res_ms
        );
    }

    // Measure `still` cache miss (hour change) + rain-only 24 Hz fast path (`same && kept_t`).
    let layout = measure(944.0, 994.0, 1.0).unwrap();
    let mut scene = SceneEngine::new(layout.cells, layout.up);
    let mut rain_only_total = 0.0;
    let mut still_miss_total = 0.0;
    for i in 0..10 {
        let h = 15.0;
        let p = palette_at(&day, h);
        let t0 = Instant::now();
        scene.render(
            1,
            &day,
            &p,
            FrameState {
                h,
                t: 0.5,
                rain_t: (i as f64 + 1.0) / 24.0,
                flash: 0.0,
                bolt: false,
            },
        );
        if i > 0 {
            rain_only_total += t0.elapsed().as_secs_f64() * 1000.0;
        }
    }
    for i in 0..10 {
        let h = 10.0 + i as f64 * 0.5;
        let p = palette_at(&day, h);
        let t0 = Instant::now();
        scene.render(
            1,
            &day,
            &p,
            FrameState {
                h,
                t: 0.5,
                rain_t: 0.0,
                flash: 0.0,
                bolt: false,
            },
        );
        still_miss_total += t0.elapsed().as_secs_f64() * 1000.0;
    }
    println!(
        "extra_paths (944x994):     rain_only={:.2}ms still_miss={:.2}ms",
        rain_only_total / 9.0,
        still_miss_total / 10.0
    );
}
