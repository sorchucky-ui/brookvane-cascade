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

    /// Format in millions (dividing by `10^6` ONLY at display time) with `decimals` places,
    /// using exact `i128` integer arithmetic (half-away-from-zero rounding) without `f64` drift.
    pub fn format_millions(self, decimals: usize) -> String {
        let dec = decimals.min(12);
        let neg = self.micro < 0;
        let abs = self.micro.unsigned_abs();
        let divisor = 10_u128.pow((12 - dec) as u32);
        let rounded_scaled = (abs + divisor / 2) / divisor;
        let sign = if neg && rounded_scaled > 0 { "-" } else { "" };
        if dec == 0 {
            return format!("{sign}{rounded_scaled}");
        }
        let frac_mod = 10_u128.pow(dec as u32);
        let int_part = rounded_scaled / frac_mod;
        let frac_part = rounded_scaled % frac_mod;
        let extra_zeros = decimals.saturating_sub(12);
        if extra_zeros == 0 {
            format!("{sign}{int_part}.{frac_part:0width$}", width = dec)
        } else {
            format!(
                "{sign}{int_part}.{frac_part:0width$}{zeros}",
                width = dec,
                zeros = "0".repeat(extra_zeros)
            )
        }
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
        if !sc.matrix_tonnes.is_finite() || sc.matrix_tonnes < 0.0 {
            return Err(format!(
                "scenario {}: matrix_tonnes must be finite and nonnegative",
                sc.id
            ));
        }
        if let Some(mp) = sc.matrix_price_per_t {
            if mp.micro < 0 {
                return Err(format!(
                    "scenario {}: matrix_price_per_t must be nonnegative",
                    sc.id
                ));
            }
        }
        if let Some(opex) = sc.opex {
            if opex.micro < 0 {
                return Err(format!("scenario {}: opex must be nonnegative", sc.id));
            }
        }
        if let Some(sav) = sc.verified_disposal_savings {
            if sav.micro < 0 {
                return Err(format!(
                    "scenario {}: verified_disposal_savings must be nonnegative",
                    sc.id
                ));
            }
        }

        let mut non_matrix = Money::from_units(0);
        let mut unsold = 0usize;
        for st in &sc.streams {
            if !st.payable_tonnes.is_finite() || st.payable_tonnes < 0.0 {
                return Err(format!(
                    "scenario {} stream {}: payable_tonnes must be finite and nonnegative",
                    sc.id, st.flow_id
                ));
            }
            for (field, val) in [
                ("unit_price", st.unit_price),
                ("impurity_discount_per_t", st.impurity_discount_per_t),
                ("logistics_per_t", st.logistics_per_t),
                ("preparation_per_t", st.preparation_per_t),
            ] {
                if let Some(m) = val {
                    if m.micro < 0 {
                        return Err(format!(
                            "scenario {} stream {}: {field} must be nonnegative",
                            sc.id, st.flow_id
                        ));
                    }
                }
            }
            if st.status != ProductStatus::Sold {
                unsold += 1;
                continue;
            }
            let Some(price) = st.unit_price else {
                return Err(format!(
                    "scenario {} stream {}: status 'sold' requires unit_price",
                    sc.id, st.flow_id
                ));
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

/// Supported UI/report display languages mapped to display currencies.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum DisplayLanguage {
    Ru,
    En,
    Zh,
}

impl DisplayLanguage {
    /// Display currency code for this language: RU -> RUB, EN -> USD, ZH -> CNY.
    pub fn display_currency(self) -> &'static str {
        match self {
            Self::Ru => "RUB",
            Self::En => "USD",
            Self::Zh => "CNY",
        }
    }
}

fn default_nominal() -> u32 {
    1
}

/// Official (CBR RF) or explicitly overridden (contract/assumed) exchange rate to RUB.
#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct FxRate {
    /// ISO currency code (e.g. "USD", "CNY").
    pub currency: String,
    /// Official CBR nominal (e.g. 1 or 10 for CNY).
    #[serde(default = "default_nominal")]
    pub nominal: u32,
    /// Value in RUB per `nominal` units of `currency`.
    pub value_rub: f64,
    /// Rate date in ISO `YYYY-MM-DD`.
    pub date: String,
    /// Source URL or description (e.g. CBR XML daily URL).
    pub source: String,
    /// Optional 64-hex SHA-256 of the primary source response (e.g. raw CBR XML bytes).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sha256: Option<String>,
    /// Evidence status: `measured` (official CBR), `contract` (contractual override), or `assumed`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub status: Option<crate::evidence::DataStatus>,
    /// Optional link to an entry in `evidence_registry`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub evidence_id: Option<String>,
}

