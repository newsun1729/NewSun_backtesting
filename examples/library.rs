//! Run from the project root with cargo run --release --example library.
use newsun_backtesting::reports::write_research;
use newsun_backtesting::{load_signals, run_research, Config, Dataset, Result};
fn main() -> Result<()> {
    let config = Config::from_json("config/fixed_pips.json")?;
    let data = Dataset::from_csv("fixtures/sample_ohlcv.csv", &config)?;
    let signals = load_signals("fixtures/sample_signals.csv", &data)?;
    let result = run_research(&data, &signals, &config)?;
    write_research(&config.output.output_directory, &data, &result, &config)?;
    println!("{} closed trades", result.overall.metrics.closed_trades);
    Ok(())
}
