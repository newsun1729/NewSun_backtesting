#![forbid(unsafe_code)]
#![allow(dead_code)]
// Single-file snapshot of the NEWSUN library and CLI. Dependencies are listed in Cargo.toml.
extern crate self as newsun_backtesting;

pub mod config {
    use anyhow::{ensure, Result};
    use serde::{Deserialize, Serialize};
    use std::path::{Path, PathBuf};

    #[derive(
        Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize, clap::ValueEnum,
    )]
    #[serde(rename_all = "snake_case")]
    #[value(rename_all = "snake_case")]
    pub enum Mode {
        #[default]
        StopTarget,
        SignalCycle,
    }
    #[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
    #[serde(rename_all = "snake_case")]
    pub enum PositionPolicy {
        #[default]
        LongShortReversal,
        LongOnly,
        ShortOnly,
        LongShortFlat,
    }
    #[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
    #[serde(rename_all = "snake_case")]
    pub enum EntryTiming {
        #[default]
        NextOpen,
        SameClose,
    }
    #[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
    #[serde(rename_all = "snake_case")]
    pub enum IntrabarPolicy {
        #[default]
        StopFirst,
        TargetFirst,
        RejectAmbiguous,
    }
    #[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
    #[serde(rename_all = "snake_case")]
    pub enum BoundaryPolicy {
        #[default]
        Censor,
        ForceClose,
        AllowCross,
    }
    #[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
    #[serde(rename_all = "snake_case")]
    pub enum WinDefinition {
        #[default]
        NetPositive,
        TpBeforeSl,
    }
    #[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
    #[serde(rename_all = "snake_case")]
    pub enum RiskMethod {
        #[default]
        Atr,
        Fixed,
        Percentage,
        Structure,
        Custom,
        None,
    }
    #[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
    #[serde(rename_all = "snake_case")]
    pub enum CostModel {
        Zero,
        #[default]
        FixedRoundTrip,
        Components,
    }
    #[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
    #[serde(rename_all = "snake_case")]
    pub enum PartitionMode {
        #[default]
        EqualDivisions,
        Days,
        Bars,
    }
    #[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
    #[serde(rename_all = "snake_case")]
    pub enum DayType {
        #[default]
        CalendarDays,
        ObservedTradingDays,
    }
    #[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
    #[serde(rename_all = "snake_case")]
    pub enum PartialDivision {
        #[default]
        Keep,
        Drop,
    }
    #[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
    #[serde(rename_all = "snake_case")]
    pub enum ConfidenceMethod {
        #[default]
        Analytic,
        BlockBootstrap,
    }

    #[derive(Clone, Debug, Serialize, Deserialize)]
    #[serde(default, deny_unknown_fields)]
    pub struct ExecutionConfig {
        pub entry: EntryTiming,
        pub intrabar_policy: IntrabarPolicy,
        pub position_policy: PositionPolicy,
        pub allow_pyramiding: bool,
        pub exit_on_opposite_signal: bool,
        pub end_of_data: BoundaryPolicy,
        pub win_definition: WinDefinition,
    }
    impl Default for ExecutionConfig {
        fn default() -> Self {
            Self {
                entry: EntryTiming::NextOpen,
                intrabar_policy: IntrabarPolicy::StopFirst,
                position_policy: PositionPolicy::LongShortReversal,
                allow_pyramiding: false,
                exit_on_opposite_signal: false,
                end_of_data: BoundaryPolicy::Censor,
                win_definition: WinDefinition::NetPositive,
            }
        }
    }
    #[derive(Clone, Debug, Serialize, Deserialize)]
    #[serde(default, deny_unknown_fields)]
    pub struct RiskConfig {
        pub method: RiskMethod,
        pub atr_period: usize,
        pub sl_atr: Option<f64>,
        pub tp_atr: Option<f64>,
        pub stop_loss_pips: Option<f64>,
        pub take_profit_pips: Option<f64>,
        pub sl_pct: Option<f64>,
        pub tp_pct: Option<f64>,
        pub structure_lookback: usize,
        pub structure_reward_multiple: Option<f64>,
        pub min_planned_rr: Option<f64>,
        pub rr_after_costs: bool,
        pub max_holding_bars: Option<usize>,
    }
    impl Default for RiskConfig {
        fn default() -> Self {
            Self {
                method: RiskMethod::Atr,
                atr_period: 14,
                sl_atr: Some(1.5),
                tp_atr: Some(3.0),
                stop_loss_pips: Some(10.0),
                take_profit_pips: Some(20.0),
                sl_pct: Some(0.5),
                tp_pct: Some(1.0),
                structure_lookback: 20,
                structure_reward_multiple: Some(2.0),
                min_planned_rr: None,
                rr_after_costs: false,
                max_holding_bars: Some(100),
            }
        }
    }
    #[derive(Clone, Debug, Serialize, Deserialize)]
    #[serde(default, deny_unknown_fields)]
    pub struct CostConfig {
        pub model: CostModel,
        pub cost_pips: f64,
        pub entry_commission_pips: f64,
        pub exit_commission_pips: f64,
        pub spread_pips: f64,
        pub entry_slippage_pips: f64,
        pub exit_slippage_pips: f64,
    }
    impl Default for CostConfig {
        fn default() -> Self {
            Self {
                model: CostModel::FixedRoundTrip,
                cost_pips: 0.0,
                entry_commission_pips: 0.0,
                exit_commission_pips: 0.0,
                spread_pips: 0.0,
                entry_slippage_pips: 0.0,
                exit_slippage_pips: 0.0,
            }
        }
    }
    impl CostConfig {
        pub fn entry_cost_pips(&self) -> f64 {
            match self.model {
                CostModel::Zero => 0.0,
                CostModel::FixedRoundTrip => self.cost_pips / 2.0,
                CostModel::Components => {
                    self.entry_commission_pips + self.spread_pips / 2.0 + self.entry_slippage_pips
                }
            }
        }

        pub fn round_trip(&self) -> f64 {
            match self.model {
                CostModel::Zero => 0.0,
                CostModel::FixedRoundTrip => self.cost_pips,
                CostModel::Components => {
                    self.entry_commission_pips
                        + self.exit_commission_pips
                        + self.spread_pips
                        + self.entry_slippage_pips
                        + self.exit_slippage_pips
                }
            }
        }
    }
    #[derive(Clone, Debug, Serialize, Deserialize)]
    #[serde(default, deny_unknown_fields)]
    pub struct PartitionConfig {
        pub mode: PartitionMode,
        pub n_divisions: usize,
        pub days_per_division: usize,
        pub bars_per_division: usize,
        pub day_type: DayType,
        pub timezone: String,
        pub partial_division: PartialDivision,
        pub boundary_policy: BoundaryPolicy,
    }
    impl Default for PartitionConfig {
        fn default() -> Self {
            Self {
                mode: PartitionMode::EqualDivisions,
                n_divisions: 5,
                days_per_division: 7,
                bars_per_division: 3000,
                day_type: DayType::CalendarDays,
                timezone: "UTC".into(),
                partial_division: PartialDivision::Keep,
                boundary_policy: BoundaryPolicy::Censor,
            }
        }
    }
    #[derive(Clone, Debug, Serialize, Deserialize)]
    #[serde(default, deny_unknown_fields)]
    pub struct StatisticsConfig {
        pub confidence: f64,
        pub win_rate_ci: String,
        pub mean_ci: String,
        pub bootstrap_enabled: bool,
        pub bootstrap_repetitions: usize,
        pub bootstrap_block_size_bars: usize,
        pub additional_block_sizes: Vec<usize>,
        pub min_bootstrap_blocks: usize,
        pub min_valid_replicate_ratio: f64,
        pub seed: u64,
        pub screening_ci: ConfidenceMethod,
    }
    impl Default for StatisticsConfig {
        fn default() -> Self {
            Self {
                confidence: 0.95,
                win_rate_ci: "wilson".into(),
                mean_ci: "student_t".into(),
                bootstrap_enabled: false,
                bootstrap_repetitions: 5000,
                bootstrap_block_size_bars: 500,
                additional_block_sizes: vec![],
                min_bootstrap_blocks: 5,
                min_valid_replicate_ratio: 0.9,
                seed: 42,
                screening_ci: ConfidenceMethod::Analytic,
            }
        }
    }
    #[derive(Clone, Debug, Serialize, Deserialize)]
    #[serde(default, deny_unknown_fields)]
    pub struct ConsistencyConfig {
        pub min_total_trades: usize,
        pub min_trades_per_division: usize,
        pub min_eligible_divisions: usize,
        pub min_eligible_division_ratio: f64,
        pub min_win_rate: Option<f64>,
        pub min_win_rate_ci_lower: Option<f64>,
        pub max_win_rate_ci_width: Option<f64>,
        pub min_mean_net_pips: Option<f64>,
        pub min_net_pips_ci_lower: Option<f64>,
        pub min_profit_factor: Option<f64>,
        pub allow_no_losses: bool,
        pub min_mean_realized_r: Option<f64>,
        pub min_realized_r_ci_lower: Option<f64>,
        pub max_win_rate_std: Option<f64>,
        pub worst_win_rate_floor: Option<f64>,
        pub max_recent_decline_pips: Option<f64>,
        pub max_mae_mean_std: Option<f64>,
        pub max_mfe_mean_std: Option<f64>,
        pub required_pass_ratio: f64,
        pub overall_min_net_pips_ci_lower: Option<f64>,
        pub max_realized_pip_drawdown: Option<f64>,
        pub require_consistency: bool,
        pub scoring_enabled: bool,
    }
    impl Default for ConsistencyConfig {
        fn default() -> Self {
            Self {
                min_total_trades: 150,
                min_trades_per_division: 30,
                min_eligible_divisions: 3,
                min_eligible_division_ratio: 0.8,
                min_win_rate: Some(60.0),
                min_win_rate_ci_lower: Some(55.0),
                max_win_rate_ci_width: None,
                min_mean_net_pips: Some(0.0),
                min_net_pips_ci_lower: Some(0.0),
                min_profit_factor: Some(1.2),
                allow_no_losses: false,
                min_mean_realized_r: None,
                min_realized_r_ci_lower: None,
                max_win_rate_std: Some(7.5),
                worst_win_rate_floor: Some(50.0),
                max_recent_decline_pips: None,
                max_mae_mean_std: None,
                max_mfe_mean_std: None,
                required_pass_ratio: 0.8,
                overall_min_net_pips_ci_lower: Some(0.0),
                max_realized_pip_drawdown: None,
                require_consistency: true,
                scoring_enabled: false,
            }
        }
    }
    #[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
    #[serde(rename_all = "snake_case")]
    pub enum Comparison {
        Gt,
        #[default]
        Ge,
        Lt,
        Le,
    }
    #[derive(Clone, Debug, Serialize, Deserialize)]
    #[serde(deny_unknown_fields)]
    pub struct ScreenRule {
        pub metric: String,
        pub op: Comparison,
        pub value: f64,
    }
    #[derive(Clone, Debug, Default, Serialize, Deserialize)]
    #[serde(default, deny_unknown_fields)]
    pub struct ScreeningConfig {
        /// Every rule here must pass. At least one group in any_of must also pass,
        /// if any_of is nonempty; all rules within each group must pass.
        pub all_of: Vec<ScreenRule>,
        pub any_of: Vec<Vec<ScreenRule>>,
    }
    #[derive(Clone, Debug, Serialize, Deserialize)]
    #[serde(default, deny_unknown_fields)]
    pub struct PortfolioConfig {
        pub initial_capital: f64,
        pub position_size_lots: f64,
        pub contract_size: f64,
        pub quote_to_account: f64,
        pub leverage: f64,
        pub max_simultaneous_positions: usize,
        pub record_equity_curve: bool,
    }
    impl Default for PortfolioConfig {
        fn default() -> Self {
            Self {
                initial_capital: 10000.0,
                position_size_lots: 0.1,
                contract_size: 100000.0,
                quote_to_account: 1.0,
                leverage: 30.0,
                max_simultaneous_positions: 1,
                record_equity_curve: false,
            }
        }
    }
    #[derive(Clone, Debug, Serialize, Deserialize)]
    #[serde(default, deny_unknown_fields)]
    pub struct OutputConfig {
        pub output_directory: PathBuf,
    }
    impl Default for OutputConfig {
        fn default() -> Self {
            Self {
                output_directory: "results".into(),
            }
        }
    }
    #[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
    #[serde(rename_all = "snake_case")]
    pub enum ReportCiMethod {
        #[default]
        Analytic,
        BlockBootstrap,
    }
    #[derive(Clone, Debug, Default, Serialize, Deserialize)]
    #[serde(default, deny_unknown_fields)]
    pub struct ReportConfig {
        pub ci_method: ReportCiMethod,
        pub additional_metrics: Vec<String>,
        pub include_directional: bool,
        pub include_division_statistics: bool,
    }
    #[derive(Clone, Debug, Serialize, Deserialize)]
    #[serde(default, deny_unknown_fields)]
    pub struct Config {
        #[serde(default)]
        pub strategy_id: String,
        pub report: ReportConfig,
        pub walk_forward: Option<crate::validation::WalkForwardConfig>,
        pub symbol: String,
        pub timeframe: String,
        #[serde(alias = "price_unit_size")]
        pub pip_size: f64,
        pub price_unit_label: String,
        pub backtest_mode: Mode,
        pub allow_sort: bool,
        pub reject_gaps: bool,
        pub execution: ExecutionConfig,
        pub risk: RiskConfig,
        pub costs: CostConfig,
        pub partition: PartitionConfig,
        pub statistics: StatisticsConfig,
        pub consistency: ConsistencyConfig,
        pub screening: ScreeningConfig,
        pub portfolio: Option<PortfolioConfig>,
        pub output: OutputConfig,
    }
    impl Default for Config {
        fn default() -> Self {
            Self {
                strategy_id: "strategy_001".into(),
                report: ReportConfig::default(),
                walk_forward: None,
                symbol: "UNKNOWN".into(),
                timeframe: "auto".into(),
                pip_size: 0.0001,
                price_unit_label: "pips".into(),
                backtest_mode: Mode::StopTarget,
                allow_sort: false,
                reject_gaps: false,
                execution: Default::default(),
                risk: Default::default(),
                costs: Default::default(),
                partition: Default::default(),
                statistics: Default::default(),
                consistency: Default::default(),
                screening: Default::default(),
                portfolio: None,
                output: Default::default(),
            }
        }
    }
    impl Config {
        pub fn from_json(path: impl AsRef<Path>) -> Result<Self> {
            let c: Self = serde_json::from_reader(std::fs::File::open(path)?)?;
            c.validate()?;
            Ok(c)
        }
        pub fn validate(&self) -> Result<()> {
            ensure!(
                !self.strategy_id.trim().is_empty(),
                "strategy_id is required and must not be blank"
            );
            ensure!(
                self.report.ci_method != ReportCiMethod::BlockBootstrap
                    || self.statistics.bootstrap_enabled,
                "block bootstrap report requires statistics.bootstrap_enabled"
            );
            let mut names = std::collections::BTreeSet::new();
            for name in &self.report.additional_metrics {
                ensure!(names.insert(name), "duplicate additional metric {name}");
                ensure!(
                    crate::reports::known_metric(name),
                    "unknown additional metric {name}"
                );
            }
            if let Some(w) = &self.walk_forward {
                ensure!(
                    w.training_bars > w.purge_bars && w.test_bars > 0 && w.step_bars >= w.test_bars,
                    "invalid walk_forward windows"
                );
            }
            ensure!(
                !self.price_unit_label.trim().is_empty(),
                "price_unit_label must not be empty"
            );
            ensure!(
                self.pip_size.is_finite() && self.pip_size > 0.0,
                "pip_size must be positive"
            );
            ensure!(
                !self.execution.allow_pyramiding,
                "pyramiding is not supported by the one-position engine"
            );
            ensure!(
                self.execution.end_of_data != BoundaryPolicy::AllowCross,
                "end_of_data must be censor or force_close"
            );
            if let Some(p) = &self.portfolio {
                for x in [
                    p.initial_capital,
                    p.position_size_lots,
                    p.contract_size,
                    p.quote_to_account,
                    p.leverage,
                ] {
                    ensure!(
                        x.is_finite() && x > 0.0,
                        "portfolio values must be positive and finite"
                    );
                }
                ensure!(
                    p.max_simultaneous_positions == 1,
                    "portfolio supports exactly one simultaneous position"
                );
                ensure!(
                    (p.position_size_lots * p.contract_size * self.pip_size * p.quote_to_account)
                        .is_finite(),
                    "portfolio pip value overflow"
                );
            }
            let r = &self.risk;
            ensure!(
                r.atr_period > 0 && r.structure_lookback > 0,
                "lookback must be positive"
            );
            ensure!(
                r.max_holding_bars != Some(0),
                "holding horizon must be positive"
            );
            for value in [
                r.sl_atr,
                r.tp_atr,
                r.stop_loss_pips,
                r.take_profit_pips,
                r.sl_pct,
                r.tp_pct,
                r.structure_reward_multiple,
                r.min_planned_rr,
            ]
            .into_iter()
            .flatten()
            {
                ensure!(
                    value.is_finite() && value > 0.0,
                    "risk parameters must be finite and positive"
                );
            }
            if self.backtest_mode == Mode::SignalCycle {
                ensure!(
                    self.execution.win_definition == WinDefinition::NetPositive,
                    "signal_cycle requires net_positive win definition"
                );
                ensure!(
                    r.min_planned_rr.is_none(),
                    "signal_cycle cannot enforce planned RR"
                );
            }
            if self.backtest_mode == Mode::StopTarget {
                let has_barrier = match r.method {
                    RiskMethod::Atr => r.sl_atr.is_some() || r.tp_atr.is_some(),
                    RiskMethod::Fixed => r.stop_loss_pips.is_some() || r.take_profit_pips.is_some(),
                    RiskMethod::Percentage => r.sl_pct.is_some() || r.tp_pct.is_some(),
                    RiskMethod::Structure | RiskMethod::Custom => true,
                    RiskMethod::None => false,
                };
                ensure!(
                    has_barrier
                        || r.max_holding_bars.is_some()
                        || self.execution.exit_on_opposite_signal,
                    "StopTarget requires an exit rule"
                );
            }
            let c = &self.costs;
            for v in [
                c.cost_pips,
                c.entry_commission_pips,
                c.exit_commission_pips,
                c.spread_pips,
                c.entry_slippage_pips,
                c.exit_slippage_pips,
            ] {
                ensure!(
                    v.is_finite() && v >= 0.0,
                    "costs must be finite and nonnegative"
                );
            }
            ensure!(c.round_trip().is_finite(), "total cost overflow");
            let p = &self.partition;
            ensure!(
                match p.mode {
                    PartitionMode::EqualDivisions => p.n_divisions > 0,
                    PartitionMode::Days => p.days_per_division > 0,
                    PartitionMode::Bars => p.bars_per_division > 0,
                },
                "partition size must be positive"
            );
            p.timezone
                .parse::<chrono_tz::Tz>()
                .map_err(|_| anyhow::anyhow!("invalid timezone {}", p.timezone))?;
            let s = &self.statistics;
            ensure!(
                s.confidence > 0.0 && s.confidence < 1.0,
                "confidence must be in (0,1)"
            );
            ensure!(
                s.win_rate_ci == "wilson" && s.mean_ci == "student_t",
                "unsupported analytic CI"
            );
            ensure!(
                s.screening_ci != ConfidenceMethod::BlockBootstrap || s.bootstrap_enabled,
                "bootstrap screening requires bootstrap_enabled"
            );
            if s.bootstrap_enabled {
                ensure!(
                    s.bootstrap_repetitions >= 100
                        && s.bootstrap_block_size_bars > 0
                        && s.min_bootstrap_blocks >= 2
                        && s.additional_block_sizes.iter().all(|&b| b > 0),
                    "invalid bootstrap settings"
                );
                ensure!(
                    s.min_valid_replicate_ratio > 0.0 && s.min_valid_replicate_ratio <= 1.0,
                    "invalid bootstrap replicate ratio"
                );
            }
            let k = &self.consistency;
            for v in [k.min_eligible_division_ratio, k.required_pass_ratio] {
                ensure!((0.0..=1.0).contains(&v), "ratios must be between 0 and 1");
            }
            ensure!(
                k.min_eligible_divisions >= 2 && k.min_trades_per_division > 0,
                "need at least two eligible divisions and positive minimum trades"
            );
            for v in [
                k.min_win_rate,
                k.min_win_rate_ci_lower,
                k.max_win_rate_ci_width,
                k.worst_win_rate_floor,
                k.max_win_rate_std,
            ]
            .into_iter()
            .flatten()
            {
                ensure!(
                    (0.0..=100.0).contains(&v),
                    "win-rate thresholds must be between 0 and 100"
                );
            }
            for v in [
                k.min_profit_factor,
                k.max_recent_decline_pips,
                k.max_mae_mean_std,
                k.max_mfe_mean_std,
                k.max_realized_pip_drawdown,
            ]
            .into_iter()
            .flatten()
            {
                ensure!(
                    v.is_finite() && v >= 0.0,
                    "invalid nonnegative consistency threshold"
                );
            }
            for v in [
                k.min_mean_net_pips,
                k.min_net_pips_ci_lower,
                k.min_mean_realized_r,
                k.min_realized_r_ci_lower,
                k.overall_min_net_pips_ci_lower,
            ]
            .into_iter()
            .flatten()
            {
                ensure!(v.is_finite(), "nonfinite threshold");
            }
            for rule in self
                .screening
                .all_of
                .iter()
                .chain(self.screening.any_of.iter().flatten())
            {
                ensure!(
                    rule.value.is_finite() && crate::reports::known_screening_metric(&rule.metric),
                    "invalid screening rule or unknown numeric metric {}",
                    rule.metric
                );
            }
            ensure!(
                self.screening.any_of.iter().all(|g| !g.is_empty()),
                "empty any_of screening group"
            );
            ensure!(
                self.backtest_mode != Mode::SignalCycle
                    || (k.min_mean_realized_r.is_none() && k.min_realized_r_ci_lower.is_none()),
                "signal_cycle cannot use realized R filters"
            );
            Ok(())
        }
    }
}

