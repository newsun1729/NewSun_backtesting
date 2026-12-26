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
