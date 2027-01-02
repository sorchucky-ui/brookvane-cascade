//! Standalone offline executive HTML report in RustyFiles (GPUI/Zed) style.
//!
//! Renders a single self-contained HTML file with zero external network requests,
//! light/dark themes, RU/EN/ZH localization, interactive SVG Sankey diagram,
//! 5 director KPI cards, 4 independent verdict axes, Ctrl+K command palette,
//! two-panel scenario comparison, and a side inspector drilling down to formulas and evidence.

use crate::Report;

const HTML_TEMPLATE: &str = include_str!("executive_ui.html");

/// Render a validated audit report as a standalone offline executive HTML document.
pub fn report_executive_html(report: &Report) -> Result<String, String> {
    let raw_json = serde_json::to_string(report).map_err(|e| e.to_string())?;
    let safe_json = raw_json
        .replace('<', "\\u003c")
        .replace('\u{2028}', "\\u2028")
        .replace('\u{2029}', "\\u2029");
    Ok(HTML_TEMPLATE.replace("__CASCADE_REPORT_JSON__", &safe_json))
}
