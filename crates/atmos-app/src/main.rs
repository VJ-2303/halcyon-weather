extern crate gpui_kit as gpui;

mod app;
mod days;
mod icons;
mod input;
mod menu;
mod network;
mod popover;
mod scene_host;
mod theme;
mod titlebar;
mod toolbar;

use atmos_core::location::current_location;
use atmos_core::scheduler::{fetch_forecast, forecast_line, now_ms, search_places};
use atmos_core::settings::{home_key, kept_for, place_for};
use atmos_core::storage::{load_forecasts, load_state};
use atmos_core::units::system_locale;
use gpui_kit::{px, size, AppContext, Bounds, TaskExt, WindowBounds, WindowOptions};

fn run_print_cli(query: Option<&str>) -> Result<(), String> {
    let state = load_state();
    let forecasts = load_forecasts();
    let here = current_location();
    let locale = system_locale();
    let now = now_ms();

    if let Some(q) = query.filter(|s| !s.trim().is_empty()) {
        let lang: String = locale.chars().take(2).collect();
        let places = search_places(q, &lang)?;
        let place = places
            .into_iter()
            .next()
            .ok_or_else(|| format!("No place called “{}”", q.trim()))?;
        let fc = fetch_forecast(place.lat, place.lon)?;
        println!(
            "{}: {}",
            place.name,
            forecast_line(&fc, &state, &locale, now)
        );
        return Ok(());
    }

    let key = home_key(&state, here.as_ref())
        .ok_or_else(|| "Add a place in Weather first".to_string())?;
    let place = place_for(&key, &state, here.as_ref())
        .ok_or_else(|| "Add a place in Weather first".to_string())?;
    if let Some(entry) = kept_for(&forecasts, Some(&key)) {
        if let Some(fc) = &entry.forecast {
            println!(
                "{}: {}",
                place.name,
                forecast_line(fc, &state, &locale, now)
            );
            return Ok(());
        }
    }
    let fc = fetch_forecast(place.lat, place.lon)?;
    println!(
        "{}: {}",
        place.name,
        forecast_line(&fc, &state, &locale, now)
    );
    Ok(())
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let mut native_decorations = false;
    let mut print_mode = false;
    let mut print_query: Vec<String> = Vec::new();
    for arg in &args {
        if arg == "--native-decorations" {
            native_decorations = true;
        } else if arg == "--print" {
            print_mode = true;
        } else if print_mode {
            print_query.push(arg.clone());
        }
    }
    if print_mode {
        let q = if print_query.is_empty() {
            None
        } else {
            Some(print_query.join(" "))
        };
        if let Err(err) = run_print_cli(q.as_deref()) {
            eprintln!("{err}");
            std::process::exit(1);
        }
        return;
    }

    gpui_kit::application()
        .with_assets(icons::EmbeddedAssets)
        .run(move |cx| {
            let bounds = Bounds::centered(None, size(px(800.0), px(600.0)), cx);
            let options = WindowOptions {
                window_min_size: Some(size(px(640.0), px(520.0))),
                app_id: Some("atmos-weather".into()),
                window_bounds: Some(WindowBounds::Windowed(bounds)),
                titlebar: if native_decorations {
                    None
                } else {
                    Some(gpui_kit::TitlebarOptions {
                        title: Some("Weather".into()),
                        appears_transparent: true,
                        ..Default::default()
                    })
                },
                window_decorations: if native_decorations {
                    Some(gpui_kit::WindowDecorations::Server)
                } else {
                    Some(gpui_kit::WindowDecorations::Client)
                },
                ..Default::default()
            };
            cx.open_window(options, move |window, cx| {
                cx.new(|cx| app::WeatherApp::new(native_decorations, window, cx))
            })
            .detach_and_log_err(cx);
            cx.activate(true);
        });
}
