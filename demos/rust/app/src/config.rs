//! The settings, in TOML.

use chrono::NaiveDateTime;
use indexmap::IndexMap;
use semver::VersionReq;
use serde::Deserialize;
use url::Url;

pub const DEFAULT: &str = r#"
start = "2026-02-28T23:30:00"
minutes = 7
protocol = ">=1.2, <2"
service = "https://stations.example/v1/data?unit=celsius&lang=en"

[stations."Z\u00FCrich"]
mean = 9.3
spread = 7.5

[stations."Reykjav\u00EDk"]
mean = 5.1
spread = 4.0
version = "1.4.2"

[stations."\u6771\u4EAC"]
mean = 15.8
spread = 8.25

[stations."S\u00E3o Paulo"]
mean = 19.2
spread = 3.5
version = "2.0.0-rc.1"

[stations."Nuuk"]
mean = -1.4
spread = 6.0
"#;

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Config {
    pub start: NaiveDateTime,
    /// The time between two measurements.
    pub minutes: u16,
    pub protocol: VersionReq,
    pub service: Url,
    pub stations: IndexMap<String, Station>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Station {
    pub mean: f64,
    pub spread: f64,
    #[serde(default = "first_version")]
    pub version: semver::Version,
}

fn first_version() -> semver::Version {
    semver::Version::new(1, 2, 0)
}

#[derive(Debug, thiserror::Error)]
pub enum ConfigError {
    #[error("{0}")]
    Syntax(#[from] toml::de::Error),
    #[error("station {name:?} has a negative spread of {spread}")]
    Spread { name: String, spread: f64 },
    #[error("there are no stations")]
    Empty,
}

impl Config {
    pub fn parse(text: &str) -> Result<Self, ConfigError> {
        let config: Self = toml::from_str(text)?;
        if config.stations.is_empty() {
            return Err(ConfigError::Empty);
        }
        for (name, station) in &config.stations {
            if station.spread < 0.0 {
                return Err(ConfigError::Spread {
                    name: name.clone(),
                    spread: station.spread,
                });
            }
        }
        Ok(config)
    }
}