pub mod data {
    use crate::config::Config;
    use anyhow::{bail, ensure, Context, Result};
    use chrono::{DateTime, Utc};
    use serde::{Deserialize, Serialize};
    use std::{collections::BTreeMap, path::Path};

    #[derive(Clone, Debug, Serialize, Deserialize)]
    pub struct Candle {
        pub time: DateTime<Utc>,
        pub open: f64,
        pub high: f64,
        pub low: f64,
        pub close: f64,
        pub volume: f64,
        pub original_row: usize,
    }
    #[derive(Clone, Debug, Default, Serialize, Deserialize)]
    pub struct Diagnostics {
        pub sorted: bool,
        pub typical_interval_seconds: Option<i64>,
        pub expected_interval_seconds: Option<i64>,
        pub irregular_intervals: usize,
        pub gap_intervals: usize,
        pub first_gaps: Vec<(usize, i64)>,
    }
    #[derive(Clone, Debug)]
    pub struct Dataset {
        pub candles: Vec<Candle>,
        pub symbol: String,
        pub timeframe: String,
        pub pip_size: f64,
        pub diagnostics: Diagnostics,
    }
    #[derive(Deserialize)]
    struct CsvCandle {
        time: String,
        open: f64,
        high: f64,
        low: f64,
        close: f64,
        volume: f64,
    }

    pub fn parse_time(s: &str) -> Result<DateTime<Utc>> {
        ensure!(
            s.len() == 25 && s.as_bytes().get(10) == Some(&b' '),
            "timestamp must match YYYY-MM-DD HH:MM:SS+00:00"
        );
        Ok(DateTime::parse_from_str(s, "%Y-%m-%d %H:%M:%S%:z")?.with_timezone(&Utc))
    }
    pub fn timeframe_seconds(s: &str) -> Result<Option<i64>> {
        if s.eq_ignore_ascii_case("auto") {
            return Ok(None);
        }
        let u = s.to_ascii_uppercase();
        ensure!(u.len() >= 2 && u.is_ascii(), "invalid timeframe {s}");
        let (unit, num) = if u.as_bytes()[0].is_ascii_alphabetic() {
            (&u[..1], &u[1..])
        } else {
            (&u[u.len() - 1..], &u[..u.len() - 1])
        };
        let n = num.parse::<i64>()?;
        let factor = match unit {
            "S" => 1,
            "M" => 60,
            "H" => 3600,
            "D" => 86400,
            "W" => 604800,
            _ => bail!("invalid timeframe {s}"),
        };
        ensure!(n > 0, "timeframe must be positive");
        Ok(Some(n.checked_mul(factor).context("timeframe overflow")?))
    }
    impl Candle {
        pub fn validate(&self) -> Result<()> {
            ensure!(
                [self.open, self.high, self.low, self.close]
                    .iter()
                    .all(|v| v.is_finite() && *v > 0.0),
                "invalid price"
            );
            ensure!(
                self.volume.is_finite() && self.volume >= 0.0,
                "invalid volume"
            );
            ensure!(
                self.high >= self.open
                    && self.high >= self.close
                    && self.low <= self.open
                    && self.low <= self.close
                    && self.high >= self.low,
                "inconsistent OHLC"
            );
            Ok(())
        }
    }
    impl Dataset {
        pub fn from_csv(path: impl AsRef<Path>, config: &Config) -> Result<Self> {
            let mut rdr = csv::ReaderBuilder::new()
                .trim(csv::Trim::All)
                .from_path(path.as_ref())?;
            let header = rdr.headers()?.clone();
            for name in ["time", "open", "high", "low", "close", "volume"] {
                ensure!(
                    header.iter().filter(|h| *h == name).count() == 1,
                    "expected exactly one {name} column"
                );
            }
            let mut candles = Vec::new();
            for (i, row) in rdr.deserialize::<CsvCandle>().enumerate() {
                let row = row.with_context(|| format!("CSV record {}", i + 2))?;
                let c = Candle {
                    time: parse_time(&row.time).with_context(|| format!("CSV record {}", i + 2))?,
                    open: row.open,
                    high: row.high,
                    low: row.low,
                    close: row.close,
                    volume: row.volume,
                    original_row: i + 2,
                };
                c.validate()
                    .with_context(|| format!("CSV record {}", i + 2))?;
                candles.push(c);
            }
            Self::from_candles(candles, config)
        }
        pub fn from_candles(mut candles: Vec<Candle>, config: &Config) -> Result<Self> {
            ensure!(!candles.is_empty(), "empty dataset");
            for c in &candles {
                c.validate()
                    .with_context(|| format!("record {}", c.original_row))?;
            }
            let mut d = Diagnostics::default();
            if candles.windows(2).any(|p| p[0].time > p[1].time) {
                ensure!(config.allow_sort, "timestamps out of order");
                candles.sort_by_key(|c| c.time);
                d.sorted = true;
            }
            let mut counts = BTreeMap::new();
            for p in candles.windows(2) {
                let delta = (p[1].time - p[0].time).num_seconds();
                ensure!(
                    delta > 0,
                    "duplicate or non-increasing timestamp at record {}",
                    p[1].original_row
                );
                *counts.entry(delta).or_insert(0usize) += 1;
            }
            d.typical_interval_seconds = counts
                .into_iter()
                .max_by_key(|(gap, count)| (*count, std::cmp::Reverse(*gap)))
                .map(|(gap, _)| gap);
            d.expected_interval_seconds =
                timeframe_seconds(&config.timeframe)?.or(d.typical_interval_seconds);
            if let Some(expected) = d.expected_interval_seconds {
                for (i, p) in candles.windows(2).enumerate() {
                    let delta = (p[1].time - p[0].time).num_seconds();
                    if delta != expected {
                        d.irregular_intervals += 1;
                    }
                    if delta > expected {
                        d.gap_intervals += 1;
                        if d.first_gaps.len() < 100 {
                            d.first_gaps.push((i + 1, delta));
                        }
                    }
                }
            }
            ensure!(
                !config.reject_gaps || d.irregular_intervals == 0,
                "irregular timestamps; disable reject_gaps to allow market closures"
            );
            let timeframe = if config.timeframe.eq_ignore_ascii_case("auto") {
                d.typical_interval_seconds
                    .map(|v| {
                        if v % 60 == 0 {
                            format!("M{}", v / 60)
                        } else {
                            format!("S{v}")
                        }
                    })
                    .unwrap_or("unknown".into())
            } else {
                config.timeframe.clone()
            };
            Ok(Self {
                candles,
                symbol: config.symbol.clone(),
                timeframe,
                pip_size: config.pip_size,
                diagnostics: d,
            })
        }
    }
    pub fn simple_atr(candles: &[Candle], period: usize) -> Vec<Option<f64>> {
        if period == 0 {
            return vec![None; candles.len()];
        }
        let mut tr = Vec::with_capacity(candles.len());
        let mut rolling = 0.0;
        let mut result = Vec::with_capacity(candles.len());
        for (i, b) in candles.iter().enumerate() {
            let v = if i == 0 {
                b.high - b.low
            } else {
                (b.high - b.low)
                    .max((b.high - candles[i - 1].close).abs())
                    .max((b.low - candles[i - 1].close).abs())
            };
            tr.push(v);
            rolling += v;
            if i >= period {
                rolling -= tr[i - period];
            }
            result.push(if i + 1 >= period {
                Some((rolling / period as f64).max(0.0))
            } else {
                None
            });
        }
        result
    }
}

pub mod execution {
    use crate::{
        config::*,
        data::{simple_atr, Dataset},
        strategy::{Signal, SignalEvent},
        Result,
    };
    use anyhow::ensure;
    use chrono::{DateTime, Utc};
    use serde::{Deserialize, Serialize};
    use std::ops::Range;

