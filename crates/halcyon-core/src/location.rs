use crate::settings::HereLocation;

/// Optional GeoClue2 D-Bus location lookup. Returns `None` when disabled or unavailable.
pub fn current_location() -> Option<HereLocation> {
    #[cfg(feature = "geoclue")]
    {
        return geoclue_query();
    }
    #[cfg(not(feature = "geoclue"))]
    {
        None
    }
}

#[cfg(feature = "geoclue")]
fn geoclue_query() -> Option<HereLocation> {
    use zbus::blocking::Connection;
    use zbus::zvariant::OwnedObjectPath;

    let conn = Connection::system().ok()?;
    let client_path: OwnedObjectPath = conn
        .call_method(
            Some("org.freedesktop.GeoClue2"),
            "/org/freedesktop/GeoClue2/Manager",
            Some("org.freedesktop.GeoClue2.Manager"),
            "GetClient",
            &(),
        )
        .ok()?
        .body()
        .deserialize()
        .ok()?;
    let _ = conn.call_method(
        Some("org.freedesktop.GeoClue2"),
        client_path.as_str(),
        Some("org.freedesktop.DBus.Properties"),
        "Set",
        &(
            "org.freedesktop.GeoClue2.Client",
            "DesktopId",
            zbus::zvariant::Value::from("halcyon-weather"),
        ),
    );
    let _ = conn.call_method(
        Some("org.freedesktop.GeoClue2"),
        client_path.as_str(),
        Some("org.freedesktop.GeoClue2.Client"),
        "Start",
        &(),
    );
    let loc_path: OwnedObjectPath = conn
        .call_method(
            Some("org.freedesktop.GeoClue2"),
            client_path.as_str(),
            Some("org.freedesktop.DBus.Properties"),
            "Get",
            &("org.freedesktop.GeoClue2.Client", "Location"),
        )
        .ok()?
        .body()
        .deserialize::<zbus::zvariant::OwnedValue>()
        .ok()?
        .try_into()
        .ok()?;
    if loc_path.as_str() == "/" {
        return None;
    }
    let lat: f64 = conn
        .call_method(
            Some("org.freedesktop.GeoClue2"),
            loc_path.as_str(),
            Some("org.freedesktop.DBus.Properties"),
            "Get",
            &("org.freedesktop.GeoClue2.Location", "Latitude"),
        )
        .ok()?
        .body()
        .deserialize::<zbus::zvariant::OwnedValue>()
        .ok()?
        .try_into()
        .ok()?;
    let lon: f64 = conn
        .call_method(
            Some("org.freedesktop.GeoClue2"),
            loc_path.as_str(),
            Some("org.freedesktop.DBus.Properties"),
            "Get",
            &("org.freedesktop.GeoClue2.Location", "Longitude"),
        )
        .ok()?
        .body()
        .deserialize::<zbus::zvariant::OwnedValue>()
        .ok()?
        .try_into()
        .ok()?;
    Some(HereLocation {
        lat,
        lon,
        label: Some("Your location".to_string()),
    })
}
