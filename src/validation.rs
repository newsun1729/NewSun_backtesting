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
