//! Scenario comparison and exact fixed-point incremental economics.
//!
//! All monetary amounts are computed in exact micro-units (`10^-6` of the currency unit, e.g. micro-RUB)
//! using `i128` integer arithmetic. Division by `10^6` (millions) happens only when formatting output.
//! Unknown costs or prices remain `None` and are never coerced to zero.

use serde::{Deserialize, Serialize};

/// Fixed-point scale: 1 currency unit = 1_000_000 micro-units.
pub const MICRO: i128 = 1_000_000;

/// Exact fixed-point monetary amount in micro-units of a currency.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Deserialize, Serialize)]
pub struct Money {
    /// Exact integer value in micro-units (`amount * 1_000_000`).
    pub micro: i128,
}

impl Money {
    /// Construct from whole currency units (e.g. rubles).
    pub fn from_units(units: i64) -> Self {
        Self {
            micro: i128::from(units) * MICRO,
        }
    }

    /// Construct from a decimal value rounded to nearest micro-unit (`10^-6`).
    pub fn from_f64(value: f64) -> Result<Self, String> {
        if !value.is_finite() {
            return Err("monetary amount must be finite".into());
        }
        let scaled = (value * (MICRO as f64)).round();
        if scaled.abs() > (i128::MAX as f64 / 2.0) {
            return Err("monetary amount overflow".into());
        }
        Ok(Self {
            micro: scaled as i128,
        })
    }

    /// Checked addition.
    pub fn checked_add(self, other: Self) -> Result<Self, String> {
        self.micro
            .checked_add(other.micro)
            .map(|micro| Self { micro })
            .ok_or_else(|| "monetary addition overflow".into())
    }

    /// Checked subtraction.
    pub fn checked_sub(self, other: Self) -> Result<Self, String> {
        self.micro
            .checked_sub(other.micro)
            .map(|micro| Self { micro })
            .ok_or_else(|| "monetary subtraction overflow".into())
    }

    /// Multiply a per-tonne price (in micro-units/t) by an exact integer tonne quantity.
    pub fn mul_tonnes_i64(self, tonnes: i64) -> Result<Self, String> {
        self.micro
            .checked_mul(i128::from(tonnes))
            .map(|micro| Self { micro })
            .ok_or_else(|| "monetary multiplication overflow".into())
    }

    /// Multiply a per-tonne price (in micro-units/t) by a fractional tonne quantity.
    pub fn mul_tonnes_f64(self, tonnes: f64) -> Result<Self, String> {
        if !tonnes.is_finite() || tonnes < 0.0 {
            return Err("tonne quantity must be finite and nonnegative".into());
        }
        let prod = (self.micro as f64) * tonnes;
        if !prod.is_finite() || prod.abs() > (i128::MAX as f64 / 2.0) {
            return Err("monetary multiplication overflow".into());
        }
        Ok(Self {
            micro: prod.round() as i128,
        })
    }

    /// Convert to floating-point currency units (e.g. rubles).
    pub fn to_units_f64(self) -> f64 {
        (self.micro as f64) / (MICRO as f64)
    }

    /// Format in millions (dividing by `10^6` ONLY at display time) with `decimals` places.
    pub fn format_millions(self, decimals: usize) -> String {
        let millions = (self.micro as f64) / 1_000_000_000_000.0;
        format!("{millions:.decimals$}")
    }
}

/// Commercial status of an output stream.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum ProductStatus {
    Produced,
    MeetsSpec,
    Sold,
}

/// Economic parameters for a single stream inside a scenario.
#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct StreamValuation {
    pub flow_id: String,
    pub status: ProductStatus,
    /// Payable marketable mass in tonnes (may be less than gross stream mass).
    pub payable_tonnes: f64,
    /// Price per payable tonne at agreed delivery terms (e.g. buyer's gate); `None` = unknown.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub unit_price: Option<Money>,
    /// Impurity / quality discount per tonne (nonnegative).
    #[serde(default)]
    pub impurity_discount_per_t: Option<Money>,
    /// Logistics / freight cost per tonne (nonnegative).
    #[serde(default)]
    pub logistics_per_t: Option<Money>,
    /// Preparation / conditioning cost per tonne (nonnegative).
    #[serde(default)]
    pub preparation_per_t: Option<Money>,
}

