//! What the readings say about each station.

use std::fmt::Write;

use chrono::{NaiveDate, NaiveDateTime};
use crossbeam_channel::unbounded;
use indexmap::IndexMap;
use itertools::Itertools;
use parking_lot::Mutex;
use serde::Serialize;
use unicode_segmentation::UnicodeSegmentation;

use crate::config::Config;
use crate::measure::{Quality, Reading};
use crate::network::Received;

#[derive(Debug, Serialize)]
pub struct Summary {
    host: String,
    query: IndexMap<String, String>,
    from: Option<NaiveDateTime>,
    to: Option<NaiveDateTime>,
    left_out: usize,
    stations: IndexMap<String, Station>,
}

#[derive(Debug, Clone, Serialize)]
struct Station {
    count: usize,
    messages: u32,
    lowest: f64,
    median: f64,
    mean: f64,
    highest: f64,
    /// The mean of each day.
    days: IndexMap<NaiveDate, f64>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    longest_frost: Vec<Reading>,
}

fn degrees(hundredths: f64) -> f64 {
    hundredths.round() / 100.0
}

fn mean(values: impl Iterator<Item = i32>) -> f64 {
    let (count, sum) = values.fold((0u32, 0i64), |(n, sum), v| (n + 1, sum + i64::from(v)));
    degrees(sum as f64 / f64::from(count.max(1)))
}

impl Station {
    fn of(readings: &[&Reading], messages: u32) -> Self {
        let sorted = readings.iter().map(|r| r.value).sorted_unstable().collect_vec();
        let middle = sorted.len() / 2;
        let median = match sorted.len() % 2 {
            0 => f64::from(sorted[middle - 1] + sorted[middle]) / 2.0,
            _ => f64::from(sorted[middle]),
        };
        let days = readings.iter().chunk_by(|r| r.at.date());
        let days = days.into_iter().map(|(day, of_day)| (day, mean(of_day.map(|r| r.value))));
        let frost = readings.iter().chunk_by(|r| r.quality.contains(Quality::FROZEN));
        let frosts = frost.into_iter().filter(|(is_frozen, _)| *is_frozen);
        let longest = frosts.map(|(_, run)| run.copied().collect_vec()).max_by_key(Vec::len);
        let ends = longest.iter().flat_map(|run| run.iter().take(1).chain(run.iter().skip(1).last()));
        Self {
            count: readings.len(),
            messages,
            lowest: degrees(sorted[0].into()),
            median: degrees(median),
            mean: mean(sorted.iter().copied()),
            highest: degrees(sorted[sorted.len() - 1].into()),
            days: days.collect(),
            longest_frost: ends.map(|&r| r.clone()).collect(),
        }
    }
}

impl Summary {
    pub fn of(config: &Config, received: &Received, without: Vec<Quality>) -> Self {
        let excluded = without.into_iter().fold(Quality::empty(), |all, q| all | q);
        let (left_out, kept): (Vec<_>, Vec<_>) =
            received.readings.iter().partition(|r| r.quality.intersects(excluded));
        let by_station = kept.iter().copied().into_group_map_by(|r| r.station.as_str());
        // Some threads take the stations from a channel.
        let (to, from) = unbounded();
        let done = Mutex::new(IndexMap::new());
        std::thread::scope(|scope| {
            for _ in 0..3 {
                let (from, done) = (from.clone(), &done);
                scope.spawn(move || {
                    for (name, readings) in from {
                        let readings: &Vec<&Reading> = readings;
                        let messages = received.traffic.get(name).map_or(0, |t| t.0);
                        let station = Station::of(readings, messages);
                        done.lock().insert(String::from(name), station);
                    }
                });
            }
            for (name, readings) in &by_station {
                to.send((*name, readings)).expect("a thread waits");
            }
            drop((to, from));
        });
        let mut stations = done.into_inner();
        stations.sort_by(|a, x, b, y| x.mean.total_cmp(&y.mean).then_with(|| a.cmp(b)));
        let times = kept.iter().map(|r| r.at).minmax().into_option();
        let query = config.service.query_pairs().map(|(k, v)| (k.into(), v.into()));
        Self {
            host: config.service.host_str().unwrap_or_default().to_owned(),
            query: query.collect(),
            from: times.map(|t| t.0),
            to: times.map(|t| t.1),
            left_out: left_out.len(),
            stations,
        }
    }

    pub fn table(&self) -> String {
        let width = |s: &str| s.graphemes(true).map(|g| if g > "\u{1100}" { 2 } else { 1 }).sum();
        let widest = self.stations.keys().map(|s| width(s)).max().unwrap_or(0usize);
        let mut out = String::new();
        let query = self.query.iter().map(|(k, v)| format!("{k}={v}")).join(", ");
        writeln!(out, "{} ({query})", self.host).unwrap();
        if let (Some(from), Some(to)) = (self.from, self.to) {
            let hours = (to - from).num_minutes() as f64 / 60.0;
            writeln!(out, "{from} to {to}, {hours:.1} hours").unwrap();
        }
        let titles = ["count", "lowest", "median", "mean", "highest"];
        writeln!(out, "{:widest$} {:>8}", "", titles.iter().format(" ")).unwrap();
        for (name, s) in &self.stations {
            let pad = " ".repeat(widest - width(name));
            let values = [s.lowest, s.median, s.mean, s.highest];
            let values = values.iter().format_with("", |v, f| f(&format_args!("{v:>8.2}")));
            writeln!(out, "{name}{pad} {:>6}{values}", s.count).unwrap();
            for reading in &s.longest_frost {
                writeln!(out, "  frost {reading}").unwrap();
            }
        }
        writeln!(out, "left out: {}", self.left_out).unwrap();
        out
    }

    pub fn csv(&self) -> anyhow::Result<String> {
        let mut writer = csv::Writer::from_writer(Vec::new());
        writer.write_record(["station", "day", "mean", "share"])?;
        for (name, station) in &self.stations {
            for (day, mean) in &station.days {
                let share = format!("{:.3}", 1.0 / station.days.len() as f64);
                writer.serialize((name, day, mean, share))?;
            }
        }
        Ok(String::from_utf8(writer.into_inner()?)?)
    }
}
