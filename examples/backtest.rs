//! Run with cargo run --release --example backtest.
use newsun_backtesting::{config::BoundaryPolicy, reports::write_backtest};
use newsun_backtesting::{load_signals, run_backtest, Config, Dataset, Result};
fn main() -> Result<()> {
    let c = Config::from_json("config/fixed_pips.json")?;
    let d = Dataset::from_csv("fixtures/sample_ohlcv.csv", &c)?;
    let s = load_signals("fixtures/sample_signals.csv", &d)?;
    let r = run_backtest(&d, &s, 0..d.candles.len(), &c, BoundaryPolicy::Censor)?;
    write_backtest(&c.output.output_directory, &d, &r, &c)?;
    println!("{} trades", r.trades.len());
    Ok(())
}
