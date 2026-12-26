#![forbid(unsafe_code)]
pub mod config;
pub mod data;
pub mod execution;
pub mod metrics;
pub mod partition;
pub mod portfolio;
pub mod reports;
pub mod research;
pub mod statistics;
pub mod strategy;
pub mod validation;

pub use config::Config;
pub use data::{Candle, Dataset};
pub use execution::{run_backtest, BacktestResult, Trade};
pub use research::{run_research, ResearchResult};
pub use strategy::{load_signals, Signal, SignalEvent, StrategySpec};
pub type Result<T> = anyhow::Result<T>;
