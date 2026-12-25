use std::collections::BTreeMap;

use serde_json::json;

use halcyon_core::forecast::Place;
use halcyon_core::settings::{
    home_key, kept_for, place_for, places_of_value, shown_key, ForecastEntry, HereLocation,
    SavedState, PLACES_MAX,
};

fn london_here() -> HereLocation {
    HereLocation {
        lat: 51.5,
        lon: -0.13,
        label: Some("London".to_string()),
    }
}

fn lisbon() -> Place {
    Place {
        id: "om2267057".to_string(),
        name: "Lisbon".to_string(),
        sub: "Portugal".to_string(),
        country: "PT".to_string(),
        lat: 38.7,
        lon: -9.1,
    }
}

#[test]
fn places_checked_deduped_and_capped() {
    let many: Vec<serde_json::Value> = (0..20)
        .map(|i| json!({ "id": format!("p{i}"), "name": format!("P{i}"), "lat": i, "lon": i }))
        .collect();
    assert_eq!(places_of_value(Some(&json!(many))).len(), PLACES_MAX);

    let lis = json!({ "id": "om2267057", "name": "Lisbon", "sub": "Portugal", "country": "PT", "lat": 38.7, "lon": -9.1 });
    let mixed = json!([
        lis,
        lis,
        { "id": "here", "name": "Lisbon", "lat": 38.7, "lon": -9.1 },
        { "id": "bad", "lat": 200, "lon": 0 },
        null,
    ]);
    assert_eq!(places_of_value(Some(&mixed)), vec![lisbon()]);
    assert!(places_of_value(Some(&json!("nope"))).is_empty());
}

#[test]
fn home_shown_and_kept_match_spec() {
    let here = london_here();
    let state = SavedState {
        places: vec![lisbon()],
        shown: Some("om2267057".to_string()),
        units: None,
    };
    assert_eq!(home_key(&state, Some(&here)).as_deref(), Some("here"));
    assert_eq!(home_key(&state, None).as_deref(), Some("om2267057"));
    assert_eq!(home_key(&SavedState::default(), None), None);

    let resolved_home = place_for("home", &SavedState::default(), Some(&here)).unwrap();
    assert_eq!(resolved_home.key, "here");
    assert_eq!(resolved_home.name, "London");
    assert_eq!(resolved_home.sub, "Your location");
    assert!(resolved_home.here);

    assert_eq!(
        place_for("om2267057", &state, Some(&here)).unwrap().name,
        "Lisbon"
    );
    assert!(place_for("gone", &state, Some(&here)).is_none());
    assert_eq!(shown_key(&state, Some(&here)).as_deref(), Some("om2267057"));

    let empty = SavedState {
        places: vec![],
        shown: Some("om2267057".to_string()),
        units: None,
    };
    assert_eq!(shown_key(&empty, Some(&here)).as_deref(), Some("here"));

    let mut forecasts = BTreeMap::new();
    forecasts.insert(
        "here".to_string(),
        ForecastEntry {
            at: 1.0,
            lat: 51.5,
            lon: -0.13,
            label: "London".into(),
            forecast: None,
            error: None,
            failed_at: None,
        },
    );
    assert_eq!(kept_for(&forecasts, Some("here")).unwrap().at, 1.0);
    assert!(kept_for(&forecasts, Some("missing")).is_none());
}
