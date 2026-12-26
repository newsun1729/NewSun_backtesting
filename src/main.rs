#![forbid(unsafe_code)]
use anyhow::{Context, Result};
use clap::{Args, Parser, Subcommand};
use newsun_backtesting::{
    config::{Config, Mode},
    data::Dataset,
    execution::run_backtest,
    reports,
    research::run_research,
    strategy::load_signals,
    validation::walk_forward,
};
use std::{fs, path::PathBuf};

#[derive(Parser)]
#[command(
    name = "newsun_backtesting",
    version,
    about = "Single-strategy OHLCV backtesting"
)]
struct Cli {
    #[command(subcommand)]
    command: Command,
}
#[derive(Args)]
struct Simulation {
    #[arg(long)]
    data: PathBuf,
    #[arg(long)]
    signals: PathBuf,
    #[arg(long)]
    config: PathBuf,
    #[arg(long)]
    output: Option<PathBuf>,
    #[arg(long)]
    symbol: Option<String>,
    #[arg(long)]
    timeframe: Option<String>,
    #[arg(long)]
    seed: Option<u64>,
    #[arg(long)]
    mode: Option<Mode>,
    #[arg(long)]
    verbose: bool,
}
#[derive(Subcommand)]
enum Command {
    /// Validate OHLCV without writing reports.
    Validate {
        #[arg(long)]
        data: PathBuf,
        #[arg(long)]
        config: Option<PathBuf>,
    },
    /// Backtest the full dataset.
    Backtest(Simulation),
    /// Backtest the full dataset and each chronological division.
    Consistency(Simulation),
    /// Evaluate supplied signals in chronological validation and test windows.
    WalkForward(Simulation),
    /// Print defaults or write a configuration file.
    DefaultConfig {
        #[arg(long)]
        output: Option<PathBuf>,
    },
}
fn read_config(path: Option<&PathBuf>) -> Result<Config> {
    match path {
        Some(p) => {
            let f = fs::File::open(p).with_context(|| format!("open config {}", p.display()))?;
            serde_json::from_reader(f).with_context(|| format!("parse config {}", p.display()))
        }
        None => Ok(Config::default()),
    }
}
fn simulate(a: Simulation, command: &str) -> Result<()> {
    let mut c = read_config(Some(&a.config))?;
    if let Some(v) = a.output {
        c.output.output_directory = v;
    }
    if let Some(v) = a.symbol {
        c.symbol = v;
    }
    if let Some(v) = a.timeframe {
        c.timeframe = v;
    }
    if let Some(v) = a.seed {
        c.statistics.seed = v;
    }
    if let Some(v) = a.mode {
        c.backtest_mode = v;
    }
    c.validate()?;
    if command == "walk-forward" && c.walk_forward.is_none() {
        anyhow::bail!("walk-forward requires a walk_forward object in the configuration");
    }
    let d = Dataset::from_csv(&a.data, &c)?;
    let signals = load_signals(&a.signals, &d)?;
    if a.verbose {
        eprintln!(
            "{}: {} candles, {} non-hold signals, {} gaps",
            c.strategy_id,
            d.candles.len(),
            signals.iter().filter(|s| s.signal.code() != 0).count(),
            d.diagnostics.gap_intervals
        );
    }
    match command {
        "backtest" => {
            let r = run_backtest(
                &d,
                &signals,
                0..d.candles.len(),
                &c,
                c.execution.end_of_data,
            )?;
            reports::write_backtest(&c.output.output_directory, &d, &r, &c)?;
            println!("{} closed trades", r.trades.len());
        }
        "consistency" => {
            let r = run_research(&d, &signals, &c)?;
            reports::write_research(&c.output.output_directory, &d, &r, &c)?;
            println!(
                "{} closed trades, {} divisions, {:?}",
                r.overall.metrics.closed_trades,
                r.divisions.len(),
                r.consistency.status
            );
        }
        "walk-forward" => {
            let w = c.walk_forward.as_ref().context("missing walk_forward")?;
            let folds = walk_forward(&d, &c, w, &signals)?;
            reports::write_folds(&c.output.output_directory, &d, &folds, &c)?;
            println!("{} folds", folds.len());
        }
        _ => unreachable!(),
    }
    println!("Reports: {}", c.output.output_directory.display());
    Ok(())
}
fn main() -> Result<()> {
    match Cli::parse().command {
        Command::DefaultConfig { output } => {
            let json = serde_json::to_string_pretty(&Config::default())?;
            if let Some(p) = output {
                fs::write(&p, format!("{json}\n"))
                    .with_context(|| format!("write {}", p.display()))?;
            } else {
                println!("{json}");
            }
            Ok(())
        }
        Command::Validate { data, config } => {
            let c = read_config(config.as_ref())?;
            c.validate()?;
            let d = Dataset::from_csv(data, &c)?;
            println!(
                "{}",
                serde_json::to_string_pretty(&serde_json::json!({
                    "candles": d.candles.len(), "symbol": d.symbol,
                    "timeframe": d.timeframe, "diagnostics": d.diagnostics
                }))?
            );
            Ok(())
        }
        Command::Backtest(a) => simulate(a, "backtest"),
        Command::Consistency(a) => simulate(a, "consistency"),
        Command::WalkForward(a) => simulate(a, "walk-forward"),
    }
}
