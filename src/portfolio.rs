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