    #[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
    #[serde(rename_all = "snake_case")]
    pub enum Direction {
        Long,
        Short,
    }
    impl Direction {
        pub fn sign(self) -> f64 {
            if self == Self::Long {
                1.0
            } else {
                -1.0
            }
        }
    }
    #[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
    #[serde(rename_all = "snake_case")]
    pub enum Phase {
        Open,
        Intrabar,
        Close,
    }
    #[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
    #[serde(rename_all = "snake_case")]
    pub enum ExitReason {
        StopLoss,
        TakeProfit,
        StopGap,
        TargetGap,
        OppositeSignal,
        MaxHolding,
        EndOfData,
        DivisionBoundary,
        Ambiguous,
    }
    #[derive(Clone, Debug, Serialize, Deserialize)]
    pub struct Trade {
        pub trade_id: usize,
        pub direction: Direction,
        pub mode: Mode,
        pub entry_signal_index: usize,
        pub entry_index: usize,
        pub exit_index: usize,
        pub entry_time: DateTime<Utc>,
        pub exit_time: DateTime<Utc>,
        pub entry_phase: Phase,
        pub exit_phase: Phase,
        pub entry_price: f64,
        pub exit_price: f64,
        pub stop_price: Option<f64>,
        pub target_price: Option<f64>,
        pub exit_reason: ExitReason,
        pub holding_bars: usize,
        pub initial_risk_pips: Option<f64>,
        pub planned_reward_pips: Option<f64>,
        pub planned_rr: Option<f64>,
        pub gross_pips: f64,
        pub cost_pips: f64,
        pub net_pips: f64,
        pub realized_r: Option<f64>,
        pub mae_pips: f64,
        pub mfe_pips: f64,
        pub is_win: bool,
        pub is_ambiguous: bool,
        pub is_forced_exit: bool,
    }
    #[derive(Clone, Debug, Serialize, Deserialize)]
    pub struct Unresolved {
        pub trade_id: usize,
        pub direction: Direction,
        pub entry_signal_index: usize,
        pub entry_index: usize,
        pub entry_time: DateTime<Utc>,
        pub entry_price: f64,
        pub stop_price: Option<f64>,
        pub target_price: Option<f64>,
        pub observed_through: usize,
        pub observed_mae_pips: f64,
        pub observed_mfe_pips: f64,
        pub reason: ExitReason,
    }
    #[derive(Clone, Debug, Serialize, Deserialize)]
    pub struct Rejected {
        pub decision_index: usize,
        pub execution_index: Option<usize>,
        pub reason: String,
    }
    #[derive(Clone, Debug, Default, Serialize, Deserialize)]
    pub struct BacktestResult {
        pub portfolio: Option<crate::portfolio::PortfolioReport>,
        pub trades: Vec<Trade>,
        pub unresolved: Vec<Unresolved>,
        pub rejected: Vec<Rejected>,
        pub signal_count: usize,
        pub ignored_signals: usize,
        pub ignored_decisions: Vec<usize>,
        pub conflict_count: usize,
        pub start: usize,
        pub end: usize,
    }
    #[derive(Clone, Debug)]
    struct OpenPosition {
        id: usize,
        dir: Direction,
        decision: usize,
        entry: usize,
        entry_price: f64,
        entry_phase: Phase,
        stop: Option<f64>,
        target: Option<f64>,
        lo: f64,
        hi: f64,
        ambiguous: bool,
    }
    impl OpenPosition {
        fn visit(&mut self, price: f64) {
            self.lo = self.lo.min(price);
            self.hi = self.hi.max(price);
        }
        fn excursions(&self, pip: f64) -> (f64, f64) {
            if self.dir == Direction::Long {
                (
                    (self.entry_price - self.lo) / pip,
                    (self.hi - self.entry_price) / pip,
                )
            } else {
                (
                    (self.hi - self.entry_price) / pip,
                    (self.entry_price - self.lo) / pip,
                )
            }
        }
        fn risk(&self, pip: f64) -> Option<f64> {
            self.stop.map(|s| (self.entry_price - s).abs() / pip)
        }
        fn reward(&self, pip: f64) -> Option<f64> {
            self.target.map(|t| (t - self.entry_price).abs() / pip)
        }
    }
    fn allowed(direction: Direction, p: PositionPolicy) -> bool {
        match p {
            PositionPolicy::LongOnly => direction == Direction::Long,
            PositionPolicy::ShortOnly => direction == Direction::Short,
            _ => true,
        }
    }
    fn dir(signal: Signal) -> Option<Direction> {
        match signal {
            Signal::Buy => Some(Direction::Long),
            Signal::Sell => Some(Direction::Short),
            Signal::Hold => None,
        }
    }
    fn crossed_stop(p: &OpenPosition, price: f64) -> bool {
        p.stop.is_some_and(|s| p.dir.sign() * (price - s) <= 0.0)
    }
    fn crossed_target(p: &OpenPosition, price: f64) -> bool {
        p.target.is_some_and(|t| p.dir.sign() * (price - t) >= 0.0)
    }
    pub struct Prepared<'a> {
        pub data: &'a Dataset,
        pub atr: Vec<Option<f64>>,
        pub atr_period: usize,
    }
    impl<'a> Prepared<'a> {
        pub fn new(data: &'a Dataset, c: &Config) -> Self {
            Self {
                data,
                atr: simple_atr(&data.candles, c.risk.atr_period),
                atr_period: c.risk.atr_period,
            }
        }
    }

    struct Action {
        id: usize,
        decision: usize,
        event: SignalEvent,
    }
    fn build_position(
        prep: &Prepared<'_>,
        a: Action,
        index: usize,
        phase: Phase,
        c: &Config,
    ) -> std::result::Result<OpenPosition, String> {
        let d = dir(a.event.signal).ok_or("hold is not an entry")?;
        let b = &prep.data.candles[index];
        let entry = if phase == Phase::Open {
            b.open
        } else {
            b.close
        };
        let mut p = OpenPosition {
            id: a.id,
            dir: d,
            decision: a.decision,
            entry: index,
            entry_price: entry,
            entry_phase: phase,
            stop: None,
            target: None,
            lo: entry,
            hi: entry,
            ambiguous: false,
        };
        if c.backtest_mode == Mode::SignalCycle {
            return Ok(p);
        }
        let r = &c.risk;
        let sign = d.sign();
        match r.method {
            RiskMethod::Atr => {
                let atr = if r.sl_atr.is_some() || r.tp_atr.is_some() {
                    prep.atr[a.decision]
                        .filter(|x| *x > 0.0)
                        .ok_or("insufficient ATR")?
                } else {
                    0.0
                };
                p.stop = r.sl_atr.map(|v| entry - sign * v * atr);
                p.target = r.tp_atr.map(|v| entry + sign * v * atr);
            }
            RiskMethod::Fixed => {
                p.stop = r.stop_loss_pips.map(|v| entry - sign * v * c.pip_size);
                p.target = r.take_profit_pips.map(|v| entry + sign * v * c.pip_size);
            }
            RiskMethod::Percentage => {
                p.stop = r.sl_pct.map(|v| entry - sign * entry * v / 100.0);
                p.target = r.tp_pct.map(|v| entry + sign * entry * v / 100.0);
            }
            RiskMethod::Structure => {
                if a.decision + 1 < r.structure_lookback {
                    return Err("insufficient structure history".into());
                }
                let h = &prep.data.candles[a.decision + 1 - r.structure_lookback..=a.decision];
                let stop = match d {
                    Direction::Long => h.iter().map(|b| b.low).fold(f64::INFINITY, f64::min),
                    Direction::Short => h.iter().map(|b| b.high).fold(f64::NEG_INFINITY, f64::max),
                };
                p.stop = Some(stop);
                p.target = r
                    .structure_reward_multiple
                    .map(|v| entry + sign * (entry - stop).abs() * v);
            }
            RiskMethod::Custom => {
                p.stop = a.event.stop;
                p.target = a.event.target;
            }
            RiskMethod::None => {}
        }
        if p.stop
            .is_some_and(|s| !s.is_finite() || s <= 0.0 || sign * (entry - s) <= 0.0)
            || p.target
                .is_some_and(|t| !t.is_finite() || t <= 0.0 || sign * (t - entry) <= 0.0)
        {
            return Err("invalid or misordered barriers".into());
        }
        if p.stop.is_none()
            && p.target.is_none()
            && r.max_holding_bars.is_none()
            && !c.execution.exit_on_opposite_signal
        {
            return Err("no exit rule in trade plan".into());
        }
        if let Some(min) = r.min_planned_rr {
            let (risk, reward) = match (p.risk(c.pip_size), p.reward(c.pip_size)) {
                (Some(x), Some(y)) => (x, y),
                _ => return Err("planned RR undefined".into()),
            };
            let fee = c.costs.round_trip();
            let rr = if r.rr_after_costs {
                (reward - fee) / (risk + fee)
            } else {
                reward / risk
            };
            if rr < min {
                return Err("planned RR below minimum".into());
            }
        }
        Ok(p)
    }
    struct Engine<'a, 'b> {
        prep: &'a Prepared<'b>,
        config: &'a Config,
        result: BacktestResult,
        position: Option<OpenPosition>,
        next_id: usize,
        account: Option<crate::portfolio::Account>,
    }
    impl Engine<'_, '_> {
        fn close(&mut self, index: usize, phase: Phase, price: f64, reason: ExitReason) {
            let Some(mut p) = self.position.take() else {
                return;
            };
            p.visit(price);
            let c = self.config;
            let pip = c.pip_size;
            let (mae, mfe) = p.excursions(pip);
            let risk = p.risk(pip);
            let reward = p.reward(pip);
            let gross = p.dir.sign() * (price - p.entry_price) / pip;
            let cost = c.costs.round_trip();
            let net = gross - cost;
            if let Some(a) = &mut self.account {
                a.realize(net);
            }
            let win = match c.execution.win_definition {
                WinDefinition::NetPositive => net > 0.0,
                WinDefinition::TpBeforeSl => {
                    matches!(reason, ExitReason::TakeProfit | ExitReason::TargetGap)
                }
            };
            let bars = index - p.entry + usize::from(p.entry_phase != Phase::Close);
            self.result.trades.push(Trade {
                trade_id: p.id,
                direction: p.dir,
                mode: c.backtest_mode,
                entry_signal_index: p.decision,
                entry_index: p.entry,
                exit_index: index,
                entry_time: self.prep.data.candles[p.entry].time,
                exit_time: self.prep.data.candles[index].time,
                entry_phase: p.entry_phase,
                exit_phase: phase,
                entry_price: p.entry_price,
                exit_price: price,
                stop_price: p.stop,
                target_price: p.target,
                exit_reason: reason,
                holding_bars: bars,
                initial_risk_pips: risk,
                planned_reward_pips: reward,
                planned_rr: risk.zip(reward).map(|(r, g)| g / r),
                gross_pips: gross,
                cost_pips: cost,
                net_pips: net,
                realized_r: risk.map(|r| net / r),
                mae_pips: mae,
                mfe_pips: mfe,
                is_win: win,
                is_ambiguous: p.ambiguous,
                is_forced_exit: matches!(
                    reason,
                    ExitReason::EndOfData | ExitReason::DivisionBoundary
                ),
            });
        }
        fn unresolved(&mut self, index: usize, reason: ExitReason) {
            if reason == ExitReason::Ambiguous {
                if let Some(a) = &mut self.account {
                    a.invalidate();
                }
            }
            if let Some(p) = self.position.take() {
                let (mae, mfe) = p.excursions(self.config.pip_size);
                self.result.unresolved.push(Unresolved {
                    trade_id: p.id,
                    direction: p.dir,
                    entry_signal_index: p.decision,
                    entry_index: p.entry,
                    entry_time: self.prep.data.candles[p.entry].time,
                    entry_price: p.entry_price,
                    stop_price: p.stop,
                    target_price: p.target,
                    observed_through: index,
                    observed_mae_pips: mae,
                    observed_mfe_pips: mfe,
                    reason,
                });
            }
        }
        fn execute(&mut self, event: SignalEvent, decision: usize, index: usize, phase: Phase) {
            if event.conflict {
                return;
            }
            let Some(d) = dir(event.signal) else {
                return;
            };
            let c = self.config;
            if let Some(p) = &self.position {
                if p.dir == d {
                    self.result.ignored_signals += 1;
                    self.result.ignored_decisions.push(decision);
                    return;
                }
                if c.backtest_mode == Mode::StopTarget && !c.execution.exit_on_opposite_signal {
                    self.result.ignored_signals += 1;
                    self.result.ignored_decisions.push(decision);
                    return;
                }
                let b = &self.prep.data.candles[index];
                let price = if phase == Phase::Open {
                    b.open
                } else {
                    b.close
                };
                self.close(index, phase, price, ExitReason::OppositeSignal);
                if c.execution.position_policy != PositionPolicy::LongShortReversal {
                    return;
                }
            }
            if !allowed(d, c.execution.position_policy) {
                self.result.ignored_signals += 1;
                self.result.ignored_decisions.push(decision);
                return;
            }
            let a = Action {
                id: self.next_id,
                decision,
                event,
            };
            match build_position(self.prep, a, index, phase, c) {
                Ok(p) => {
                    if let Some(a) = &mut self.account {
                        if !a.admit(p.entry_price) {
                            self.result.rejected.push(Rejected {
                                decision_index: decision,
                                execution_index: Some(index),
                                reason: "insufficient_margin_or_invalid_account".into(),
                            });
                            return;
                        }
                    }
                    self.position = Some(p);
                    self.next_id += 1;
                }
                Err(reason) => self.result.rejected.push(Rejected {
                    decision_index: decision,
                    execution_index: Some(index),
                    reason,
                }),
            }
        }
        fn gap(&mut self, i: usize) {
            let open = self.prep.data.candles[i].open;
            if let Some(p) = &self.position {
                if crossed_stop(p, open) {
                    self.close(i, Phase::Open, open, ExitReason::StopGap);
                } else if crossed_target(p, open) {
                    let target = p.target.unwrap();
                    self.close(i, Phase::Open, target, ExitReason::TargetGap);
                } else if let Some(p) = &mut self.position {
                    p.visit(open);
                }
            }
        }
        fn path(&mut self, i: usize) {
            let b = &self.prep.data.candles[i];
            let Some(p) = &mut self.position else {
                return;
            };
            let ambiguous = p
                .stop
                .zip(p.target)
                .is_some_and(|(s, t)| b.low <= s.min(t) && b.high >= s.max(t));
            if ambiguous {
                p.ambiguous = true;
                if self.config.execution.intrabar_policy == IntrabarPolicy::RejectAmbiguous {
                    self.unresolved(i, ExitReason::Ambiguous);
                    return;
                }
            }
            let low_first = (p.dir == Direction::Long)
                == (self.config.execution.intrabar_policy != IntrabarPolicy::TargetFirst);
            let samples = if low_first {
                [b.low, b.high, b.close]
            } else {
                [b.high, b.low, b.close]
            };
            for value in samples {
                let p = self.position.as_mut().unwrap();
                if crossed_stop(p, value) {
                    let s = p.stop.unwrap();
                    self.close(i, Phase::Intrabar, s, ExitReason::StopLoss);
                    return;
                }
                if crossed_target(p, value) {
                    let t = p.target.unwrap();
                    self.close(i, Phase::Intrabar, t, ExitReason::TakeProfit);
                    return;
                }
                p.visit(value);
            }
            if self.config.backtest_mode == Mode::StopTarget {
                if let (Some(p), Some(h)) = (&self.position, self.config.risk.max_holding_bars) {
                    let held = i - p.entry + usize::from(p.entry_phase != Phase::Close);
                    if held >= h {
                        self.close(i, Phase::Close, b.close, ExitReason::MaxHolding);
                    }
                }
            }
        }
    }
    pub fn run_backtest(
        data: &Dataset,
        signals: &[SignalEvent],
        range: Range<usize>,
        c: &Config,
        boundary: BoundaryPolicy,
    ) -> Result<BacktestResult> {
        c.validate()?;
        run_prepared(&Prepared::new(data, c), signals, range, c, boundary)
    }
    pub fn run_prepared(
        prep: &Prepared<'_>,
        signals: &[SignalEvent],
        range: Range<usize>,
        c: &Config,
        boundary: BoundaryPolicy,
    ) -> Result<BacktestResult> {
        c.validate()?;
        ensure!(
            prep.atr_period == c.risk.atr_period && prep.atr.len() == prep.data.candles.len(),
            "prepared ATR does not match config and data"
        );
        ensure!(
            prep.data.pip_size == c.pip_size,
            "dataset and configuration pip size mismatch"
        );
        ensure!(
            signals.len() == prep.data.candles.len(),
            "signals length must equal candles"
        );
        ensure!(
            range.start <= range.end && range.end <= signals.len(),
            "invalid backtest range"
        );
        ensure!(
            boundary != BoundaryPolicy::AllowCross,
            "allow_cross requires full-backtest entry cohorts"
        );
        let mut e = Engine {
            prep,
            config: c,
            result: BacktestResult {
                start: range.start,
                end: range.end,
                ..Default::default()
            },
            position: None,
            next_id: 0,
            account: c
                .portfolio
                .as_ref()
                .map(|p| crate::portfolio::Account::new(p, c.pip_size, &c.costs)),
        };
        for i in range.clone() {
            e.gap(i);
            if c.execution.entry == EntryTiming::NextOpen && i > range.start {
                e.execute(signals[i - 1], i - 1, i, Phase::Open);
            }
            e.path(i);
            if signals[i].conflict {
                e.result.conflict_count += 1;
                e.result.rejected.push(Rejected {
                    decision_index: i,
                    execution_index: None,
                    reason: "conflicting signals".into(),
                });
            }
            if !signals[i].conflict && signals[i].signal != Signal::Hold {
                e.result.signal_count += 1;
                if c.execution.entry == EntryTiming::SameClose {
                    e.execute(signals[i], i, i, Phase::Close);
                } else if i + 1 == range.end {
                    e.result.rejected.push(Rejected {
                        decision_index: i,
                        execution_index: None,
                        reason: "no next open in scope".into(),
                    });
                }
            }
            if i + 1 == range.end && boundary == BoundaryPolicy::ForceClose {
                let reason = if range.end == signals.len() {
                    ExitReason::EndOfData
                } else {
                    ExitReason::DivisionBoundary
                };
                e.close(i, Phase::Close, prep.data.candles[i].close, reason);
            }
            if let Some(a) = &mut e.account {
                a.mark(
                    i,
                    prep.data.candles[i].close,
                    e.position.as_ref().map(|p| (p.entry_price, p.dir.sign())),
                );
            }
        }
        if !range.is_empty() && boundary != BoundaryPolicy::ForceClose {
            let i = range.end - 1;
            let reason = if range.end == signals.len() {
                ExitReason::EndOfData
            } else {
                ExitReason::DivisionBoundary
            };
            e.unresolved(i, reason);
        }
        e.result.portfolio = e.account.map(|a| a.report);
        Ok(e.result)
    }
}

pub mod metrics {
    use crate::{
        execution::{BacktestResult, Direction, ExitReason, Trade},
        statistics::{summarize, wilson, Interval, Summary},
    };
    use serde::{Deserialize, Serialize};
    use std::collections::BTreeMap;