impl FxRate {
    /// Validate FX rate fields and return exact RUB per 1 unit of `currency` (`value_rub / nominal`).
    pub fn rub_per_unit(&self) -> Result<f64, String> {
        if self.currency.trim().is_empty() {
            return Err("fx_rate currency must not be empty".into());
        }
        if self.nominal == 0 {
            return Err(format!("fx_rate {}: nominal must be >= 1", self.currency));
        }
        if !self.value_rub.is_finite() || self.value_rub <= 0.0 {
            return Err(format!(
                "fx_rate {}: value_rub must be finite and positive",
                self.currency
            ));
        }
        if !crate::evidence::valid_iso_date(&self.date) {
            return Err(format!(
                "fx_rate {}: date {:?} must be YYYY-MM-DD",
                self.currency, self.date
            ));
        }
        if self.source.trim().is_empty() {
            return Err(format!(
                "fx_rate {}: source must not be empty",
                self.currency
            ));
        }
        if let Some(h) = &self.sha256 {
            if h.len() != 64 || !h.bytes().all(|b| b.is_ascii_hexdigit()) {
                return Err(format!(
                    "fx_rate {}: sha256 must be 64 hex characters",
                    self.currency
                ));
            }
        }
        Ok(self.value_rub / f64::from(self.nominal))
    }
}

/// Display-only currency conversion result. Base `source_rub` is never mutated.
#[derive(Debug, Clone, Serialize)]
pub struct DisplayMoney {
    pub display: String,
    pub currency: String,
    /// Exact untouched base amount in RUB (`Money` on `i128`).
    pub source_rub: Money,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub converted_value: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub rate_rub_per_unit: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub nominal: Option<u32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub rate_date: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub rate_status: Option<crate::evidence::DataStatus>,
    pub rate_missing: bool,
    pub formula: String,
}

/// Single-place rounding and display conversion from base RUB `Money` to the language's currency.
///
/// - `Ru` -> `RUB` (`₽`), no FX conversion needed
/// - `En` -> `USD`
/// - `Zh` -> `CNY` (explicitly labelled `CNY` to avoid confusion with JPY)
/// - When no rate is available for `USD` or `CNY`, never returns `0` or `NaN`:
///   sets `rate_missing = true` and displays a localized "FX rate not set" notice with base RUB.
pub fn format_money_for_language(
    rub: Money,
    lang: DisplayLanguage,
    rates: &[FxRate],
    decimals: usize,
) -> DisplayMoney {
    let decimals = decimals.min(12);
    let rub_val = rub.to_units_f64();
    if lang == DisplayLanguage::Ru {
        return DisplayMoney {
            display: format!("{rub_val:.decimals$} ₽"),
            currency: "RUB".into(),
            source_rub: rub,
            converted_value: Some(rub_val),
            rate_rub_per_unit: Some(1.0),
            nominal: Some(1),
            rate_date: None,
            rate_status: None,
            rate_missing: false,
            formula: format!("{rub_val:.decimals$} RUB (base currency)"),
        };
    }

    let target = lang.display_currency();
    let found = rates
        .iter()
        .find(|r| r.currency.eq_ignore_ascii_case(target));
    let Some(fx) = found else {
        let missing_label = match lang {
            DisplayLanguage::En => format!("FX rate not set ({rub_val:.decimals$} RUB)"),
            DisplayLanguage::Zh => format!("未设置汇率 ({rub_val:.decimals$} RUB)"),
            DisplayLanguage::Ru => format!("курс не задан ({rub_val:.decimals$} ₽)"),
        };
        return DisplayMoney {
            display: missing_label,
            currency: "RUB".into(),
            source_rub: rub,
            converted_value: None,
            rate_rub_per_unit: None,
            nominal: None,
            rate_date: None,
            rate_status: None,
            rate_missing: true,
            formula: format!(
                "no {target}/RUB rate provided; showing base {rub_val:.decimals$} RUB"
            ),
        };
    };

    let Ok(rate) = fx.rub_per_unit() else {
        return DisplayMoney {
            display: format!("FX rate invalid ({rub_val:.decimals$} RUB)"),
            currency: "RUB".into(),
            source_rub: rub,
            converted_value: None,
            rate_rub_per_unit: None,
            nominal: Some(fx.nominal),
            rate_date: Some(fx.date.clone()),
            rate_status: fx.status,
            rate_missing: true,
            formula: format!("invalid {target}/RUB rate"),
        };
    };

    // Single-place display conversion and rounding:
    let raw_converted = rub_val / rate;
    let factor = 10_f64.powi(decimals as i32);
    let rounded = (raw_converted * factor).round() / factor;
    let clean = if rounded.abs() < 1e-12 { 0.0 } else { rounded };
    let display = format!("{clean:.decimals$} {target}");
    let formula = format!(
        "{rub_val:.2} RUB / ({:.4} RUB / {} {target}) = {clean:.decimals$} {target}",
        fx.value_rub, fx.nominal
    );

    DisplayMoney {
        display,
        currency: target.into(),
        source_rub: rub,
        converted_value: Some(clean),
        rate_rub_per_unit: Some(rate),
        nominal: Some(fx.nominal),
        rate_date: Some(fx.date.clone()),
        rate_status: fx.status,
        rate_missing: false,
        formula,
    }
}

