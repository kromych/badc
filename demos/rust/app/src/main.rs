//! Measurements of some stations, sent over TCP as compressed JSON and summed up. The program is
//! about the crates that it uses; what it prints is the same in every run and on every system.

mod config;
mod measure;
mod network;
mod report;

use std::process::ExitCode;

use anyhow::{Context, Result, bail};
use clap::{Parser, Subcommand, ValueEnum};

use config::Config;
use measure::Quality;

/// Measure, send, and sum up
#[derive(Debug, Parser)]
#[command(name = "stations", version, term_width = 78, max_term_width = 78)]
struct Options {
    /// Settings in place of those that the program has
    #[arg(long, value_name = "FILE", global = true)]
    config: Option<std::path::PathBuf>,
    #[command(subcommand)]
    command: Command,
}

#[derive(Debug, Subcommand)]
enum Command {
    /// Sum up what the stations measure
    Report {
        /// How many measurements each station makes
        #[arg(short, long, default_value_t = 200, value_parser = clap::value_parser!(u32).range(1..=100_000))]
        readings: u32,
        /// The form of the result
        #[arg(short, long, value_enum, default_value_t = Form::Table)]
        form: Form,
        /// Leave out what has one of these marks
        #[arg(long, value_delimiter = ',', value_parser = measure::quality)]
        without: Vec<Quality>,
    },
    /// Read lines of a log and say what is wrong with them
    Check {
        /// The lines
        #[arg(required = true)]
        lines: Vec<String>,
    },
}

#[derive(Debug, Clone, Copy, ValueEnum)]
enum Form {
    /// Columns for people
    Table,
    /// Comma-separated values
    Csv,
    /// One object with all stations
    Json,
}

fn run(options: Options) -> Result<()> {
    let config = match &options.config {
        Some(path) => {
            let text = std::fs::read_to_string(path)
                .with_context(|| format!("cannot read the settings in {}", path.display()))?;
            Config::parse(&text)
        }
        None => Config::parse(config::DEFAULT),
    }
    .context("the settings are not valid")?;
    match options.command {
        Command::Report {
            readings,
            form,
            without,
        } => {
            let without = without.into_iter().collect();
            let made = measure::all(&config, readings);
            let runtime = tokio::runtime::Builder::new_multi_thread()
                .worker_threads(4)
                .enable_io()
                .build()?;
            let received = runtime.block_on(network::exchange(&config, made))?;
            let summary = report::Summary::of(&config, &received, without);
            match form {
                Form::Table => print!("{}", summary.table()),
                Form::Csv => print!("{}", summary.csv()?),
                Form::Json => println!("{}", serde_json::to_string_pretty(&summary)?),
            }
        }
        Command::Check { lines } => {
            let mut wrong = 0;
            for (i, line) in lines.iter().enumerate() {
                match line.parse::<measure::Reading>() {
                    Ok(reading) => println!("{}: {}", i + 1, serde_json::to_string(&reading)?),
                    Err(e) => {
                        println!("{}: {:#}", i + 1, anyhow::Error::from(e));
                        wrong += 1;
                    }
                }
            }
            if wrong > 0 {
                bail!("{wrong} of {} lines are wrong", lines.len());
            }
        }
    }
    Ok(())
}

fn main() -> ExitCode {
    match run(Options::parse()) {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            println!("stations: {e:#}");
            ExitCode::FAILURE
        }
    }
}