    #[derive(Clone, Debug, Default, Serialize, Deserialize)]
    pub struct ExitBreakdown {
        pub trades: usize,
        pub profitable: usize,
        pub losing: usize,
        pub breakeven: usize,
        pub net_pips: f64,
    }
    impl ExitBreakdown {
        fn add(&mut self, net: f64) {
            self.trades += 1;
            if net > 0.0 {
                self.profitable += 1;
            } else if net < 0.0 {
                self.losing += 1;
            } else {
                self.breakeven += 1;
            }
            self.net_pips += net;
        }
    }
    fn exit_key(reason: ExitReason) -> &'static str {
        match reason {
            ExitReason::StopLoss => "stop_loss",
            ExitReason::TakeProfit => "take_profit",
            ExitReason::StopGap => "stop_gap",
            ExitReason::TargetGap => "target_gap",
            ExitReason::OppositeSignal => "opposite_signal",
            ExitReason::MaxHolding => "max_holding",
            ExitReason::EndOfData => "end_of_data",
            ExitReason::DivisionBoundary => "division_boundary",
            ExitReason::Ambiguous => "ambiguous",
        }
    }
    #[derive(Clone, Debug, Default, Serialize, Deserialize)]
    pub struct Metrics {
        pub exit_breakdown: BTreeMap<String, ExitBreakdown>,
        pub closed_trades: usize,
        pub long_trades: usize,
        pub short_trades: usize,
        pub wins: usize,
        pub losses: usize,
        pub breakevens: usize,
        pub net_positive: usize,
        /// Net P&L after costs, independent of the configured win definition.
        pub profitable_trades: usize,
        pub losing_trades: usize,
        pub timeout_profitable_trades: usize,
        pub timeout_losing_trades: usize,
        pub timeout_breakeven_trades: usize,
        pub timeout_net_pips: f64,
        pub tp: usize,
        pub sl: usize,
        pub timeout: usize,
        pub opposite_signal: usize,
        pub forced_exits: usize,
        pub ambiguous_trades: usize,
        pub unresolved: usize,
        pub rejected: usize,
        pub signal_count: usize,
        pub ignored_signals: usize,
        pub conflict_count: usize,
        pub win_rate: Option<f64>,
        pub net_positive_rate: Option<f64>,
        pub loss_rate: Option<f64>,
        pub win_rate_ci: Interval,
        pub total_net_pips: f64,
        pub gross_profit_pips: f64,
        pub gross_loss_pips: f64,
        pub profit_factor: Option<f64>,
        pub profit_factor_status: String,
        pub payoff_ratio: Option<f64>,
        pub max_realized_pip_drawdown: Option<f64>,
        pub statistics: BTreeMap<String, Summary>,
    }
    impl Metrics {
        pub fn mean(&self, name: &str) -> Option<f64> {
            self.statistics.get(name)?.mean
        }
    }
    pub fn calculate(result: &BacktestResult, confidence: f64) -> Metrics {
        let t = &result.trades;
        let mut exit_breakdown: BTreeMap<String, ExitBreakdown> = BTreeMap::new();
        for trade in t {
            exit_breakdown
                .entry(exit_key(trade.exit_reason).into())
                .or_default()
                .add(trade.net_pips);
        }
        let n = t.len();
        let wins = t.iter().filter(|t| t.is_win).count();
        let positive = t.iter().filter(|t| t.net_pips > 0.0).count();
        let losses = t.iter().filter(|t| t.net_pips < 0.0).count();
        let gain = t.iter().map(|t| t.net_pips.max(0.0)).sum::<f64>();
        let loss = t.iter().map(|t| (-t.net_pips).max(0.0)).sum::<f64>();
        let avg_win = if positive > 0 {
            Some(gain / positive as f64)
        } else {
            None
        };
        let avg_loss = if losses > 0 {
            Some(loss / losses as f64)
        } else {
            None
        };
        let pct = |x: usize| (n > 0).then_some(100.0 * x as f64 / n as f64);
        let count = |p: fn(&Trade) -> bool| t.iter().filter(|t| p(t)).count();
        let mut statistics = BTreeMap::new();
        type Extractor = fn(&Trade) -> Option<f64>;
        let items: [(&str, Extractor); 10] = [
            ("gross_pips", |t| Some(t.gross_pips)),
            ("net_pips", |t| Some(t.net_pips)),
            ("winning_pips", |t| (t.net_pips > 0.0).then_some(t.net_pips)),
            ("losing_pips", |t| (t.net_pips < 0.0).then_some(-t.net_pips)),
            ("mae_pips", |t| Some(t.mae_pips)),
            ("mfe_pips", |t| Some(t.mfe_pips)),
            ("realized_r", |t| t.realized_r),
            ("planned_rr", |t| t.planned_rr),
            ("holding_bars", |t| Some(t.holding_bars as f64)),
            ("initial_risk_pips", |t| t.initial_risk_pips),
        ];
        for (name, f) in items {
            statistics.insert(name.into(), summarize(t.iter().filter_map(f), confidence));
        }
        let mut sorted: Vec<_> = t.iter().collect();
        sorted.sort_by_key(|t| {
            (
                t.exit_index,
                match t.exit_phase {
                    crate::execution::Phase::Open => 0,
                    crate::execution::Phase::Intrabar => 1,
                    crate::execution::Phase::Close => 2,
                },
                t.trade_id,
            )
        });
        let mut cumulative = 0.0;
        let mut peak = 0.0f64;
        let mut max_dd = 0.0f64;
        for x in sorted {
            cumulative += x.net_pips;
            peak = peak.max(cumulative);
            max_dd = max_dd.max(peak - cumulative);
        }
        Metrics {
            exit_breakdown,
            closed_trades: n,
            long_trades: count(|t| t.direction == Direction::Long),
            short_trades: count(|t| t.direction == Direction::Short),
            wins,
            losses,
            breakevens: n - positive - losses,
            net_positive: positive,
            profitable_trades: positive,
            losing_trades: losses,
            timeout_profitable_trades: count(|t| {
                t.exit_reason == ExitReason::MaxHolding && t.net_pips > 0.0
            }),
            timeout_losing_trades: count(|t| {
                t.exit_reason == ExitReason::MaxHolding && t.net_pips < 0.0
            }),
            timeout_breakeven_trades: count(|t| {
                t.exit_reason == ExitReason::MaxHolding && t.net_pips == 0.0
            }),
            timeout_net_pips: t
                .iter()
                .filter(|t| t.exit_reason == ExitReason::MaxHolding)
                .map(|t| t.net_pips)
                .sum(),
            tp: count(|t| {
                matches!(
                    t.exit_reason,
                    ExitReason::TakeProfit | ExitReason::TargetGap
                )
            }),
            sl: count(|t| matches!(t.exit_reason, ExitReason::StopLoss | ExitReason::StopGap)),
            timeout: count(|t| t.exit_reason == ExitReason::MaxHolding),
            opposite_signal: count(|t| t.exit_reason == ExitReason::OppositeSignal),
            forced_exits: count(|t| t.is_forced_exit),
            ambiguous_trades: count(|t| t.is_ambiguous)
                + result
                    .unresolved
                    .iter()
                    .filter(|p| p.reason == ExitReason::Ambiguous)
                    .count(),
            unresolved: result.unresolved.len(),
            rejected: result.rejected.len(),
            signal_count: result.signal_count,
            ignored_signals: result.ignored_signals,
            conflict_count: result.conflict_count,
            win_rate: pct(wins),
            net_positive_rate: pct(positive),
            loss_rate: pct(losses),
            win_rate_ci: wilson(wins, n, confidence),
            total_net_pips: gain - loss,
            gross_profit_pips: gain,
            gross_loss_pips: loss,
            profit_factor: (loss > 0.0).then_some(gain / loss),
            profit_factor_status: if loss > 0.0 {
                "finite"
            } else if gain > 0.0 {
                "no_losses"
            } else if n == 0 {
                "no_trades"
            } else {
                "no_nonzero_returns"
            }
            .into(),
            payoff_ratio: avg_win.zip(avg_loss).map(|(a, b)| a / b),
            max_realized_pip_drawdown: (n > 0).then_some(max_dd),
            statistics,
        }
    }
    pub fn direction_result(result: &BacktestResult, d: Direction) -> BacktestResult {
        BacktestResult {
            trades: result
                .trades
                .iter()
                .filter(|t| t.direction == d)
                .cloned()
                .collect(),
            unresolved: result
                .unresolved
                .iter()
                .filter(|t| t.direction == d)
                .cloned()
                .collect(),
            start: result.start,
            end: result.end,
            ..Default::default()
        }
    }
    pub fn numeric_fields(m: &Metrics) -> BTreeMap<String, Option<f64>> {
        let mut map = BTreeMap::from([
            ("closed_trades".into(), Some(m.closed_trades as f64)),
            ("wins".into(), Some(m.wins as f64)),
            ("tp_achieved_trades".into(), Some(m.tp as f64)),
            ("sl_exit_trades".into(), Some(m.sl as f64)),
            ("max_holding_trades".into(), Some(m.timeout as f64)),
            ("profitable_trades".into(), Some(m.profitable_trades as f64)),
            ("losing_trades".into(), Some(m.losing_trades as f64)),
            (
                "timeout_profitable_trades".into(),
                Some(m.timeout_profitable_trades as f64),
            ),
            (
                "timeout_losing_trades".into(),
                Some(m.timeout_losing_trades as f64),
            ),
            (
                "timeout_breakeven_trades".into(),
                Some(m.timeout_breakeven_trades as f64),
            ),
            ("timeout_net_pips".into(), Some(m.timeout_net_pips)),
            ("win_rate".into(), m.win_rate),
            ("net_positive_rate".into(), m.net_positive_rate),
            ("loss_rate".into(), m.loss_rate),
            ("total_net_pips".into(), Some(m.total_net_pips)),
            ("profit_factor".into(), m.profit_factor),
            ("payoff_ratio".into(), m.payoff_ratio),
            (
                "max_realized_pip_drawdown".into(),
                m.max_realized_pip_drawdown,
            ),
            ("win_rate_ci_lower".into(), m.win_rate_ci.lower),
            ("win_rate_ci_upper".into(), m.win_rate_ci.upper),
            ("win_rate_ci_width".into(), m.win_rate_ci.width()),
            ("unresolved".into(), Some(m.unresolved as f64)),
            ("long_trades".into(), Some(m.long_trades as f64)),
            ("short_trades".into(), Some(m.short_trades as f64)),
            ("losses".into(), Some(m.losses as f64)),
            ("breakevens".into(), Some(m.breakevens as f64)),
            ("tp".into(), Some(m.tp as f64)),
            ("sl".into(), Some(m.sl as f64)),
            ("timeout".into(), Some(m.timeout as f64)),
            ("opposite_signal".into(), Some(m.opposite_signal as f64)),
            ("forced_exits".into(), Some(m.forced_exits as f64)),
            ("ambiguous_trades".into(), Some(m.ambiguous_trades as f64)),
            ("rejected".into(), Some(m.rejected as f64)),
            ("conflict_count".into(), Some(m.conflict_count as f64)),
            ("signal_count".into(), Some(m.signal_count as f64)),
            ("ignored_signals".into(), Some(m.ignored_signals as f64)),
            ("gross_profit_pips".into(), Some(m.gross_profit_pips)),
            ("gross_loss_pips".into(), Some(m.gross_loss_pips)),
        ]);
        for (name, s) in &m.statistics {
            for (prefix, v) in [
                ("mean", s.mean),
                ("std", s.std),
                ("median", s.median),
                ("min", s.min),
                ("max", s.max),
                ("p75", s.p75),
                ("p90", s.p90),
                ("p95", s.p95),
                ("ci_lower", s.ci.lower),
                ("ci_upper", s.ci.upper),
            ] {
                map.insert(format!("{prefix}_{name}"), v);
            }
        }
        map
    }
}

pub mod partition {
    use crate::{
        config::{DayType, PartialDivision, PartitionConfig, PartitionMode},
        data::Dataset,
        Result,
    };
    use anyhow::{ensure, Context};
    use chrono::{DateTime, Days, NaiveDate, Utc};
    use serde::{Deserialize, Serialize};
    use std::{collections::BTreeSet, ops::Range};

    #[derive(Clone, Debug, Serialize, Deserialize)]
    pub struct Division {
        pub division_id: usize,
        pub start_index: usize,
        pub end_index_exclusive: usize,
        pub start_time: Option<DateTime<Utc>>,
        pub end_time: Option<DateTime<Utc>>,
        pub candle_count: usize,
        pub observed_days: usize,
        pub calendar_start: Option<NaiveDate>,
        pub calendar_end_exclusive: Option<NaiveDate>,
        pub partial_division: bool,
        pub empty: bool,
    }
    impl Division {
        pub fn range(&self) -> Range<usize> {
            self.start_index..self.end_index_exclusive
        }
    }
    pub fn split(data: &Dataset, c: &PartitionConfig) -> Result<Vec<Division>> {
        let n = data.candles.len();
        if n == 0 {
            return Ok(vec![]);
        }
        let zone = c
            .timezone
            .parse::<chrono_tz::Tz>()
            .map_err(|_| anyhow::anyhow!("invalid timezone {}", c.timezone))?;
        let dates: Vec<_> = data
            .candles
            .iter()
            .map(|b| b.time.with_timezone(&zone).date_naive())
            .collect();
        ensure!(
            dates.windows(2).all(|w| w[0] <= w[1]),
            "local dates are not monotonic in selected timezone"
        );
        let mut out = Vec::new();
        let mut add = |start: usize,
                       end: usize,
                       partial: bool,
                       calendar_start: Option<NaiveDate>,
                       calendar_end: Option<NaiveDate>| {
            if partial && c.partial_division == PartialDivision::Drop {
                return;
            }
            let empty = start == end;
            out.push(Division {
                division_id: out.len() + 1,
                start_index: start,
                end_index_exclusive: end,
                start_time: (!empty).then(|| data.candles[start].time),
                end_time: (!empty).then(|| data.candles[end - 1].time),
                candle_count: end - start,
                observed_days: dates[start..end].iter().collect::<BTreeSet<_>>().len(),
                partial_division: partial,
                empty,
                calendar_start,
                calendar_end_exclusive: calendar_end,
            });
        };
        match c.mode {
            PartitionMode::EqualDivisions => {
                let k = c.n_divisions;
                ensure!(
                    k > 0 && k <= n,
                    "n_divisions must be between 1 and candle count"
                );
                for j in 0..k {
                    let start = (j as u128 * n as u128 / k as u128) as usize;
                    let end = ((j + 1) as u128 * n as u128 / k as u128) as usize;
                    add(start, end, false, None, None);
                }
            }
            PartitionMode::Bars => {
                let b = c.bars_per_division;
                ensure!(b > 0, "bars_per_division must be positive");
                let mut start = 0;
                while start < n {
                    let end = start.saturating_add(b).min(n);
                    add(start, end, end - start < b, None, None);
                    start = end;
                }
            }
            PartitionMode::Days => {
                let k = c.days_per_division;
                ensure!(k > 0, "days_per_division must be positive");
                if c.day_type == DayType::CalendarDays {
                    let first = dates[0];
                    let last = dates[n - 1];
                    let mut start_date = first;
                    let mut start = 0;
                    loop {
                        let end_date = start_date
                            .checked_add_days(Days::new(k as u64))
                            .context("calendar interval overflow")?;
                        let end = start + dates[start..].partition_point(|d| *d < end_date);
                        let partial = (last - start_date).num_days() + 1
                            < i64::try_from(k).context("day interval overflow")?;
                        add(start, end, partial, Some(start_date), Some(end_date));
                        if end_date > last {
                            break;
                        }
                        start = end;
                        start_date = end_date;
                    }
                } else {
                    let mut start = 0;
                    while start < n {
                        let mut end = start + 1;
                        let mut count = 1;
                        while end < n {
                            if dates[end] != dates[end - 1] {
                                if count == k {
                                    break;
                                }
                                count += 1;
                            }
                            end += 1;
                        }
                        add(
                            start,
                            end,
                            count < k,
                            Some(dates[start]),
                            dates[end - 1].succ_opt(),
                        );
                        start = end;
                    }
                }
            }
        }
        Ok(out)
    }
}

pub mod portfolio {
    //! Optional fixed-lot, single-instrument accounting. Marks use candle closes.
    use crate::config::{CostConfig, PortfolioConfig};
    use serde::{Deserialize, Serialize};

    #[derive(Clone, Debug, Serialize, Deserialize)]
    pub struct EquityPoint {
        pub bar: usize,
        pub equity: f64,
        pub margin: f64,
        pub free_margin: f64,
    }
    #[derive(Clone, Debug, Serialize, Deserialize)]
    pub struct PortfolioReport {
        pub initial_capital: f64,
        pub closed_trade_balance: f64,
        pub final_marked_equity: f64,
        pub position_units: f64,
        pub max_marked_drawdown: f64,
        pub max_marked_drawdown_pct: f64,
        pub margin_rejections: usize,
        pub margin_breach_bars: usize,
        pub status: String,
        pub equity_curve: Vec<EquityPoint>,
    }
    pub(crate) struct Account {
        cfg: PortfolioConfig,
        pip_value: f64,
        pip_size: f64,
        entry_fee: f64,
        peak: f64,
        pub report: PortfolioReport,
    }
    impl Account {
        pub(crate) fn new(c: &PortfolioConfig, pip_size: f64, cost: &CostConfig) -> Self {
            let units = c.position_size_lots * c.contract_size;
            let pip_value = units * pip_size * c.quote_to_account;
            Self {
                cfg: c.clone(),
                pip_size,
                pip_value,
                entry_fee: cost.entry_cost_pips() * pip_value,
                peak: c.initial_capital,
                report: PortfolioReport {
                    initial_capital: c.initial_capital,
                    closed_trade_balance: c.initial_capital,
                    final_marked_equity: c.initial_capital,
                    position_units: units,
                    max_marked_drawdown: 0.0,
                    max_marked_drawdown_pct: 0.0,
                    margin_rejections: 0,
                    margin_breach_bars: 0,
                    status: "ok".into(),
                    equity_curve: vec![],
                },
            }
        }
        fn margin(&self, price: f64) -> f64 {
            price * self.report.position_units * self.cfg.quote_to_account / self.cfg.leverage
        }
        pub(crate) fn admit(&mut self, entry: f64) -> bool {
            if self.report.status != "ok"
                || self.report.closed_trade_balance - self.entry_fee < self.margin(entry)
            {
                self.report.margin_rejections += 1;
                false
            } else {
                true
            }
        }
        pub(crate) fn realize(&mut self, net_pips: f64) {
            self.report.closed_trade_balance += net_pips * self.pip_value;
        }
        pub(crate) fn invalidate(&mut self) {
            self.report.status = "ambiguous_path_account_invalid".into();
        }
        pub(crate) fn mark(&mut self, bar: usize, close: f64, position: Option<(f64, f64)>) {
            if self.report.status != "ok" {
                return;
            }
            let (equity, margin) = if let Some((entry, sign)) = position {
                (
                    self.report.closed_trade_balance
                        + sign * (close - entry) / self.pip_size * self.pip_value
                        - self.entry_fee,
                    self.margin(close),
                )
            } else {
                (self.report.closed_trade_balance, 0.0)
            };
            self.report.final_marked_equity = equity;
            self.peak = self.peak.max(equity);
            let dd = self.peak - equity;
            self.report.max_marked_drawdown = self.report.max_marked_drawdown.max(dd);
            self.report.max_marked_drawdown_pct = self
                .report
                .max_marked_drawdown_pct
                .max(100.0 * dd / self.peak);
            let free = equity - margin;
            if free < 0.0 && margin > 0.0 {
                self.report.margin_breach_bars += 1;
            }
            if self.cfg.record_equity_curve {
                self.report.equity_curve.push(EquityPoint {
                    bar,
                    equity,
                    margin,
                    free_margin: free,
                });
            }
        }
    }
}

pub mod reports {
    //! Deterministic metric-major exports. Only the two named CSVs are written.
    use crate::{
        config::{Config, ReportCiMethod},
        data::Dataset,
        execution::{BacktestResult, Direction, ExitReason, Trade},
        metrics::{calculate, numeric_fields, Metrics},
        research::{ResearchResult, ScopeReport},
        statistics::{quantile, summarize, wilson},
        validation::Fold,
        Result,
    };
    use anyhow::{ensure, Context};
    use rand::{Rng, SeedableRng};
    use rand_chacha::ChaCha8Rng;
    use std::{
        collections::{BTreeMap, BTreeSet},
        fs::{self, OpenOptions},
        ops::Range,
        path::{Path, PathBuf},
        time::{SystemTime, UNIX_EPOCH},
    };

    pub const CORE_METRICS: [&str; 29] = [
        "win_rate_pct",
        "loss_rate_pct",
        "breakeven_rate_pct",
        "max_time_rate_pct",
        "max_time_win_pct",
        "max_time_loss_pct",
        "max_time_breakeven_pct",
        "trades",
        "profitable_trades",
        "losing_trades",
        "breakeven_trades",
        "max_time_trades",
        "max_time_profitable_trades",
        "max_time_losing_trades",
        "max_time_breakeven_trades",
        "total_net_pips",
        "mean_net_pips",
        "all_mean_mae_pips",
        "all_mean_mfe_pips",
        "all_mean_holding_bars",
        "winning_mean_mae_pips",
        "winning_mean_mfe_pips",
        "winning_mean_holding_bars",
        "losing_mean_mae_pips",
        "losing_mean_mfe_pips",
        "losing_mean_holding_bars",
        "max_time_mean_mae_pips",
        "max_time_mean_mfe_pips",
        "max_time_mean_holding_bars",
    ];
    const LEGACY: &[&str] = &[
        "closed_trades",
        "long_trades",
        "short_trades",
        "wins",
        "losses",
        "breakevens",
        "tp",
        "sl",
        "timeout",
        "opposite_signal",
        "forced_exits",
        "ambiguous_trades",
        "unresolved",
        "rejected",
        "signal_count",
        "ignored_signals",
        "conflict_count",
        "tp_achieved_trades",
        "sl_exit_trades",
        "max_holding_trades",
        "timeout_profitable_trades",
        "timeout_losing_trades",
        "timeout_breakeven_trades",
        "timeout_net_pips",
        "win_rate",
        "net_positive_rate",
        "loss_rate",
        "profit_factor",
        "payoff_ratio",
        "max_realized_pip_drawdown",
        "win_rate_ci_lower",
        "win_rate_ci_upper",
        "win_rate_ci_width",
        "gross_profit_pips",
        "gross_loss_pips",
        "consistency_status",
        "consistency_pass_ratio",
        "consistency_score",
        "eligible_divisions",
        "passing_divisions",
        "coverage",
        "positive_expectancy_ratio",
        "mean_expectancy_pips",
        "std_expectancy_pips",
        "screening_selected",
        "portfolio_initial_capital",
        "portfolio_closed_trade_balance",
        "portfolio_final_marked_equity",
        "portfolio_max_marked_drawdown",
        "portfolio_max_marked_drawdown_pct",
        "portfolio_margin_rejections",
        "portfolio_margin_breach_bars",
        "portfolio_status",
    ];
    const DIST: &[&str] = &[
        "gross_pips",
        "net_pips",
        "winning_pips",
        "losing_pips",
        "mae_pips",
        "mfe_pips",
        "realized_r",
        "planned_rr",
        "holding_bars",
        "initial_risk_pips",
    ];
    const PREFIX: &[&str] = &[
        "mean", "std", "median", "min", "max", "p75", "p90", "p95", "ci_lower", "ci_upper",
    ];

