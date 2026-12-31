//! Measurements: how they are made, and the lines of a log that say them.

use std::fmt;
use std::str::FromStr;
use std::sync::LazyLock;

use chrono::{Duration, NaiveDateTime};
use rand::{Rng, SeedableRng};
use rand_chacha::ChaCha8Rng;
use rayon::prelude::*;
use regex::Regex;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

use crate::config::{Config, Station};

bitflags::bitflags! {
    /// What is known about a measurement.
    #[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
    pub struct Quality: u8 {
        const ESTIMATED = 1;
        const FROZEN = 1 << 1;
        const REPEATED = 1 << 2;
    }
}

impl Serialize for Quality {
    fn serialize<S: serde::Serializer>(&self, to: S) -> Result<S::Ok, S::Error> {
        bitflags::serde::serialize(self, to)
    }
}

impl<'de> Deserialize<'de> for Quality {
    fn deserialize<D: serde::Deserializer<'de>>(from: D) -> Result<Self, D::Error> {
        bitflags::serde::deserialize(from)
    }
}

pub fn quality(text: &str) -> Result<Quality, String> {
    let found = Quality::from_name(&text.to_uppercase());
    found.ok_or_else(|| format!("no mark has the name {text:?}"))
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Reading {
    pub station: String,
    pub at: NaiveDateTime,
    /// In hundredths of a degree.
    pub value: i32,
    #[serde(default = "Quality::empty", skip_serializing_if = "Quality::is_empty")]
    pub quality: Quality,
}

impl fmt::Display for Reading {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let degrees = f64::from(self.value) / 100.0;
        write!(f, "[{}] {}: {degrees:+.2}", self.at, self.station)?;
        match self.quality.is_empty() {
            true => Ok(()),
            false => write!(f, " ({:?})", self.quality.iter_names().map(|(n, _)| n).collect::<Vec<_>>()),
        }
    }
}

#[derive(Debug, thiserror::Error)]
pub enum LineError {
    #[error("the line has another form")]
    Form,
    #[error("the time {text:?} does not exist")]
    Time {
        text: String,
        #[source]
        why: chrono::ParseError,
    },
    #[error("{value} is below absolute zero")]
    TooCold { value: f64 },
    #[error(transparent)]
    Number(#[from] std::num::ParseFloatError),
}

static LINE: LazyLock<Regex> = LazyLock::new(|| {
    let form = r"(?x)
        ^\s* \[ (?<at> \d{4}-\d\d-\d\d [T\ ] \d\d:\d\d:\d\d ) \]
        \s+ (?<station> \p{Lu} [\p{L}\p{M}'\ -]* | \p{Han}+ ) \s* :
        \s* (?<value> [+-]? \d+ (?: [.,] \d+ )? ) \s* (?: \x{B0}C )? \s* $
    ";
    Regex::new(form).expect("the pattern of a line")
});

impl FromStr for Reading {
    type Err = LineError;

    fn from_str(line: &str) -> Result<Self, LineError> {
        let found = LINE.captures(line).ok_or(LineError::Form)?;
        let text = found["at"].replace(' ', "T");
        let at = match text.parse() {
            Ok(at) => at,
            Err(why) => return Err(LineError::Time { text, why }),
        };
        let value: f64 = found["value"].replace(',', ".").parse()?;
        if value < -273.15 {
            return Err(LineError::TooCold { value });
        }
        Ok(Self {
            station: found["station"].trim_end().to_owned(),
            at,
            value: (value * 100.0).round() as i32,
            quality: Quality::empty(),
        })
    }
}

/// What the station `name` measures: numbers that depend on its name only.
fn of_station(name: &str, station: &Station, config: &Config, count: u32) -> Vec<Reading> {
    let mut random = ChaCha8Rng::from_seed(Sha256::digest(name).into());
    let mut value = station.mean;
    let step = Duration::minutes(config.minutes.into());
    (0..count)
        .map(|i| {
            let change: f64 = random.random_range(-1.0..1.0);
            value += change * station.spread / 8.0 + (station.mean - value) / 16.0;
            let mut quality = Quality::empty();
            quality.set(Quality::ESTIMATED, random.random_ratio(1, 9));
            quality.set(Quality::FROZEN, value < 0.0);
            quality.set(Quality::REPEATED, i % 50 == 49);
            Reading {
                station: name.to_owned(),
                at: config.start + step * i as i32,
                value: (value * 100.0).round() as i32,
                quality,
            }
        })
        .collect()
}

/// What all stations measure, computed by several threads.
pub fn all(config: &Config, count: u32) -> Vec<Vec<Reading>> {
    let stations: Vec<_> = config.stations.iter().collect();
    stations
        .into_par_iter()
        .map(|(name, station)| of_station(name, station, config, count))
        .collect()
}