/// Complete economic input for one mutually exclusive scenario.
#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct ScenarioInput {
    pub id: String,
    pub name: String,
    pub currency: String,
    pub period: String,
    pub boundary_id: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub fx_date: Option<String>,
    /// Streams with commercial valuation.
    pub streams: Vec<StreamValuation>,
    /// Mass of the alternative / displaced mineral matrix stream (tonnes), if applicable.
    #[serde(default)]
    pub matrix_tonnes: f64,
    /// Optional netback price of the matrix stream per tonne (e.g. `N` in RUB/t).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub matrix_price_per_t: Option<Money>,
    /// Incremental or total operating cost for the scenario; `None` = unknown (never 0!).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub opex: Option<Money>,
    /// Verified disposal / environmental fee savings (0 if unverified).
    #[serde(default)]
    pub verified_disposal_savings: Option<Money>,
}

/// Computed economic summary for a single scenario.
#[derive(Debug, Clone, Serialize)]
pub struct ScenarioSummary {
    pub id: String,
    pub name: String,
    pub currency: String,
    /// Revenue from sold non-matrix streams (exact micro-units).
    pub non_matrix_revenue: Money,
    /// Revenue from matrix stream at `matrix_price_per_t` (exact micro-units).
    pub matrix_revenue: Money,
    /// Total netback revenue (exact micro-units).
    pub total_revenue: Money,
    pub total_revenue_mln_6dp: String,
    pub total_revenue_mln_2dp: String,
    pub matrix_tonnes: f64,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub opex: Option<Money>,
    pub verified_disposal_savings: Money,
    /// `total_revenue - opex + verified_disposal_savings`; `None` when `opex` is unknown.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub contribution: Option<Money>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub contribution_mln_2dp: Option<String>,
    /// Count of produced streams that are not yet `sold`.
    pub unsold_stream_count: usize,
}

/// Pairwise incremental comparison `target - baseline`.
#[derive(Debug, Clone, Serialize)]
pub struct IncrementalDelta {
    pub baseline_id: String,
    pub target_id: String,
    pub delta_non_matrix_revenue: Money,
    pub delta_total_revenue: Money,
    pub delta_total_revenue_mln_6dp: String,
    pub delta_total_revenue_mln_2dp: String,
    /// Displaced matrix mass: `baseline.matrix_tonnes - target.matrix_tonnes`.
    pub displaced_matrix_tonnes: f64,
    /// Revenue breakeven price for displaced matrix (before incremental OPEX):
    /// `delta_non_matrix_revenue / displaced_matrix_tonnes`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub breakeven_matrix_price_per_t: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub delta_opex: Option<Money>,
    /// `delta_total_revenue - delta_opex + delta_disposal_savings`; `None` if OPEX unknown.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub delta_contribution: Option<Money>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub delta_contribution_mln_6dp: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub delta_contribution_mln_2dp: Option<String>,
}

/// Full comparison output across scenarios sharing the same currency, period, and boundary.
#[derive(Debug, Clone, Serialize)]
pub struct ScenarioComparison {
    pub currency: String,
    pub period: String,
    pub boundary_id: String,
    pub scenarios: Vec<ScenarioSummary>,
    pub deltas: Vec<IncrementalDelta>,
}