    pub fn known_metric(name: &str) -> bool {
        CORE_METRICS.contains(&name)
            || LEGACY.contains(&name)
            || PREFIX.iter().any(|p| {
                name.strip_prefix(&format!("{p}_"))
                    .is_some_and(|m| DIST.contains(&m))
            })
    }

    /// Numeric keys accepted by screening rules.
    pub fn known_screening_metric(name: &str) -> bool {
        let fields = numeric_fields(&Metrics::default());
        fields.contains_key(name)
            || PREFIX.iter().any(|p| {
                name.strip_prefix(&format!("{p}_"))
                    .is_some_and(|m| DIST.contains(&m))
            })
            || [
                "mean_net_pips",
                "realized_r_ci_lower",
                "consistency_pass_ratio",
                "consistency_score",
                "eligible_divisions",
                "passing_divisions",
                "coverage",
                "positive_expectancy_ratio",
                "mean_expectancy_pips",
                "std_expectancy_pips",
                "portfolio_initial_capital",
                "portfolio_closed_trade_balance",
                "portfolio_final_marked_equity",
                "portfolio_max_marked_drawdown",
                "portfolio_max_marked_drawdown_pct",
                "portfolio_margin_rejections",
                "portfolio_margin_breach_bars",
            ]
            .contains(&name)
    }

    #[derive(Clone, Debug)]
    pub struct ReportScope {
        pub scope: String,
        pub subset_id: String,
        pub range: Range<usize>,
        pub result: BacktestResult,
        pub metrics: Metrics,
    }
    impl ReportScope {
        pub fn from_result(
            scope: &str,
            id: &str,
            range: Range<usize>,
            result: BacktestResult,
            confidence: f64,
        ) -> Self {
            let metrics = calculate(&result, confidence);
            Self {
                scope: scope.into(),
                subset_id: id.into(),
                range,
                result,
                metrics,
            }
        }
        fn from_report(scope: &str, id: &str, r: &ScopeReport) -> Result<Self> {
            Ok(Self {
                scope: scope.into(),
                subset_id: id.into(),
                range: r.start_index..r.end_index_exclusive,
                result: r
                    .ledger
                    .clone()
                    .context("report requires retained scope ledger")?,
                metrics: r.metrics.clone(),
            })
        }
    }

    #[derive(Clone, Copy)]
    struct Sample {
        bar: usize,
        value: f64,
    }
    type Bounds = (
        Option<f64>,
        Option<f64>,
        Option<f64>,
        Option<f64>,
        &'static str,
    );
    type MetricRow = (String, String, String, String, usize, usize, Metric);

    #[derive(Clone)]
    struct Metric {
        name: String,
        unit: &'static str,
        value: Option<f64>,
        text: Option<String>,
        integer: bool,
        n: usize,
        ci: Option<Bounds>,
    }
    impl Metric {
        fn scalar(name: &str, unit: &'static str, value: Option<f64>, integer: bool) -> Self {
            Self {
                name: name.into(),
                unit,
                value,
                text: None,
                integer,
                n: 0,
                ci: None,
            }
        }
        fn value_string(&self) -> String {
            if let Some(s) = &self.text {
                return s.clone();
            }
            match self.value.filter(|x| x.is_finite()) {
                Some(v) if self.integer => format!("{v:.0}"),
                Some(v) => format!("{v:.6}"),
                None => String::new(),
            }
        }
    }
    fn fmt(v: Option<f64>) -> String {
        v.filter(|x| x.is_finite())
            .map(|x| format!("{x:.6}"))
            .unwrap_or_default()
    }

    fn samples_for<F>(trades: &[Trade], mut f: F) -> Vec<Sample>
    where
        F: FnMut(&Trade) -> Option<f64>,
    {
        trades
            .iter()
            .filter_map(|t| {
                f(t).filter(|x| x.is_finite()).map(|value| Sample {
                    bar: t.entry_index,
                    value,
                })
            })
            .collect()
    }
    fn make_rate<F, P>(
        name: &str,
        trades: &[Trade],
        include: F,
        predicate: P,
    ) -> (Metric, Vec<Sample>)
    where
        F: Fn(&Trade) -> bool,
        P: Fn(&Trade) -> bool,
    {
        let samples = samples_for(trades, |t| {
            include(t).then(|| if predicate(t) { 100.0 } else { 0.0 })
        });
        let n = samples.len();
        let k = samples.iter().filter(|s| s.value > 0.0).count();
        let a = wilson(k, n, 0.90);
        let b = wilson(k, n, 0.95);
        let mut m = Metric::scalar(
            name,
            "percent",
            (n > 0).then_some(100.0 * k as f64 / n as f64),
            false,
        );
        m.n = n;
        m.ci = Some((a.lower, a.upper, b.lower, b.upper, "Wilson"));
        (m, samples)
    }
    fn make_mean<F>(name: &str, unit: &'static str, trades: &[Trade], f: F) -> (Metric, Vec<Sample>)
    where
        F: FnMut(&Trade) -> Option<f64>,
    {
        let samples = samples_for(trades, f);
        let a = summarize(samples.iter().map(|s| s.value), 0.90);
        let b = summarize(samples.iter().map(|s| s.value), 0.95);
        let mut m = Metric::scalar(name, unit, a.mean, false);
        m.n = samples.len();
        m.ci = Some((a.ci.lower, a.ci.upper, b.ci.lower, b.ci.upper, "Student t"));
        (m, samples)
    }

    // Percentile moving-block bootstrap of entry-indexed observations. Empty bars
    // stay in the timeline. A metric's denominator is recomputed per replicate.
    fn bootstrap_bounds(
        samples: &[Sample],
        range: Range<usize>,
        c: &Config,
    ) -> (Option<f64>, Option<f64>, Option<f64>, Option<f64>) {
        let n = range.len();
        let block = c.statistics.bootstrap_block_size_bars;
        let missing = (None, None, None, None);
        if block == 0 || block > n || n / block < c.statistics.min_bootstrap_blocks {
            return missing;
        }
        let occupied: BTreeSet<_> = samples
            .iter()
            .filter(|s| range.contains(&s.bar))
            .map(|s| (s.bar - range.start) / block)
            .collect();
        if occupied.len() < c.statistics.min_bootstrap_blocks {
            return missing;
        }
        let mut sums = vec![0.0; n + 1];
        let mut counts = vec![0usize; n + 1];
        for s in samples.iter().filter(|s| range.contains(&s.bar)) {
            let i = s.bar - range.start + 1;
            sums[i] += s.value;
            counts[i] += 1;
        }
        for i in 1..=n {
            sums[i] += sums[i - 1];
            counts[i] += counts[i - 1];
        }
        let mut rng = ChaCha8Rng::seed_from_u64(c.statistics.seed);
        let mut replicates = Vec::with_capacity(c.statistics.bootstrap_repetitions);
        for _ in 0..c.statistics.bootstrap_repetitions {
            let (mut remaining, mut sum, mut count) = (n, 0.0, 0usize);
            while remaining > 0 {
                let start = rng.gen_range(0..=n - block);
                let len = remaining.min(block);
                sum += sums[start + len] - sums[start];
                count += counts[start + len] - counts[start];
                remaining -= len;
            }
            if count > 0 {
                replicates.push(sum / count as f64);
            }
        }
        if (replicates.len() as f64)
            < c.statistics.bootstrap_repetitions as f64 * c.statistics.min_valid_replicate_ratio
        {
            return missing;
        }
        replicates.sort_by(f64::total_cmp);
        (
            quantile(&replicates, 0.05),
            quantile(&replicates, 0.95),
            quantile(&replicates, 0.025),
            quantile(&replicates, 0.975),
        )
    }

    fn core_metrics(trades: &[Trade], range: Range<usize>, c: &Config) -> Vec<Metric> {
        let all = |_: &Trade| true;
        let timeout = |t: &Trade| t.exit_reason == ExitReason::MaxHolding;
        let win = |t: &Trade| t.net_pips > 0.0;
        let loss = |t: &Trade| t.net_pips < 0.0;
        let flat = |t: &Trade| t.net_pips == 0.0;
        let mut rates = vec![
            make_rate("win_rate_pct", trades, all, win),
            make_rate("loss_rate_pct", trades, all, loss),
            make_rate("breakeven_rate_pct", trades, all, flat),
            make_rate("max_time_rate_pct", trades, all, timeout),
            make_rate("max_time_win_pct", trades, timeout, win),
            make_rate("max_time_loss_pct", trades, timeout, loss),
            make_rate("max_time_breakeven_pct", trades, timeout, flat),
        ];
        rates.push(make_mean("mean_net_pips", "pips", trades, |t| {
            Some(t.net_pips)
        }));
        for group in ["all", "winning", "losing", "max_time"] {
            for field in ["mae_pips", "mfe_pips", "holding_bars"] {
                let name = format!("{group}_mean_{field}");
                let unit = if field == "holding_bars" {
                    "bars"
                } else {
                    "pips"
                };
                rates.push(make_mean(&name, unit, trades, |t| {
                    let in_group = match group {
                        "winning" => win(t),
                        "losing" => loss(t),
                        "max_time" => timeout(t),
                        _ => true,
                    };
                    in_group.then_some(match field {
                        "mae_pips" => t.mae_pips,
                        "mfe_pips" => t.mfe_pips,
                        _ => t.holding_bars as f64,
                    })
                }));
            }
        }
        if c.report.ci_method == ReportCiMethod::BlockBootstrap {
            for (m, samples) in &mut rates {
                let (a, b, d, e) = bootstrap_bounds(samples, range.clone(), c);
                m.ci = Some((a, b, d, e, "moving_block_bootstrap"));
            }
        }
        let n = trades.len();
        let nw = trades.iter().filter(|t| win(t)).count();
        let nl = trades.iter().filter(|t| loss(t)).count();
        let nt = trades.iter().filter(|t| timeout(t)).count();
        let tw = trades.iter().filter(|t| timeout(t) && win(t)).count();
        let tl = trades.iter().filter(|t| timeout(t) && loss(t)).count();
        let mut out: Vec<Metric> = rates.into_iter().map(|(m, _)| m).collect();
        for (name, count) in [
            ("trades", n),
            ("profitable_trades", nw),
            ("losing_trades", nl),
            ("breakeven_trades", n - nw - nl),
            ("max_time_trades", nt),
            ("max_time_profitable_trades", tw),
            ("max_time_losing_trades", tl),
            ("max_time_breakeven_trades", nt - tw - tl),
        ] {
            out.push(Metric::scalar(name, "trades", Some(count as f64), true));
        }
        out.push(Metric::scalar(
            "total_net_pips",
            "pips",
            Some(trades.iter().map(|t| t.net_pips).sum()),
            false,
        ));
        out
    }

    fn unit_for(name: &str) -> &'static str {
        if name.contains("status") || name == "screening_selected" {
            "category"
        } else if name.contains("pct")
            || matches!(
                name,
                "win_rate"
                    | "net_positive_rate"
                    | "loss_rate"
                    | "win_rate_ci_lower"
                    | "win_rate_ci_upper"
                    | "win_rate_ci_width"
            )
        {
            "percent"
        } else if name.contains("pips") || name.contains("pip_drawdown") {
            "pips"
        } else if name.contains("bars") {
            "bars"
        } else if name.starts_with("portfolio_")
            && !name.contains("rejections")
            && !name.contains("breach_bars")
        {
            "account_currency"
        } else if name.contains("factor")
            || name.contains("ratio")
            || name.contains("realized_r")
            || name.contains("planned_rr")
            || name.contains("score")
            || name == "coverage"
        {
            "ratio"
        } else {
            "trades"
        }
    }

    fn extra_metric(name: &str, scope: &ReportScope, research: Option<&ResearchResult>) -> Metric {
        let fields = numeric_fields(&scope.metrics);
        let mut value = fields.get(name).copied().flatten();
        let mut text = None;
        if let Some(r) = research {
            match name {
                "consistency_status" => {
                    text = Some(
                        match r.consistency.status {
                            crate::research::Status::Consistent => "consistent",
                            crate::research::Status::NotConsistent => "not_consistent",
                            crate::research::Status::InsufficientData => "insufficient_data",
                        }
                        .into(),
                    )
                }
                "consistency_pass_ratio" => value = r.consistency.pass_ratio,
                "consistency_score" => value = r.consistency.score,
                "eligible_divisions" => value = Some(r.consistency.eligible_divisions as f64),
                "passing_divisions" => value = Some(r.consistency.passing_divisions as f64),
                "coverage" => value = r.consistency.coverage,
                "positive_expectancy_ratio" => value = r.consistency.positive_expectancy_ratio,
                "mean_expectancy_pips" => value = r.consistency.expectancy_pips.mean,
                "std_expectancy_pips" => value = r.consistency.expectancy_pips.std,
                "screening_selected" => text = Some(r.screening.selected.to_string()),
                _ => {}
            }
        }
        if let Some(p) = &scope.result.portfolio {
            value = match name {
                "portfolio_initial_capital" => Some(p.initial_capital),
                "portfolio_closed_trade_balance" => Some(p.closed_trade_balance),
                "portfolio_final_marked_equity" => Some(p.final_marked_equity),
                "portfolio_max_marked_drawdown" => Some(p.max_marked_drawdown),
                "portfolio_max_marked_drawdown_pct" => Some(p.max_marked_drawdown_pct),
                "portfolio_margin_rejections" => Some(p.margin_rejections as f64),
                "portfolio_margin_breach_bars" => Some(p.margin_breach_bars as f64),
                _ => value,
            };
            if p.status != "ok" && name.starts_with("portfolio_") && name != "portfolio_status" {
                value = None;
            }
            if name == "portfolio_status" {
                text = Some(p.status.clone());
            }
        }
        let integer = matches!(
            name,
            "closed_trades"
                | "long_trades"
                | "short_trades"
                | "wins"
                | "losses"
                | "breakevens"
                | "tp"
                | "sl"
                | "timeout"
                | "opposite_signal"
                | "forced_exits"
                | "ambiguous_trades"
                | "unresolved"
                | "rejected"
                | "signal_count"
                | "ignored_signals"
                | "conflict_count"
                | "tp_achieved_trades"
                | "sl_exit_trades"
                | "max_holding_trades"
                | "timeout_profitable_trades"
                | "timeout_losing_trades"
                | "timeout_breakeven_trades"
                | "eligible_divisions"
                | "passing_divisions"
                | "portfolio_margin_rejections"
                | "portfolio_margin_breach_bars"
        );
        let mut m = Metric::scalar(name, unit_for(name), value, integer);
        if matches!(
            name,
            "consistency_status" | "screening_selected" | "portfolio_status"
        ) {
            m.unit = "category";
        }
        m.text = text;
        m
    }

    fn add_directions(scopes: &mut Vec<ReportScope>, base: &ReportScope, c: &Config) {
        for (suffix, direction) in [("long", Direction::Long), ("short", Direction::Short)] {
            let result = crate::metrics::direction_result(&base.result, direction);
            scopes.push(ReportScope::from_result(
                &format!("{}_{suffix}", base.scope),
                &base.subset_id,
                base.range.clone(),
                result,
                c.statistics.confidence,
            ));
        }
    }

    fn division_aggregates(data: &Dataset, divisions: &[ReportScope], c: &Config) -> Vec<Metric> {
        let _ = (data, c);
        let by_division: Vec<BTreeMap<String, Metric>> = divisions
            .iter()
            .map(|d| {
                core_metrics(&d.result.trades, d.range.clone(), c)
                    .into_iter()
                    .map(|m| (m.name.clone(), m))
                    .collect()
            })
            .collect();
        let mut output = Vec::new();
        for core in CORE_METRICS {
            let vals: Vec<f64> = by_division
                .iter()
                .filter_map(|d| d.get(core)?.value)
                .collect();
            let s = summarize(vals.iter().copied(), 0.90);
            let s95 = summarize(vals.iter().copied(), 0.95);
            let unit = by_division
                .iter()
                .find_map(|d| d.get(core).map(|m| m.unit))
                .unwrap_or("trades");
            for (prefix, v) in [
                ("mean", s.mean),
                ("std", s.std),
                ("min", s.min),
                ("max", s.max),
                ("median", s.median),
                ("range", s.range),
                ("valid_count", Some(s.count as f64)),
            ] {
                let mut m = Metric::scalar(
                    &format!("division_{prefix}_{core}"),
                    if prefix == "valid_count" {
                        "divisions"
                    } else {
                        unit
                    },
                    v,
                    prefix == "valid_count",
                );
                if prefix == "mean" {
                    m.n = s.count;
                }
                if prefix == "mean" {
                    m.ci = Some((
                        s.ci.lower,
                        s.ci.upper,
                        s95.ci.lower,
                        s95.ci.upper,
                        "division_student_t",
                    ));
                }
                output.push(m);
            }
        }
        output
    }

    fn scope_rank(s: &str) -> usize {
        match s {
            "overall" => 0,
            "overall_long" => 1,
            "overall_short" => 2,
            "division" => 3,
            "division_long" => 4,
            "division_short" => 5,
            "division_aggregate" => 6,
            "walk_forward_validation" => 7,
            "walk_forward_validation_long" => 8,
            "walk_forward_validation_short" => 9,
            "walk_forward_test" => 10,
            "walk_forward_test_long" => 11,
            "walk_forward_test_short" => 12,
            _ => 99,
        }
    }
    fn subset_number(s: &str) -> usize {
        s.parse().unwrap_or(0)
    }

