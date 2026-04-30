/// Estimated USD spend from token counts and model price per 1M tokens (OpenRouter-style).
pub fn estimate_usd(
    prompt_tokens: u32,
    completion_tokens: u32,
    prompt_usd_per_million: Option<f64>,
    completion_usd_per_million: Option<f64>,
) -> Option<f64> {
    let pp = prompt_usd_per_million?;
    let pc = completion_usd_per_million?;
    Some(
        (prompt_tokens as f64 / 1_000_000.0) * pp
            + (completion_tokens as f64 / 1_000_000.0) * pc,
    )
}

pub fn usd_to_rub(usd: f64, usd_rub: f64) -> f64 {
    usd * usd_rub
}
