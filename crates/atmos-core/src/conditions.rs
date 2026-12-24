#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Condition {
    pub text: &'static str,
    pub icon: &'static str,
}

const UNKNOWN: Condition = Condition {
    text: "—",
    icon: "cloudy",
};

fn base_condition(code: i32) -> Condition {
    match code {
        0 => Condition {
            text: "Clear",
            icon: "clear",
        },
        1 => Condition {
            text: "Mostly clear",
            icon: "clear",
        },
        2 => Condition {
            text: "Partly cloudy",
            icon: "partly",
        },
        3 => Condition {
            text: "Overcast",
            icon: "overcast",
        },
        45 => Condition {
            text: "Fog",
            icon: "fog",
        },
        48 => Condition {
            text: "Freezing fog",
            icon: "fog",
        },
        51 => Condition {
            text: "Light drizzle",
            icon: "drizzle",
        },
        53 => Condition {
            text: "Drizzle",
            icon: "drizzle",
        },
        55 => Condition {
            text: "Heavy drizzle",
            icon: "drizzle",
        },
        56 => Condition {
            text: "Freezing drizzle",
            icon: "sleet",
        },
        57 => Condition {
            text: "Heavy freezing drizzle",
            icon: "sleet",
        },
        61 => Condition {
            text: "Light rain",
            icon: "rain",
        },
        63 => Condition {
            text: "Rain",
            icon: "rain",
        },
        65 => Condition {
            text: "Heavy rain",
            icon: "heavy-rain",
        },
        66 => Condition {
            text: "Freezing rain",
            icon: "sleet",
        },
        67 => Condition {
            text: "Heavy freezing rain",
            icon: "sleet",
        },
        71 => Condition {
            text: "Light snow",
            icon: "snow",
        },
        73 => Condition {
            text: "Snow",
            icon: "snow",
        },
        75 => Condition {
            text: "Heavy snow",
            icon: "heavy-snow",
        },
        77 => Condition {
            text: "Snow grains",
            icon: "snow",
        },
        80 => Condition {
            text: "Light showers",
            icon: "showers",
        },
        81 => Condition {
            text: "Showers",
            icon: "showers",
        },
        82 => Condition {
            text: "Heavy showers",
            icon: "heavy-rain",
        },
        85 => Condition {
            text: "Snow showers",
            icon: "snow",
        },
        86 => Condition {
            text: "Heavy snow showers",
            icon: "heavy-snow",
        },
        95 => Condition {
            text: "Thunderstorm",
            icon: "thunder",
        },
        96 => Condition {
            text: "Thunderstorm, hail",
            icon: "hail",
        },
        99 => Condition {
            text: "Thunderstorm, heavy hail",
            icon: "hail",
        },
        _ => UNKNOWN,
    }
}

/// Exact port of `src/conditions.js`: clear, partly cloudy and showers gain a `-night` icon suffix at night.
pub fn condition(code: i32, is_day: bool) -> Condition {
    let known = base_condition(code);
    let icon = if is_day {
        known.icon
    } else {
        match known.icon {
            "clear" => "clear-night",
            "partly" => "partly-night",
            "showers" => "showers-night",
            other => other,
        }
    };
    Condition {
        text: known.text,
        icon,
    }
}