fn extract_tag<'a>(chunk: &'a str, tag: &str) -> Option<&'a str> {
    let open = format!("<{tag}>");
    let close = format!("</{tag}>");
    let start = chunk.find(&open)? + open.len();
    let end = chunk[start..].find(&close)? + start;
    Some(chunk[start..end].trim())
}

/// Zero-dependency parser for official CBR RF `XML_daily.asp` response bytes.
///
/// Extracts requested currency codes (e.g. `["USD", "CNY"]`), respects `<Nominal>`
/// (e.g. 1 or 10 for CNY), converts CBR `DD.MM.YYYY` date to ISO `YYYY-MM-DD`,
/// and attaches the exact SHA-256 hash of the raw XML response bytes.
pub fn parse_cbr_xml_daily(
    xml_bytes: &[u8],
    currencies: &[&str],
    source_url: &str,
) -> Result<Vec<FxRate>, String> {
    let sha256 = crate::sha256::hex(xml_bytes);
    // CBR XML tags, Date, CharCode, Nominal, and Value are pure ASCII (even in windows-1251).
    let ascii: String = xml_bytes
        .iter()
        .map(|&b| if b < 128 { b as char } else { '?' })
        .collect();

    let date_marker = "Date=\"";
    let d_start = ascii
        .find(date_marker)
        .ok_or_else(|| "CBR XML missing ValCurs Date attribute".to_string())?
        + date_marker.len();
    let d_end = ascii[d_start..]
        .find('"')
        .ok_or_else(|| "CBR XML malformed Date attribute".to_string())?
        + d_start;
    let raw_date = &ascii[d_start..d_end];
    let iso_date =
        if raw_date.len() == 10 && raw_date.as_bytes()[2] == b'.' && raw_date.as_bytes()[5] == b'.'
        {
            format!(
                "{}-{}-{}",
                &raw_date[6..10],
                &raw_date[3..5],
                &raw_date[0..2]
            )
        } else {
            raw_date.to_string()
        };

    let mut out = Vec::new();
    let mut rest = ascii.as_str();
    while let Some(v_start) = rest.find("<Valute") {
        let after = &rest[v_start..];
        let Some(v_end) = after.find("</Valute>") else {
            break;
        };
        let block = &after[..v_end];
        rest = &after[v_end + "</Valute>".len()..];

        let Some(code) = extract_tag(block, "CharCode") else {
            continue;
        };
        if !currencies.iter().any(|c| c.eq_ignore_ascii_case(code)) {
            continue;
        }
        let nominal_str = extract_tag(block, "Nominal")
            .ok_or_else(|| format!("CBR XML {code}: missing Nominal"))?;
        let value_str =
            extract_tag(block, "Value").ok_or_else(|| format!("CBR XML {code}: missing Value"))?;
        let nominal: u32 = nominal_str
            .parse()
            .map_err(|_| format!("CBR XML {code}: invalid Nominal {nominal_str:?}"))?;
        let value_rub: f64 = value_str
            .replace(',', ".")
            .parse()
            .map_err(|_| format!("CBR XML {code}: invalid Value {value_str:?}"))?;
        let fx = FxRate {
            currency: code.to_uppercase(),
            nominal,
            value_rub,
            date: iso_date.clone(),
            source: source_url.to_string(),
            sha256: Some(sha256.clone()),
            status: Some(crate::evidence::DataStatus::Measured),
            evidence_id: None,
        };
        fx.rub_per_unit()?;
        out.push(fx);
    }
    Ok(out)
}
