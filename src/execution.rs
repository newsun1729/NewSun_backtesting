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
            is_forced_exit: matches!(reason, ExitReason::EndOfData | ExitReason::DivisionBoundary),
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
