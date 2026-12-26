//! Run with cargo run --release --example walk_forward.
use newsun_backtesting::{load_signals, Config, Dataset, Result};
use newsun_backtesting::{reports::write_folds, validation::walk_forward};
fn main() -> Result<()> {
    let c = Config::from_json("config/walk_forward.json")?;
    let d = Dataset::from_csv("fixtures/sample_ohlcv.csv", &c)?;
    let s = load_signals("fixtures/sample_signals.csv", &d)?;
    let w = c.walk_forward.as_ref().expect("walk_forward config");
    let folds = walk_forward(&d, &c, w, &s)?;
    write_folds(&c.output.output_directory, &d, &folds, &c)?;
    println!("{} folds", folds.len());
    Ok(())
}