    pub fn write_research(
        path: &Path,
        data: &Dataset,
        r: &ResearchResult,
        c: &Config,
    ) -> Result<()> {
        let mut scopes = vec![ReportScope::from_report("overall", "overall", &r.overall)?];
        let mut divisions = Vec::new();
        for d in &r.divisions {
            let s = ReportScope::from_report(
                "division",
                &d.division.division_id.to_string(),
                &d.scope,
            )?;
            divisions.push(s.clone());
            scopes.push(s);
        }
        if c.report.include_directional {
            for base in scopes.clone() {
                add_directions(&mut scopes, &base, c);
            }
        }
        let aggregates = if c.report.include_division_statistics {
            division_aggregates(data, &divisions, c)
        } else {
            Vec::new()
        };
        write_scopes(path, data, &scopes, &aggregates, Some(r), c)
    }

    pub fn write_backtest(
        path: &Path,
        data: &Dataset,
        r: &BacktestResult,
        c: &Config,
    ) -> Result<()> {
        let base = ReportScope::from_result(
            "overall",
            "overall",
            0..data.candles.len(),
            r.clone(),
            c.statistics.confidence,
        );
        let mut scopes = vec![base.clone()];
        if c.report.include_directional {
            add_directions(&mut scopes, &base, c);
        }
        write_scopes(path, data, &scopes, &[], None, c)
    }

    pub fn write_folds(path: &Path, data: &Dataset, folds: &[Fold], c: &Config) -> Result<()> {
        let mut scopes = Vec::new();
        for f in folds {
            let id = f.fold_id.to_string();
            if let Some(v) = &f.validation_report {
                scopes.push(ReportScope::from_report("walk_forward_validation", &id, v)?);
            }
            scopes.push(ReportScope::from_report(
                "walk_forward_test",
                &id,
                &f.test_report,
            )?);
        }
        if c.report.include_directional {
            for base in scopes.clone() {
                add_directions(&mut scopes, &base, c);
            }
        }
        write_scopes(path, data, &scopes, &[], None, c)
    }

    fn times(data: &Dataset, range: &Range<usize>) -> (String, String) {
        if range.is_empty() || range.end > data.candles.len() {
            return (String::new(), String::new());
        }
        let format = |i: usize| {
            data.candles[i]
                .time
                .to_rfc3339_opts(chrono::SecondsFormat::Secs, true)
        };
        (format(range.start), format(range.end - 1))
    }

    fn write_scopes(
        path: &Path,
        data: &Dataset,
        scopes: &[ReportScope],
        aggregates: &[Metric],
        research: Option<&ResearchResult>,
        c: &Config,
    ) -> Result<()> {
        let mut scopes = scopes.to_vec();
        scopes.sort_by_key(|s| (scope_rank(&s.scope), subset_number(&s.subset_id)));
        let mut extras: BTreeSet<String> = c.report.additional_metrics.iter().cloned().collect();
        for name in CORE_METRICS {
            extras.remove(name);
        }
        let mut names: Vec<String> = CORE_METRICS.iter().map(|s| s.to_string()).collect();
        names.extend(extras);
        let mut rows: BTreeMap<String, Vec<MetricRow>> = BTreeMap::new();
        for scope in &scopes {
            let (first, last) = times(data, &scope.range);
            let trades = scope.result.trades.len();
            let max_time = scope
                .result
                .trades
                .iter()
                .filter(|t| t.exit_reason == ExitReason::MaxHolding)
                .count();
            let mut metrics: BTreeMap<String, Metric> =
                core_metrics(&scope.result.trades, scope.range.clone(), c)
                    .into_iter()
                    .map(|m| (m.name.clone(), m))
                    .collect();
            for name in &names {
                let m = metrics.remove(name).unwrap_or_else(|| {
                    extra_metric(
                        name,
                        scope,
                        if scope.scope == "overall" {
                            research
                        } else {
                            None
                        },
                    )
                });
                rows.entry(name.clone()).or_default().push((
                    scope.scope.clone(),
                    scope.subset_id.clone(),
                    first.clone(),
                    last.clone(),
                    trades,
                    max_time,
                    m,
                ));
            }
        }
        let mut order = names;
        if !aggregates.is_empty() {
            let mut sorted = aggregates.to_vec();
            sorted.sort_by(|a, b| a.name.cmp(&b.name));
            let range = scopes.iter().filter(|s| s.scope == "division").fold(
                None,
                |r: Option<Range<usize>>, s| {
                    Some(match r {
                        Some(r) => r.start.min(s.range.start)..r.end.max(s.range.end),
                        None => s.range.clone(),
                    })
                },
            );
            let (first, last) = range.map(|r| times(data, &r)).unwrap_or_default();
            for m in sorted {
                order.push(m.name.clone());
                rows.entry(m.name.clone()).or_default().push((
                    "division_aggregate".into(),
                    "all_divisions".into(),
                    first.clone(),
                    last.clone(),
                    0,
                    0,
                    m,
                ));
            }
        }
        write_pair(path, |summary, confidence| {
            let mut sw = csv::Writer::from_writer(summary);
            let mut cw = csv::Writer::from_writer(confidence);
            sw.write_record([
                "metric",
                "strategy_id",
                "symbol",
                "timeframe",
                "scope",
                "subset_id",
                "unit",
                "first_candle_time",
                "last_candle_time",
                "value",
            ])?;
            cw.write_record([
                "metric",
                "strategy_id",
                "symbol",
                "timeframe",
                "scope",
                "subset_id",
                "unit",
                "first_candle_time",
                "last_candle_time",
                "closed_trades",
                "max_time_trades",
                "valid_n",
                "estimate",
                "ci90_lower",
                "ci90_upper",
                "ci95_lower",
                "ci95_upper",
                "method",
            ])?;
            for name in &order {
                if let Some(entries) = rows.get(name) {
                    for (scope, id, first, last, n, nt, m) in entries {
                        let prefix = [
                            name.as_str(),
                            &c.strategy_id,
                            &data.symbol,
                            &data.timeframe,
                            scope,
                            id,
                            m.unit,
                            first,
                            last,
                        ];
                        let mut record: Vec<String> =
                            prefix.iter().map(|s| s.to_string()).collect();
                        record.push(m.value_string());
                        sw.write_record(&record)?;
                        if let Some((a, b, d, e, method)) = m.ci {
                            let mut record: Vec<String> =
                                prefix.iter().map(|s| s.to_string()).collect();
                            record.extend([
                                n.to_string(),
                                nt.to_string(),
                                m.n.to_string(),
                                fmt(m.value),
                                fmt(a),
                                fmt(b),
                                fmt(d),
                                fmt(e),
                                method.to_string(),
                            ]);
                            cw.write_record(&record)?;
                        }
                    }
                }
            }
            sw.flush()?;
            cw.flush()?;
            Ok(())
        })
    }

    // Stage both files before replacing either destination. Restore previous files
    // on a failed rename. Files outside the two reserved names are never removed.
    fn write_pair<F>(dir: &Path, write: F) -> Result<()>
    where
        F: FnOnce(&mut fs::File, &mut fs::File) -> Result<()>,
    {
        fs::create_dir_all(dir).with_context(|| format!("create {}", dir.display()))?;
        let stamp = SystemTime::now().duration_since(UNIX_EPOCH)?.as_nanos();
        let tag = format!("{}.{}", std::process::id(), stamp);
        let dest = [
            dir.join("summary.csv"),
            dir.join("confidence_intervals.csv"),
        ];
        let temp: [PathBuf; 2] = [
            dir.join(format!(".summary.{tag}.tmp")),
            dir.join(format!(".confidence.{tag}.tmp")),
        ];
        let backup: [PathBuf; 2] = [
            dir.join(format!(".summary.{tag}.bak")),
            dir.join(format!(".confidence.{tag}.bak")),
        ];
        for p in &dest {
            ensure!(
                !p.exists() || p.is_file(),
                "report destination is not a file: {}",
                p.display()
            );
        }
        let mut created = [false; 2];
        let staged = (|| -> Result<()> {
            let mut a = OpenOptions::new()
                .write(true)
                .create_new(true)
                .open(&temp[0])?;
            created[0] = true;
            let mut b = OpenOptions::new()
                .write(true)
                .create_new(true)
                .open(&temp[1])?;
            created[1] = true;
            write(&mut a, &mut b)?;
            a.sync_all()?;
            b.sync_all()?;
            Ok(())
        })();
        if let Err(e) = staged {
            for i in 0..2 {
                if created[i] {
                    let _ = fs::remove_file(&temp[i]);
                }
            }
            return Err(e).context("stage CSV report pair");
        }
        let mut backed = [false; 2];
        let mut installed = [false; 2];
        let commit = (|| -> Result<()> {
            for i in 0..2 {
                if dest[i].exists() {
                    fs::rename(&dest[i], &backup[i])?;
                    backed[i] = true;
                }
            }
            for i in 0..2 {
                fs::rename(&temp[i], &dest[i])?;
                installed[i] = true;
            }
            Ok(())
        })();
        if let Err(e) = commit {
            let mut recovery = Vec::new();
            for i in 0..2 {
                if installed[i] {
                    if let Err(x) = fs::remove_file(&dest[i]) {
                        recovery.push(x.to_string());
                    }
                }
                if backed[i] {
                    if let Err(x) = fs::rename(&backup[i], &dest[i]) {
                        recovery.push(format!(
                            "restore {} from {}: {x}",
                            dest[i].display(),
                            backup[i].display()
                        ));
                    }
                }
                let _ = fs::remove_file(&temp[i]);
            }
            return Err(e).context(format!(
                "commit CSV report pair; recovery issues: {recovery:?}"
            ));
        }
        for i in 0..2 {
            if backed[i] {
                let _ = fs::remove_file(&backup[i]);
            }
        }
        Ok(())
    }

    /// Public description of a registered export metric.
    #[derive(Clone, Debug)]
    pub struct MetricDefinition {
        pub name: String,
        pub unit: &'static str,
        pub has_interval: bool,
    }

    /// The metric registry, in export order for core metrics and lexical order for extras.
    pub fn metric_registry() -> Vec<MetricDefinition> {
        let mut extra: BTreeSet<String> = LEGACY.iter().map(|s| s.to_string()).collect();
        for prefix in PREFIX {
            for field in DIST {
                extra.insert(format!("{prefix}_{field}"));
            }
        }
        for name in CORE_METRICS {
            extra.remove(name);
        }
        CORE_METRICS
            .iter()
            .map(|s| s.to_string())
            .chain(extra)
            .map(|name| {
                let has_interval = CORE_METRICS[..7].contains(&name.as_str())
                    || name == "mean_net_pips"
                    || name.starts_with("all_mean_")
                    || name.starts_with("winning_mean_")
                    || name.starts_with("losing_mean_")
                    || name.starts_with("max_time_mean_");
                MetricDefinition {
                    unit: unit_for(&name),
                    name,
                    has_interval,
                }
            })
            .collect()
    }

    /// One metric and its optional 90%/95% intervals for a single scope.
    #[derive(Clone, Debug)]
    pub struct CompactMetric {
        pub name: String,
        pub unit: &'static str,
        pub value: Option<f64>,
        pub category: Option<String>,
        pub valid_n: usize,
        pub interval: Option<CompactInterval>,
    }

    #[derive(Clone, Debug)]
    pub struct CompactInterval {
        pub lower_90: Option<f64>,
        pub upper_90: Option<f64>,
        pub lower_95: Option<f64>,
        pub upper_95: Option<f64>,
        pub method: &'static str,
    }

    /// Build metric values for one scope. Research-wide fields are available only
    /// when a ResearchResult is supplied for the overall scope.
    pub fn build_scope_metrics(
        scope: &ReportScope,
        c: &Config,
        research: Option<&ResearchResult>,
    ) -> Vec<CompactMetric> {
        let mut metrics = core_metrics(&scope.result.trades, scope.range.clone(), c);
        let mut extras: BTreeSet<_> = c.report.additional_metrics.iter().cloned().collect();
        for name in CORE_METRICS {
            extras.remove(name);
        }
        metrics.extend(
            extras
                .iter()
                .map(|name| extra_metric(name, scope, research)),
        );
        metrics
            .into_iter()
            .map(|m| CompactMetric {
                name: m.name,
                unit: m.unit,
                value: m.value,
                category: m.text,
                valid_n: m.n,
                interval: m.ci.map(|(a, b, d, e, method)| CompactInterval {
                    lower_90: a,
                    upper_90: b,
                    lower_95: d,
                    upper_95: e,
                    method,
                }),
            })
            .collect()
    }
}

pub mod research {
    use crate::{
        config::*,
        data::Dataset,
        execution::{run_prepared, BacktestResult, Direction, ExitReason, Prepared},
        metrics::{calculate, direction_result, numeric_fields, Metrics},
        partition::{split, Division},
        statistics::{bootstrap, summarize, BootstrapReport, Interval, Summary},
        strategy::SignalEvent,
        Result,
    };
    use anyhow::ensure;
    use serde::{Deserialize, Serialize};
    use std::{collections::BTreeMap, ops::Range};

