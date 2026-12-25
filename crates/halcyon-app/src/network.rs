use std::time::{Duration, Instant};

use halcyon_core::scheduler::{fetch_forecast, now_ms, same_place, search_places, FRESH_MS};
use halcyon_core::settings::{place_for, places_of, ResolvedPlace, HERE};
use halcyon_core::storage::save_forecasts;
use gpui_kit::Context;

use crate::app::{WeatherApp, IDLE_MS};

impl WeatherApp {
    pub(crate) fn spawn_periodic_tick(&self, cx: &mut Context<Self>) {
        cx.spawn(async move |this, cx| loop {
            cx.background_executor()
                .timer(Duration::from_secs(60))
                .await;
            let ok = this.update(cx, |app, cx| {
                if app.pick.is_some()
                    && app.popover.is_none()
                    && app.last_input.elapsed().as_millis() as u64 >= IDLE_MS
                {
                    app.pick = None;
                }
                app.sync_day_from_state();
                app.tick_refresh(cx, false);
                cx.notify();
            });
            if ok.is_err() {
                break;
            }
        })
        .detach();
    }

    /// Unified single-place async fetch helper (eliminates duplicate task code).
    fn spawn_fetch(&mut self, place: ResolvedPlace, cx: &mut Context<Self>) {
        if self.in_flight.contains(&place.key) {
            return;
        }
        self.in_flight.push(place.key.clone());
        let pk = place.key;
        let lat = place.lat;
        let lon = place.lon;
        let label = place.name;
        cx.spawn(async move |this, cx| {
            let res = cx
                .background_executor()
                .spawn(async move { fetch_forecast(lat, lon) })
                .await;
            let _ = this.update(cx, |app, cx| {
                app.in_flight.retain(|k| k != &pk);
                let kept = app.forecasts.get(&pk).cloned();
                let entry = match res {
                    Ok(fc) => app
                        .scheduler
                        .record_success(&pk, lat, lon, label, fc, now_ms()),
                    Err(err) => app.scheduler.record_failure(
                        &pk,
                        lat,
                        lon,
                        label,
                        kept.as_ref(),
                        err,
                        now_ms(),
                    ),
                };
                app.forecasts.insert(pk, entry);
                let _ = save_forecasts(&app.forecasts);
                app.sync_day_from_state();
                cx.notify();
            });
        })
        .detach();
    }

    pub(crate) fn tick_refresh(&mut self, cx: &mut Context<Self>, force: bool) {
        if self
            .scheduler
            .prune(&self.state, self.here.as_ref(), &mut self.forecasts)
        {
            let _ = save_forecasts(&self.forecasts);
        }
        let mut keys = Vec::new();
        if self.here.is_some() {
            keys.push(HERE.to_string());
        }
        for p in places_of(&self.state) {
            keys.push(p.id);
        }
        let now = now_ms();
        for key in keys {
            if !self.scheduler.should_fetch(
                &key,
                &self.state,
                self.here.as_ref(),
                &self.forecasts,
                now,
                force,
            ) {
                continue;
            }
            if let Some(place) = place_for(&key, &self.state, self.here.as_ref()) {
                self.spawn_fetch(place, cx);
            }
        }
    }

    pub(crate) fn refresh_key(&mut self, key: &str, force: bool, cx: &mut Context<Self>) {
        let Some(place) = place_for(key, &self.state, self.here.as_ref()) else {
            return;
        };
        if !force {
            if let Some(k) = self.forecasts.get(&place.key) {
                if same_place(k, place.lat, place.lon) && (now_ms() - k.at) < FRESH_MS {
                    return;
                }
            }
        }
        self.spawn_fetch(place, cx);
    }

    pub(crate) fn schedule_search(&mut self, cx: &mut Context<Self>) {
        let Some(pop) = self.popover.as_mut() else {
            return;
        };
        pop.search_gen = pop.search_gen.wrapping_add(1);
        let my_gen = pop.search_gen;
        let words = pop.query.trim().to_string();
        pop.results.clear();
        pop.note = None;
        pop.selected = 0;
        if words.chars().count() < 2 {
            pop.search_at = None;
            return;
        }
        pop.search_at = Some(Instant::now());
        let lang: String = self.locale.chars().take(2).collect();
        cx.spawn(async move |this, cx| {
            cx.background_executor()
                .timer(Duration::from_millis(260))
                .await;
            let still_current = this
                .update(cx, |app, _| {
                    app.popover
                        .as_ref()
                        .map(|p| p.search_gen == my_gen && p.query.trim() == words)
                        .unwrap_or(false)
                })
                .unwrap_or(false);
            if !still_current {
                return;
            }
            let res = cx
                .background_executor()
                .spawn(async move { search_places(&words, &lang) })
                .await;
            let _ = this.update(cx, |app, cx| {
                if let Some(pop) = app.popover.as_mut() {
                    if pop.search_gen == my_gen {
                        pop.results = res.unwrap_or_default();
                        pop.search_at = None;
                        cx.notify();
                    }
                }
            });
        })
        .detach();
    }
}