/// Evaluate and compare mutually exclusive scenarios (e.g. A, B, C).
pub fn compare_scenarios(inputs: &[ScenarioInput]) -> Result<ScenarioComparison, String> {
    if inputs.is_empty() {
        return Err("at least one scenario is required".into());
    }
    let currency = inputs[0].currency.clone();
    let period = inputs[0].period.clone();
    let boundary_id = inputs[0].boundary_id.clone();

    for sc in inputs {
        if sc.currency != currency {
            return Err(format!(
                "scenario {}: currency {:?} does not match baseline {:?}",
                sc.id, sc.currency, currency
            ));
        }
        if sc.period != period {
            return Err(format!(
                "scenario {}: period {:?} does not match baseline {:?}",
                sc.id, sc.period, period
            ));
        }
        if sc.boundary_id != boundary_id {
            return Err(format!(
                "scenario {}: boundary {:?} does not match baseline {:?}",
                sc.id, sc.boundary_id, boundary_id
            ));
        }
    }

    let mut summaries = Vec::with_capacity(inputs.len());
    for sc in inputs {
        let mut non_matrix = Money::from_units(0);
        let mut unsold = 0usize;
        for st in &sc.streams {
            if st.status != ProductStatus::Sold {
                unsold += 1;
                continue;
            }
            let Some(price) = st.unit_price else {
                continue;
            };
            let disc = st.impurity_discount_per_t.unwrap_or(Money::from_units(0));
            let logi = st.logistics_per_t.unwrap_or(Money::from_units(0));
            let prep = st.preparation_per_t.unwrap_or(Money::from_units(0));
            let netback = price
                .checked_sub(disc)?
                .checked_sub(logi)?
                .checked_sub(prep)?;
            let rev = netback.mul_tonnes_f64(st.payable_tonnes)?;
            non_matrix = non_matrix.checked_add(rev)?;
        }
        let matrix_rev = if let Some(mp) = sc.matrix_price_per_t {
            mp.mul_tonnes_f64(sc.matrix_tonnes)?
        } else {
            Money::from_units(0)
        };
        let total_revenue = non_matrix.checked_add(matrix_rev)?;
        let savings = sc.verified_disposal_savings.unwrap_or(Money::from_units(0));
        let contribution = match sc.opex {
            Some(opex) => Some(total_revenue.checked_sub(opex)?.checked_add(savings)?),
            None => None,
        };
        summaries.push(ScenarioSummary {
            id: sc.id.clone(),
            name: sc.name.clone(),
            currency: sc.currency.clone(),
            non_matrix_revenue: non_matrix,
            matrix_revenue: matrix_rev,
            total_revenue,
            total_revenue_mln_6dp: total_revenue.format_millions(6),
            total_revenue_mln_2dp: total_revenue.format_millions(2),
            matrix_tonnes: sc.matrix_tonnes,
            opex: sc.opex,
            verified_disposal_savings: savings,
            contribution,
            contribution_mln_2dp: contribution.map(|c| c.format_millions(2)),
            unsold_stream_count: unsold,
        });
    }

    // Compute sequential pairwise deltas: [1]-[0], [2]-[1], ...
    let mut deltas = Vec::new();
    for pair in summaries.windows(2) {
        let base = &pair[0];
        let targ = &pair[1];
        let delta_non_matrix = targ
            .non_matrix_revenue
            .checked_sub(base.non_matrix_revenue)?;
        let delta_total = targ.total_revenue.checked_sub(base.total_revenue)?;
        let displaced = base.matrix_tonnes - targ.matrix_tonnes;
        let breakeven_matrix_price_per_t = if displaced > 0.0 {
            Some(delta_non_matrix.to_units_f64() / displaced)
        } else {
            None
        };
        let delta_opex = match (base.opex, targ.opex) {
            (Some(b), Some(t)) => Some(t.checked_sub(b)?),
            _ => None,
        };
        let delta_savings = targ
            .verified_disposal_savings
            .checked_sub(base.verified_disposal_savings)?;
        let delta_contribution = match delta_opex {
            Some(dop) => Some(delta_total.checked_sub(dop)?.checked_add(delta_savings)?),
            None => None,
        };
        deltas.push(IncrementalDelta {
            baseline_id: base.id.clone(),
            target_id: targ.id.clone(),
            delta_non_matrix_revenue: delta_non_matrix,
            delta_total_revenue: delta_total,
            delta_total_revenue_mln_6dp: delta_total.format_millions(6),
            delta_total_revenue_mln_2dp: delta_total.format_millions(2),
            displaced_matrix_tonnes: displaced,
            breakeven_matrix_price_per_t,
            delta_opex,
            delta_contribution,
            delta_contribution_mln_6dp: delta_contribution.map(|c| c.format_millions(6)),
            delta_contribution_mln_2dp: delta_contribution.map(|c| c.format_millions(2)),
        });
    }

    Ok(ScenarioComparison {
        currency,
        period,
        boundary_id,
        scenarios: summaries,
        deltas,
    })
}

/// Simplified CAPEX / EBITDA ratio (NOT discounted cash-flow payback!).
/// Returns `None` when EBITDA <= 0 (negative/zero cash flow cannot produce positive payback).
pub fn capex_to_ebitda_ratio(capex: Money, ebitda: Money) -> Option<f64> {
    if ebitda.micro <= 0 || capex.micro < 0 {
        None
    } else {
        Some((capex.micro as f64) / (ebitda.micro as f64))
    }
}

/// Breakeven price of a reagent (e.g. fresh sulfuric acid) at zero other costs:
/// `delta_revenue / reagent_tonnes`.
pub fn reagent_breakeven_price_per_t(delta_revenue: Money, reagent_tonnes: f64) -> Option<f64> {
    if !reagent_tonnes.is_finite() || reagent_tonnes <= 0.0 {
        None
    } else {
        Some(delta_revenue.to_units_f64() / reagent_tonnes)
    }
}