    #[derive(Clone, Debug, Serialize, Deserialize)]
    pub struct ScopeReport {
        pub portfolio: Option<crate::portfolio::PortfolioReport>,
        pub metrics: Metrics,
        pub long_metrics: Metrics,
        pub short_metrics: Metrics,
        pub bootstrap: Vec<BootstrapReport>,
        pub start_index: usize,
        pub end_index_exclusive: usize,
        #[serde(skip_serializing_if = "Option::is_none")]
        pub ledger: Option<BacktestResult>,
    }
    impl ScopeReport {
        pub fn ci(&self, metric: &str, c: &Config) -> Option<&Interval> {
            if c.statistics.screening_ci == ConfidenceMethod::BlockBootstrap {
                self.bootstrap
                    .first()?
                    .metrics
                    .get(metric)
                    .map(|m| &m.interval)
            } else if metric == "win_rate" {
                Some(&self.metrics.win_rate_ci)
            } else {
                self.metrics.statistics.get(metric).map(|s| &s.ci)
            }
        }
    }
    #[derive(Clone, Debug, Serialize, Deserialize)]
    pub struct Check {
        pub name: String,
        pub passed: bool,
        pub observed: Option<f64>,
        pub op: Comparison,
        pub threshold: f64,
        pub reason: Option<String>,
    }
    fn check(name: &str, observed: Option<f64>, op: Comparison, threshold: f64) -> Check {
        let passed = observed.is_some_and(|x| match op {
            Comparison::Gt => x > threshold,
            Comparison::Ge => x >= threshold,
            Comparison::Lt => x < threshold,
            Comparison::Le => x <= threshold,
        });
        Check {
            name: name.into(),
            passed,
            observed,
            op,
            threshold,
            reason: if passed {
                None
            } else if observed.is_none() {
                Some("missing_metric".into())
            } else {
                Some("threshold_not_met".into())
            },
        }
    }
    fn opt_check(
        checks: &mut Vec<Check>,
        name: &str,
        value: Option<f64>,
        op: Comparison,
        t: Option<f64>,
    ) {
        if let Some(t) = t {
            checks.push(check(name, value, op, t));
        }
    }
    #[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
    #[serde(rename_all = "snake_case")]
    pub enum Status {
        Consistent,
        NotConsistent,
        InsufficientData,
    }
    #[derive(Clone, Debug, Serialize, Deserialize)]
    pub struct DivisionReport {
        pub division: Division,
        pub scope: ScopeReport,
        pub boundary_crossing_count: usize,
        pub boundary_censored_count: usize,
        pub eligible: bool,
        pub passed: bool,
        pub checks: Vec<Check>,
    }
    #[derive(Clone, Debug, Serialize, Deserialize)]
    pub struct ConsistencyReport {
        pub status: Status,
        pub total_divisions: usize,
        pub eligible_divisions: usize,
        pub passing_divisions: usize,
        pub failing_divisions: usize,
        pub insufficient_divisions: usize,
        pub coverage: Option<f64>,
        pub pass_ratio: Option<f64>,
        pub win_rate: Summary,
        pub expectancy_pips: Summary,
        pub positive_expectancy_ratio: Option<f64>,
        pub recent_mean_expectancy: Option<f64>,
        pub earlier_mean_expectancy: Option<f64>,
        pub overall_checks: Vec<Check>,
        pub stability_checks: Vec<Check>,
        pub failure_reasons: Vec<String>,
        pub score: Option<f64>,
    }
    #[derive(Clone, Debug, Serialize, Deserialize)]
    pub struct ScreeningReport {
        pub selected: bool,
        pub checks: Vec<Check>,
        pub any_of_groups: Vec<Vec<Check>>,
        pub failure_reasons: Vec<String>,
    }
    #[derive(Clone, Debug, Serialize, Deserialize)]
    pub struct ResearchResult {
        pub strategy_id: String,
        pub strategy_name: String,
        pub symbol: String,
        pub timeframe: String,
        pub config: Config,
        pub overall: ScopeReport,
        pub divisions: Vec<DivisionReport>,
        pub pooled_divisions: ScopeReport,
        pub division_statistics: BTreeMap<String, Summary>,
        pub consistency: ConsistencyReport,
        pub screening: ScreeningReport,
        pub division_kind: String,
        pub dropped_candles: usize,
    }
    pub fn scope_report(
        r: &BacktestResult,
        timeline: Range<usize>,
        c: &Config,
        retain_ledger: bool,
    ) -> ScopeReport {
        let confidence = c.statistics.confidence;
        let mut bs = Vec::new();
        if c.statistics.bootstrap_enabled {
            let mut sizes = vec![c.statistics.bootstrap_block_size_bars];
            for &b in &c.statistics.additional_block_sizes {
                if !sizes.contains(&b) {
                    sizes.push(b);
                }
            }
            for b in sizes {
                bs.push(bootstrap(&r.trades, timeline.clone(), b, &c.statistics));
            }
        }
        ScopeReport {
            portfolio: r.portfolio.clone(),
            metrics: calculate(r, confidence),
            long_metrics: calculate(&direction_result(r, Direction::Long), confidence),
            short_metrics: calculate(&direction_result(r, Direction::Short), confidence),
            bootstrap: bs,
            start_index: timeline.start,
            end_index_exclusive: timeline.end,
            ledger: retain_ledger.then(|| r.clone()),
        }
    }
    fn base_checks(r: &ScopeReport, c: &Config) -> Vec<Check> {
        let k = &c.consistency;
        let m = &r.metrics;
        let mut v = Vec::new();
        opt_check(
            &mut v,
            "win_rate",
            m.win_rate,
            Comparison::Gt,
            k.min_win_rate,
        );
        opt_check(
            &mut v,
            "win_rate_ci_lower",
            r.ci("win_rate", c).and_then(|x| x.lower),
            Comparison::Gt,
            k.min_win_rate_ci_lower,
        );
        opt_check(
            &mut v,
            "win_rate_ci_width",
            r.ci("win_rate", c).and_then(|x| x.width()),
            Comparison::Le,
            k.max_win_rate_ci_width,
        );
        opt_check(
            &mut v,
            "mean_net_pips",
            m.mean("net_pips"),
            Comparison::Gt,
            k.min_mean_net_pips,
        );
        opt_check(
            &mut v,
            "net_pips_ci_lower",
            r.ci("net_pips", c).and_then(|x| x.lower),
            Comparison::Gt,
            k.min_net_pips_ci_lower,
        );
        if let Some(threshold) = k.min_profit_factor {
            let mut x = check("profit_factor", m.profit_factor, Comparison::Ge, threshold);
            if k.allow_no_losses && m.profit_factor_status == "no_losses" {
                x.passed = true;
                x.reason = Some("no_losses_explicit_policy".into());
            }
            v.push(x);
        }
        opt_check(
            &mut v,
            "mean_realized_r",
            m.mean("realized_r"),
            Comparison::Gt,
            k.min_mean_realized_r,
        );
        opt_check(
            &mut v,
            "realized_r_ci_lower",
            r.ci("realized_r", c).and_then(|x| x.lower),
            Comparison::Gt,
            k.min_realized_r_ci_lower,
        );
        v
    }
    fn aggregate_divisions(divs: &[DivisionReport], confidence: f64) -> BTreeMap<String, Summary> {
        let mut vals: BTreeMap<String, Vec<f64>> = BTreeMap::new();
        for d in divs {
            for (key, v) in numeric_fields(&d.scope.metrics) {
                let a = vals.entry(key).or_default();
                if let Some(x) = v {
                    a.push(x);
                }
            }
        }
        vals.into_iter()
            .map(|(k, v)| (k, summarize(v, confidence)))
            .collect()
    }
    fn cohort(full: &BacktestResult, d: &Division, signals: &[SignalEvent]) -> BacktestResult {
        let range = d.range();
        BacktestResult {
            portfolio: None,
            trades: full
                .trades
                .iter()
                .filter(|t| range.contains(&t.entry_index))
                .cloned()
                .collect(),
            unresolved: full
                .unresolved
                .iter()
                .filter(|t| range.contains(&t.entry_index))
                .cloned()
                .collect(),
            rejected: full
                .rejected
                .iter()
                .filter(|t| range.contains(&t.decision_index))
                .cloned()
                .collect(),
            signal_count: signals[range.clone()]
                .iter()
                .filter(|s| !s.conflict && s.signal != crate::strategy::Signal::Hold)
                .count(),
            ignored_signals: full
                .ignored_decisions
                .iter()
                .filter(|i| range.contains(i))
                .count(),
            ignored_decisions: full
                .ignored_decisions
                .iter()
                .copied()
                .filter(|i| range.contains(i))
                .collect(),
            conflict_count: signals[range.clone()].iter().filter(|s| s.conflict).count(),
            start: range.start,
            end: range.end,
        }
    }
    fn pool(parts: &mut BacktestResult, mut item: BacktestResult) {
        let offset = parts.trades.len() + parts.unresolved.len();
        for t in &mut item.trades {
            t.trade_id += offset;
        }
        for u in &mut item.unresolved {
            u.trade_id += offset;
        }
        parts.trades.append(&mut item.trades);
        parts.unresolved.append(&mut item.unresolved);
        parts.rejected.append(&mut item.rejected);
        parts.signal_count += item.signal_count;
        parts.ignored_signals += item.ignored_signals;
        parts.conflict_count += item.conflict_count;
        parts.ignored_decisions.append(&mut item.ignored_decisions);
    }
    fn evaluate(
        overall: &ScopeReport,
        divisions: &[DivisionReport],
        c: &Config,
    ) -> ConsistencyReport {
        let k = &c.consistency;
        let conf = c.statistics.confidence;
        let eligible: Vec<_> = divisions.iter().filter(|d| d.eligible).collect();
        let n = eligible.len();
        let total = divisions.len();
        let passed = eligible.iter().filter(|d| d.passed).count();
        let coverage = (total > 0).then_some(n as f64 / total as f64);
        let pass_ratio = (n > 0).then_some(passed as f64 / n as f64);
        let win = summarize(
            eligible.iter().filter_map(|d| d.scope.metrics.win_rate),
            conf,
        );
        let expectancy = summarize(
            eligible
                .iter()
                .filter_map(|d| d.scope.metrics.mean("net_pips")),
            conf,
        );
        let positive = (expectancy.count > 0).then(|| {
            eligible
                .iter()
                .filter(|d| d.scope.metrics.mean("net_pips").is_some_and(|x| x > 0.0))
                .count() as f64
                / expectancy.count as f64
        });
        // Split chronological eligible sequence into early and recent halves, requiring
        // the actual last division to be eligible when recent deterioration is enabled.
        let mid = n / 2;
        let early = summarize(
            eligible[..mid]
                .iter()
                .filter_map(|d| d.scope.metrics.mean("net_pips")),
            conf,
        )
        .mean;
        let recent = summarize(
            eligible[mid..]
                .iter()
                .filter_map(|d| d.scope.metrics.mean("net_pips")),
            conf,
        )
        .mean;
        let mut overall_checks = base_checks(overall, c);
        overall_checks.push(check(
            "min_total_trades",
            Some(overall.metrics.closed_trades as f64),
            Comparison::Ge,
            k.min_total_trades as f64,
        ));
        opt_check(
            &mut overall_checks,
            "overall_net_pips_ci_lower",
            overall.ci("net_pips", c).and_then(|x| x.lower),
            Comparison::Gt,
            k.overall_min_net_pips_ci_lower,
        );
        opt_check(
            &mut overall_checks,
            "max_realized_pip_drawdown",
            overall.metrics.max_realized_pip_drawdown,
            Comparison::Le,
            k.max_realized_pip_drawdown,
        );
        let mut stability = vec![
            check(
                "eligible_divisions",
                Some(n as f64),
                Comparison::Ge,
                k.min_eligible_divisions as f64,
            ),
            check(
                "coverage",
                coverage,
                Comparison::Ge,
                k.min_eligible_division_ratio,
            ),
            check(
                "pass_ratio",
                pass_ratio,
                Comparison::Ge,
                k.required_pass_ratio,
            ),
        ];
        opt_check(
            &mut stability,
            "win_rate_std",
            win.std,
            Comparison::Le,
            k.max_win_rate_std,
        );
        opt_check(
            &mut stability,
            "worst_win_rate",
            win.min,
            Comparison::Ge,
            k.worst_win_rate_floor,
        );
        let decline = if divisions.last().is_some_and(|d| d.eligible) {
            early.zip(recent).map(|(a, b)| a - b)
        } else {
            None
        };
        opt_check(
            &mut stability,
            "recent_decline_pips",
            decline,
            Comparison::Le,
            k.max_recent_decline_pips,
        );
        let mae_std = summarize(
            eligible
                .iter()
                .filter_map(|d| d.scope.metrics.mean("mae_pips")),
            conf,
        )
        .std;
        let mfe_std = summarize(
            eligible
                .iter()
                .filter_map(|d| d.scope.metrics.mean("mfe_pips")),
            conf,
        )
        .std;
        opt_check(
            &mut stability,
            "mae_mean_std",
            mae_std,
            Comparison::Le,
            k.max_mae_mean_std,
        );
        opt_check(
            &mut stability,
            "mfe_mean_std",
            mfe_std,
            Comparison::Le,
            k.max_mfe_mean_std,
        );
        let enough = n >= k.min_eligible_divisions
            && coverage.is_some_and(|x| x >= k.min_eligible_division_ratio)
            && overall.metrics.closed_trades >= k.min_total_trades;
        let pass = overall_checks.iter().chain(&stability).all(|x| x.passed);
        let status = if !enough {
            Status::InsufficientData
        } else if pass {
            Status::Consistent
        } else {
            Status::NotConsistent
        };
        let score = if k.scoring_enabled && enough {
            pass_ratio
                .zip(win.std)
                .zip(positive)
                .zip(win.min)
                .zip(recent)
                .map(|((((p, s), e), w), r)| {
                    30.0 * p
                        + 20.0 * (1.0 - s / 20.0).clamp(0.0, 1.0)
                        + 20.0 * e
                        + 15.0 * w / 100.0
                        + 15.0 * if r > 0.0 { 1.0 } else { 0.0 }
                })
        } else {
            None
        };
        let failure_reasons = overall_checks
            .iter()
            .chain(&stability)
            .filter(|x| !x.passed)
            .map(|x| format!("{}: {}", x.name, x.reason.as_deref().unwrap_or("failed")))
            .collect();
        ConsistencyReport {
            status,
            total_divisions: total,
            eligible_divisions: n,
            passing_divisions: passed,
            failing_divisions: n - passed,
            insufficient_divisions: total - n,
            coverage,
            pass_ratio,
            win_rate: win,
            expectancy_pips: expectancy,
            positive_expectancy_ratio: positive,
            recent_mean_expectancy: recent,
            earlier_mean_expectancy: early,
            overall_checks,
            stability_checks: stability,
            failure_reasons,
            score,
        }
    }
    fn screening(
        overall: &ScopeReport,
        consistency: &ConsistencyReport,
        c: &Config,
    ) -> ScreeningReport {
        let mut fields = numeric_fields(&overall.metrics);
        fields.insert(
            "win_rate_ci_lower".into(),
            overall.ci("win_rate", c).and_then(|x| x.lower),
        );
        fields.insert(
            "mean_net_pips_ci_lower".into(),
            overall.ci("net_pips", c).and_then(|x| x.lower),
        );
        fields.insert(
            "realized_r_ci_lower".into(),
            overall.ci("realized_r", c).and_then(|x| x.lower),
        );
        fields.insert("consistency_pass_ratio".into(), consistency.pass_ratio);
        fields.insert("consistency_score".into(), consistency.score);
        fields.insert(
            "eligible_divisions".into(),
            Some(consistency.eligible_divisions as f64),
        );
        fields.insert(
            "passing_divisions".into(),
            Some(consistency.passing_divisions as f64),
        );
        fields.insert("coverage".into(), consistency.coverage);
        fields.insert(
            "positive_expectancy_ratio".into(),
            consistency.positive_expectancy_ratio,
        );
        fields.insert(
            "mean_expectancy_pips".into(),
            consistency.expectancy_pips.mean,
        );
        fields.insert(
            "std_expectancy_pips".into(),
            consistency.expectancy_pips.std,
        );
        if let Some(p) = &overall.portfolio {
            if p.status == "ok" {
                for (key, value) in [
                    ("portfolio_initial_capital", p.initial_capital),
                    ("portfolio_closed_trade_balance", p.closed_trade_balance),
                    ("portfolio_final_marked_equity", p.final_marked_equity),
                    ("portfolio_max_marked_drawdown", p.max_marked_drawdown),
                    (
                        "portfolio_max_marked_drawdown_pct",
                        p.max_marked_drawdown_pct,
                    ),
                    ("portfolio_margin_rejections", p.margin_rejections as f64),
                    ("portfolio_margin_breach_bars", p.margin_breach_bars as f64),
                ] {
                    fields.insert(key.into(), Some(value));
                }
            }
        }
        let rule = |r: &ScreenRule| {
            check(
                &r.metric,
                fields.get(&r.metric).copied().flatten(),
                r.op,
                r.value,
            )
        };
        let mut checks = consistency.overall_checks.clone();
        checks.extend(c.screening.all_of.iter().map(rule));
        let groups: Vec<Vec<_>> = c
            .screening
            .any_of
            .iter()
            .map(|g| g.iter().map(rule).collect())
            .collect();
        let groups_ok = groups.is_empty() || groups.iter().any(|g| g.iter().all(|x| x.passed));
        let mut reasons: Vec<_> = checks
            .iter()
            .filter(|x| !x.passed)
            .map(|x| x.name.clone())
            .collect();
        if !groups_ok {
            reasons.push("no_any_of_group_passed".into());
        }
        if c.consistency.require_consistency && consistency.status != Status::Consistent {
            reasons.push("consistency_not_passed".into());
        }
        ScreeningReport {
            selected: reasons.is_empty(),
            checks,
            any_of_groups: groups,
            failure_reasons: reasons,
        }
    }
    pub fn run_research(
        data: &Dataset,
        signals: &[SignalEvent],
        c: &Config,
    ) -> Result<ResearchResult> {
        c.validate()?;
        ensure!(
            data.pip_size == c.pip_size,
            "dataset and configuration pip sizes differ"
        );
        let prep = Prepared::new(data, c);
        let partitions = split(data, &c.partition)?;
        run_research_prepared(&prep, &c.strategy_id, "external", signals, c, &partitions)
    }
    fn run_research_prepared(
        prep: &Prepared<'_>,
        strategy_id: &str,
        name: &str,
        signals: &[SignalEvent],
        c: &Config,
        partitions: &[Division],
    ) -> Result<ResearchResult> {
        let data = prep.data;
        let n = data.candles.len();
        let full = run_prepared(prep, signals, 0..n, c, c.execution.end_of_data)?;
        let overall = scope_report(&full, 0..n, c, true);
        let end = partitions
            .last()
            .map(|d| d.end_index_exclusive)
            .unwrap_or(0);
        let mut pooled = BacktestResult {
            start: 0,
            end,
            ..Default::default()
        };
        let mut divisions = Vec::new();
        for d in partitions.iter().cloned() {
            let r = if c.partition.boundary_policy == BoundaryPolicy::AllowCross {
                cohort(&full, &d, signals)
            } else {
                run_prepared(prep, signals, d.range(), c, c.partition.boundary_policy)?
            };
            let crossings = r
                .trades
                .iter()
                .filter(|t| t.exit_index >= d.end_index_exclusive)
                .count()
                + r.unresolved
                    .iter()
                    .filter(|t| t.observed_through >= d.end_index_exclusive)
                    .count();
            let censored = r
                .unresolved
                .iter()
                .filter(|t| {
                    matches!(
                        t.reason,
                        ExitReason::DivisionBoundary | ExitReason::EndOfData
                    )
                })
                .count();
            let scope = scope_report(&r, d.range(), c, true);
            let eligible = scope.metrics.closed_trades >= c.consistency.min_trades_per_division;
            let mut checks = base_checks(&scope, c);
            checks.push(check(
                "min_trades_per_division",
                Some(scope.metrics.closed_trades as f64),
                Comparison::Ge,
                c.consistency.min_trades_per_division as f64,
            ));
            let passed = eligible && checks.iter().all(|x| x.passed);
            divisions.push(DivisionReport {
                division: d,
                scope,
                boundary_crossing_count: crossings,
                boundary_censored_count: censored,
                eligible,
                passed,
                checks,
            });
            pool(&mut pooled, r);
        }
        let pooled_divisions = scope_report(&pooled, 0..end, c, true);
        let division_statistics = aggregate_divisions(&divisions, c.statistics.confidence);
        let consistency = evaluate(&overall, &divisions, c);
        let screening = screening(&overall, &consistency, c);
        Ok(ResearchResult {
            strategy_id: strategy_id.into(),
            strategy_name: name.into(),
            symbol: data.symbol.clone(),
            timeframe: data.timeframe.clone(),
            config: c.clone(),
            overall,
            divisions,
            pooled_divisions,
            division_statistics,
            consistency,
            screening,
            division_kind: if c.partition.boundary_policy == BoundaryPolicy::AllowCross {
                "entry_cohort"
            } else {
                "isolated"
            }
            .into(),
            dropped_candles: n - end,
        })
    }
}

pub mod statistics {
    use crate::{config::StatisticsConfig, execution::Trade};
    use rand::{Rng, SeedableRng};
    use rand_chacha::ChaCha8Rng;
    use serde::{Deserialize, Serialize};
    use statrs::distribution::{ContinuousCDF, Normal, StudentsT};
    use std::{collections::BTreeMap, ops::Range};

