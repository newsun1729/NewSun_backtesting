use anyhow::{ensure, Result};
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize, clap::ValueEnum)]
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