    #[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
    pub struct Interval {
        pub lower: Option<f64>,
        pub upper: Option<f64>,
        pub confidence: f64,
        pub method: String,
        pub status: String,
    }
    impl Interval {
        pub fn missing(confidence: f64, method: &str, status: &str) -> Self {
            Self {
                confidence,
                method: method.into(),
                status: status.into(),
                ..Default::default()
            }
        }
        pub fn new(lower: f64, upper: f64, confidence: f64, method: &str) -> Self {
            Self {
                lower: Some(lower),
                upper: Some(upper),
                confidence,
                method: method.into(),
                status: "ok".into(),
            }
        }
        pub fn width(&self) -> Option<f64> {
            self.lower.zip(self.upper).map(|(a, b)| b - a)
        }
    }
    #[derive(Clone, Copy, Debug, Default)]
    pub struct Moments {
        pub n: usize,
        pub mean: f64,
        pub m2: f64,
    }
    impl Moments {
        pub fn push(&mut self, x: f64) {
            if !x.is_finite() {
                return;
            }
            self.n += 1;
            let delta = x - self.mean;
            self.mean += delta / self.n as f64;
            self.m2 += delta * (x - self.mean);
        }
        pub fn mean(&self) -> Option<f64> {
            (self.n > 0).then_some(self.mean)
        }
        pub fn std(&self) -> Option<f64> {
            (self.n >= 2).then(|| (self.m2 / (self.n - 1) as f64).max(0.0).sqrt())
        }
    }
    #[derive(Clone, Debug, Default, Serialize, Deserialize)]
    pub struct Summary {
        pub count: usize,
        pub mean: Option<f64>,
        pub std: Option<f64>,
        pub standard_error: Option<f64>,
        pub min: Option<f64>,
        pub max: Option<f64>,
        pub median: Option<f64>,
        pub p75: Option<f64>,
        pub p90: Option<f64>,
        pub p95: Option<f64>,
        pub range: Option<f64>,
        pub ci: Interval,
    }
    pub fn quantile(sorted: &[f64], q: f64) -> Option<f64> {
        if sorted.is_empty() || !(0.0..=1.0).contains(&q) {
            return None;
        }
        let x = q * (sorted.len() - 1) as f64;
        let i = x.floor() as usize;
        let w = x - i as f64;
        Some(sorted[i] * (1.0 - w) + sorted[(i + 1).min(sorted.len() - 1)] * w)
    }
    pub fn normal_z(confidence: f64) -> Option<f64> {
        if !(0.0 < confidence && confidence < 1.0) {
            return None;
        }
        Some(
            Normal::new(0.0, 1.0)
                .ok()?
                .inverse_cdf((1.0 + confidence) / 2.0),
        )
    }
    pub fn wilson(wins: usize, n: usize, confidence: f64) -> Interval {
        let Some(z) = normal_z(confidence) else {
            return Interval::missing(confidence, "wilson", "invalid_confidence");
        };
        if n == 0 || wins > n {
            return Interval::missing(confidence, "wilson", "insufficient_or_invalid_data");
        }
        let n = n as f64;
        let p = wins as f64 / n;
        let d = 1.0 + z * z / n;
        let center = (p + z * z / (2.0 * n)) / d;
        let half = z * (p * (1.0 - p) / n + z * z / (4.0 * n * n)).sqrt() / d;
        Interval::new(
            100.0 * (center - half).max(0.0),
            100.0 * (center + half).min(1.0),
            confidence,
            "wilson",
        )
    }
    pub fn summarize(values: impl IntoIterator<Item = f64>, confidence: f64) -> Summary {
        let mut values: Vec<_> = values.into_iter().filter(|v| v.is_finite()).collect();
        let mut m = Moments::default();
        for &x in &values {
            m.push(x);
        }
        values.sort_by(f64::total_cmp);
        let std = m.std();
        let se = std.map(|s| s / (m.n as f64).sqrt());
        let ci = if let Some(se) = se {
            if 0.0 < confidence && confidence < 1.0 {
                let t = StudentsT::new(0.0, 1.0, (m.n - 1) as f64)
                    .unwrap()
                    .inverse_cdf((1.0 + confidence) / 2.0);
                Interval::new(m.mean - t * se, m.mean + t * se, confidence, "student_t")
            } else {
                Interval::missing(confidence, "student_t", "invalid_confidence")
            }
        } else {
            Interval::missing(confidence, "student_t", "insufficient_data")
        };
        Summary {
            count: m.n,
            mean: m.mean(),
            std,
            standard_error: se,
            min: values.first().copied(),
            max: values.last().copied(),
            median: quantile(&values, 0.5),
            p75: quantile(&values, 0.75),
            p90: quantile(&values, 0.90),
            p95: quantile(&values, 0.95),
            range: values.first().zip(values.last()).map(|(a, b)| b - a),
            ci,
        }
    }
    pub const BOOT_METRICS: [&str; 9] = [
        "win_rate",
        "net_pips",
        "mae_pips",
        "mfe_pips",
        "realized_r",
        "gross_pips",
        "planned_rr",
        "winning_pips",
        "losing_pips",
    ];
    #[derive(Clone, Copy, Default)]
    struct Sum {
        n: u64,
        sum: f64,
    }
    #[derive(Clone, Debug, Serialize, Deserialize)]
    pub struct BootstrapMetric {
        pub valid_historical_blocks: usize,
        pub valid_replicates: usize,
        pub invalid_replicates: usize,
        pub interval: Interval,
    }
    #[derive(Clone, Debug, Serialize, Deserialize)]
    pub struct BootstrapReport {
        pub block_size_bars: usize,
        pub historical_blocks: usize,
        pub trade_bearing_blocks: usize,
        pub repetitions: usize,
        pub seed: u64,
        pub metrics: BTreeMap<String, BootstrapMetric>,
    }
    fn observation(t: &Trade) -> [Option<f64>; 9] {
        [
            Some(if t.is_win { 100.0 } else { 0.0 }),
            Some(t.net_pips),
            Some(t.mae_pips),
            Some(t.mfe_pips),
            t.realized_r,
            Some(t.gross_pips),
            t.planned_rr,
            (t.net_pips > 0.0).then_some(t.net_pips),
            (t.net_pips < 0.0).then_some(-t.net_pips),
        ]
    }
    /// Joint moving-block bootstrap of entry-indexed trade statistics using prefix sums.
    /// Empty bars remain in the calendar. No synthetic price paths are constructed.
    pub fn bootstrap(
        trades: &[Trade],
        timeline: Range<usize>,
        block: usize,
        c: &StatisticsConfig,
    ) -> BootstrapReport {
        let n = timeline.len();
        let blocks = n.checked_div(block).unwrap_or(0);
        let trade_bearing_blocks = if block > 0 {
            trades
                .iter()
                .filter(|t| timeline.contains(&t.entry_index))
                .map(|t| (t.entry_index - timeline.start) / block)
                .collect::<std::collections::BTreeSet<_>>()
                .len()
        } else {
            0
        };
        let mut result = BootstrapReport {
            block_size_bars: block,
            historical_blocks: blocks,
            trade_bearing_blocks,
            repetitions: c.bootstrap_repetitions,
            seed: c.seed,
            metrics: BTreeMap::new(),
        };
        let mut samples: [Vec<f64>; 9] = std::array::from_fn(|_| Vec::new());
        let mut metric_blocks: [std::collections::BTreeSet<usize>; 9] =
            std::array::from_fn(|_| Default::default());
        if block > 0
            && block <= n
            && blocks >= c.min_bootstrap_blocks
            && trade_bearing_blocks >= c.min_bootstrap_blocks
            && c.bootstrap_repetitions > 0
        {
            // Aggregate using sorted entry indices, storing prefixes only at occupied bars.
            let mut sorted: Vec<_> = trades
                .iter()
                .filter(|t| timeline.contains(&t.entry_index))
                .collect();
            sorted.sort_by_key(|t| t.entry_index);
            let entries: Vec<_> = sorted
                .iter()
                .map(|t| t.entry_index - timeline.start)
                .collect();
            let mut prefix = Vec::with_capacity(entries.len() + 1);
            prefix.push([Sum::default(); 9]);
            for t in sorted {
                let mut p = *prefix.last().unwrap();
                for (k, value) in observation(t).into_iter().enumerate() {
                    if let Some(v) = value.filter(|x| x.is_finite()) {
                        metric_blocks[k].insert((t.entry_index - timeline.start) / block);
                        p[k].n += 1;
                        p[k].sum += v;
                    }
                }
                prefix.push(p);
            }
            let mut rng = ChaCha8Rng::seed_from_u64(c.seed);
            for _ in 0..c.bootstrap_repetitions {
                let mut counts = [Sum::default(); 9];
                let mut remaining = n;
                while remaining > 0 {
                    let s = rng.gen_range(0..=n - block);
                    let len = remaining.min(block);
                    let lo = entries.partition_point(|&i| i < s);
                    let hi = entries.partition_point(|&i| i < s + len);
                    for (j, x) in counts.iter_mut().enumerate() {
                        x.n += prefix[hi][j].n - prefix[lo][j].n;
                        x.sum += prefix[hi][j].sum - prefix[lo][j].sum;
                    }
                    remaining -= len;
                }
                for (j, s) in counts.iter().enumerate() {
                    if s.n > 0 {
                        samples[j].push(s.sum / s.n as f64);
                    }
                }
            }
        }
        for (j, key) in BOOT_METRICS.iter().enumerate() {
            let v = &mut samples[j];
            v.sort_by(f64::total_cmp);
            let usable = metric_blocks[j].len() >= c.min_bootstrap_blocks
                && !v.is_empty()
                && v.len() as f64 >= c.bootstrap_repetitions as f64 * c.min_valid_replicate_ratio;
            let interval = if usable {
                let alpha = (1.0 - c.confidence) / 2.0;
                Interval::new(
                    quantile(v, alpha).unwrap(),
                    quantile(v, 1.0 - alpha).unwrap(),
                    c.confidence,
                    "moving_block_bootstrap",
                )
            } else {
                Interval::missing(
                    c.confidence,
                    "moving_block_bootstrap",
                    "insufficient_bootstrap_data",
                )
            };
            result.metrics.insert(
                (*key).into(),
                BootstrapMetric {
                    valid_historical_blocks: metric_blocks[j].len(),
                    valid_replicates: v.len(),
                    invalid_replicates: c.bootstrap_repetitions - v.len(),
                    interval,
                },
            );
        }
        result
    }
}

pub mod strategy {
    use crate::{
        data::{parse_time, Dataset},
        Result,
    };
    use anyhow::{ensure, Context};
    use serde::{Deserialize, Serialize};
    use std::{
        collections::{BTreeMap, BTreeSet},
        path::PathBuf,
    };

    #[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
    pub enum Signal {
        Buy,
        Sell,
        #[default]
        Hold,
    }
    impl Signal {
        /// Numeric signal convention used in CSV and JSON.
        pub fn code(self) -> i8 {
            match self {
                Self::Buy => 1,
                Self::Sell => -1,
                Self::Hold => 0,
            }
        }
    }
    impl std::str::FromStr for Signal {
        type Err = anyhow::Error;
        fn from_str(value: &str) -> Result<Self> {
            match value.trim().to_ascii_lowercase().as_str() {
                "+1" | "1" => Ok(Self::Buy),
                "-1" => Ok(Self::Sell),
                "0" => Ok(Self::Hold),
                _ => anyhow::bail!("invalid signal {value:?}; expected +1, -1 or 0"),
            }
        }
    }
    impl Serialize for Signal {
        fn serialize<S: serde::Serializer>(
            &self,
            serializer: S,
        ) -> std::result::Result<S::Ok, S::Error> {
            serializer.serialize_i8(self.code())
        }
    }
    impl<'de> Deserialize<'de> for Signal {
        fn deserialize<D: serde::Deserializer<'de>>(
            deserializer: D,
        ) -> std::result::Result<Self, D::Error> {
            #[derive(Deserialize)]
            #[serde(untagged)]
            enum Repr {
                Number(i64),
                Text(String),
            }
            let s = match Repr::deserialize(deserializer)? {
                Repr::Number(n) => n.to_string(),
                Repr::Text(s) => s,
            };
            s.parse().map_err(serde::de::Error::custom)
        }
    }
    #[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
    pub struct SignalEvent {
        pub signal: Signal,
        pub stop: Option<f64>,
        pub target: Option<f64>,
        pub confidence: Option<f64>,
        #[serde(default)]
        pub conflict: bool,
    }
    impl From<Signal> for SignalEvent {
        fn from(signal: Signal) -> Self {
            Self {
                signal,
                ..Default::default()
            }
        }
    }

    /// A reference to an existing signal file. This package never generates signals.
    #[derive(Clone, Debug, Serialize, Deserialize)]
    #[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
    pub enum StrategySpec {
        External { path: PathBuf },
    }
    impl StrategySpec {
        pub fn load(&self, dataset: &Dataset) -> Result<Vec<SignalEvent>> {
            match self {
                Self::External { path } => load_signals(path, dataset),
            }
        }
    }

    /// Read timestamped decisions and align them to the dataset. Missing rows are hold.
    pub fn load_signals(
        path: impl AsRef<std::path::Path>,
        dataset: &Dataset,
    ) -> Result<Vec<SignalEvent>> {
        let loaded = ExternalSignals::read(path.as_ref(), dataset)?;
        let mut events = vec![SignalEvent::default(); dataset.candles.len()];
        for (index, event) in loaded.events {
            events[index] = event;
        }
        Ok(events)
    }
    #[derive(Deserialize)]
    struct ExternalRow {
        time: String,
        signal: String,
        #[serde(default, alias = "sl", alias = "stop_loss")]
        stop: Option<f64>,
        #[serde(default, alias = "tp", alias = "take_profit")]
        target: Option<f64>,
        #[serde(default)]
        confidence: Option<f64>,
    }
    struct ExternalSignals {
        events: BTreeMap<usize, SignalEvent>,
    }
    impl ExternalSignals {
        fn read(path: &std::path::Path, d: &Dataset) -> Result<Self> {
            let mut r = csv::Reader::from_path(path)?;
            let mut events = BTreeMap::new();
            let mut conflicts = BTreeSet::new();
            for (i, row) in r.deserialize::<ExternalRow>().enumerate() {
                let row = row.with_context(|| format!("signal row {}", i + 2))?;
                let t = parse_time(&row.time)?;
                let idx = d
                    .candles
                    .binary_search_by_key(&t, |c| c.time)
                    .map_err(|_| {
                        anyhow::anyhow!("signal timestamp {} not present in dataset", row.time)
                    })?;
                let signal: Signal = row
                    .signal
                    .parse()
                    .with_context(|| format!("signal row {}", i + 2))?;
                for v in [row.stop, row.target].into_iter().flatten() {
                    ensure!(v.is_finite() && v > 0.0, "invalid custom level");
                }
                if let Some(v) = row.confidence {
                    ensure!((0.0..=1.0).contains(&v), "confidence outside [0,1]");
                }
                let event = SignalEvent {
                    signal,
                    stop: row.stop,
                    target: row.target,
                    confidence: row.confidence,
                    conflict: false,
                };
                if conflicts.contains(&idx) {
                    continue;
                }
                if let Some(existing) = events.get(&idx) {
                    if *existing != event {
                        events.remove(&idx);
                        conflicts.insert(idx);
                    }
                } else {
                    events.insert(idx, event);
                }
            }
            for idx in conflicts {
                events.insert(
                    idx,
                    SignalEvent {
                        conflict: true,
                        ..Default::default()
                    },
                );
            }
            Ok(Self { events })
        }
    }
}

pub mod validation {
    //! Chronological evaluation of precomputed signals.
    use crate::{
        config::{BoundaryPolicy, Config},
        data::Dataset,
        execution::{run_prepared, Prepared},
        research::{scope_report, ScopeReport},
        strategy::SignalEvent,
        Result,
    };
    use anyhow::ensure;
    use serde::{Deserialize, Serialize};
    use std::ops::Range;

    #[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
    #[serde(rename_all = "snake_case")]
    pub enum WindowMode {
        Fixed,
        Rolling,
        Expanding,
    }
    #[derive(Clone, Debug, Serialize, Deserialize)]
    #[serde(deny_unknown_fields)]
    pub struct WalkForwardConfig {
        pub mode: WindowMode,
        pub training_bars: usize,
        pub validation_bars: usize,
        pub test_bars: usize,
        pub step_bars: usize,
        pub purge_bars: usize,
    }
    #[derive(Clone, Debug, Serialize, Deserialize)]
    pub struct Fold {
        pub fold_id: usize,
        pub training: Range<usize>,
        pub fitted_training: Range<usize>,
        pub validation: Range<usize>,
        pub test: Range<usize>,
        pub validation_report: Option<ScopeReport>,
        pub test_report: ScopeReport,
    }
    pub fn walk_forward(
        data: &Dataset,
        c: &Config,
        w: &WalkForwardConfig,
        signals: &[SignalEvent],
    ) -> Result<Vec<Fold>> {
        ensure!(
            signals.len() == data.candles.len(),
            "signal length must match candles"
        );
        c.validate()?;
        ensure!(
            w.training_bars > w.purge_bars && w.test_bars > 0 && w.step_bars > 0,
            "invalid walk-forward window"
        );
        ensure!(
            w.step_bars >= w.test_bars,
            "step must be at least test bars to avoid overlapping test windows"
        );
        let n = data.candles.len();
        let mut train_start = 0;
        let mut train_end = w.training_bars;
        let mut folds = Vec::new();
        let prep = Prepared::new(data, c);
        while let Some(val_end) = train_end.checked_add(w.validation_bars) {
            let Some(test_end) = val_end.checked_add(w.test_bars) else {
                break;
            };
            if test_end > n {
                break;
            }
            let trained_end = train_end - w.purge_bars;
            let validation = train_end..val_end;
            let test = val_end..test_end;
            let vr = if validation.is_empty() {
                None
            } else {
                let r = run_prepared(
                    &prep,
                    signals,
                    validation.clone(),
                    c,
                    BoundaryPolicy::Censor,
                )?;
                Some(scope_report(&r, validation.clone(), c, true))
            };
            let tr = run_prepared(&prep, signals, test.clone(), c, BoundaryPolicy::Censor)?;
            folds.push(Fold {
                fold_id: folds.len() + 1,
                training: train_start..train_end,
                fitted_training: train_start..trained_end,
                validation,
                test: test.clone(),
                validation_report: vr,
                test_report: scope_report(&tr, test, c, true),
            });
            if w.mode == WindowMode::Fixed {
                break;
            }
            let Some(next) = train_end.checked_add(w.step_bars) else {
                break;
            };
            train_end = next;
            if w.mode == WindowMode::Rolling {
                train_start = train_end - w.training_bars;
            }
        }
        ensure!(
            !folds.is_empty(),
            "dataset too small for a complete walk-forward fold"
        );
        Ok(folds)
    }
}

pub use config::Config;
pub use data::{Candle, Dataset};
pub use execution::{run_backtest, BacktestResult, Trade};
pub use research::{run_research, ResearchResult};
pub use strategy::{load_signals, Signal, SignalEvent, StrategySpec};
pub type Result<T> = anyhow::Result<T>;

mod cli {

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
                let f =
                    fs::File::open(p).with_context(|| format!("open config {}", p.display()))?;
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
    pub fn run() -> Result<()> {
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
}
fn main() -> anyhow::Result<()> {
    cli::run()
}
