use crate::domain::model::BenchmarkScores;
pub use super::family_parser::{
    canonicalize_family_case, canonicalize_provider_slug, extract_dynamic_family, is_version_or_size_token,
};

pub fn parse_model_identity(full_id: &str) -> (String, String, Option<f32>) {
    let repo_name = full_id.split('/').last().unwrap_or(full_id);
    let mut clean = repo_name.to_string();

    let strip_suffixes = [
        "-GGUF", "-gguf", ".gguf", "-iMatrix", "-NVFP4", "-GSQ-RCO",
        "-abliterated", "-MTP", "-UD", "-unsloth", "-Instruct", "-instruct",
    ];

    for s in strip_suffixes {
        clean = clean.replace(s, "");
    }

    let family = extract_dynamic_family(full_id, &clean);

    let mut params_b: Option<f32> = None;
    let tokens: Vec<&str> = clean.split(|c: char| !c.is_alphanumeric() && c != '.').collect();
    for token in tokens {
        let t_low = token.to_lowercase();
        // Skip active-parameter MoE tokens like "A23B" when searching total weight count
        if t_low.starts_with('a') && t_low.ends_with('b') && t_low.len() >= 3 && t_low[1..t_low.len() - 1].chars().next().is_some_and(|c| c.is_ascii_digit()) {
            continue;
        }
        if t_low.ends_with('b') && t_low.len() >= 2 {
            let num_str = &t_low[..t_low.len() - 1];
            if let Ok(num) = num_str.parse::<f32>() {
                if (0.05..=2500.0).contains(&num) {
                    params_b = Some(params_b.map_or(num, |prev| prev.max(num)));
                }
            }
        } else if t_low.ends_with('t') && t_low.len() >= 2 {
            let num_str = &t_low[..t_low.len() - 1];
            if let Ok(num) = num_str.parse::<f32>() {
                if (0.1..=20.0).contains(&num) {
                    let in_b = num * 1000.0;
                    params_b = Some(params_b.map_or(in_b, |prev| prev.max(in_b)));
                }
            }
        } else if t_low.ends_with('m') && t_low.len() >= 2 {
            let num_str = &t_low[..t_low.len() - 1];
            if let Ok(num) = num_str.parse::<f32>() {
                if (10.0..=1000.0).contains(&num) && params_b.is_none() {
                    params_b = Some(num / 1000.0);
                }
            }
        }
    }

    (clean, family, params_b)
}

pub fn estimate_gguf_size(params_b: Option<f32>, name: &str) -> f32 {
    if let Some(p) = params_b {
        let est = (p * 0.58).max(0.15);
        (est * 10.0).round() / 10.0
    } else {
        let lower = name.to_lowercase();
        if lower.contains("70b") { 40.5 }
        else if lower.contains("32b") || lower.contains("35b") { 19.5 }
        else if lower.contains("27b") { 16.2 }
        else if lower.contains("14b") { 8.6 }
        else if lower.contains("8b") || lower.contains("9b") || lower.contains("7b") { 4.9 }
        else if lower.contains("3b") || lower.contains("4b") { 2.2 }
        else if lower.contains("1.5b") || lower.contains("1b") { 0.9 }
        else if lower.contains("0.5b") { 0.35 }
        else if lower.contains("360m") || lower.contains("135m") { 0.22 }
        else { 3.5 }
    }
}

pub fn estimate_gguf_size_for_modality(
    params_b: Option<f32>,
    name: &str,
    modality: crate::domain::modality::ModelModality,
) -> f32 {
    if params_b.is_some() {
        return estimate_gguf_size(params_b, name);
    }
    let named = estimate_gguf_size(None, name);
    if (named - 3.5).abs() > 0.01 {
        return named;
    }
    let low = name.to_lowercase();
    let has_size_tok = low
        .split(|c: char| !c.is_alphanumeric())
        .any(|t| matches!(t, "mini" | "small" | "nano" | "tiny" | "micro" | "lite"));
    if has_size_tok {
        return 2.4;
    }
    use crate::domain::modality::ModelModality;
    match modality {
        ModelModality::VideoGen => 14.0,
        ModelModality::ImageGen => 9.5,
        ModelModality::ThreeDGen => 5.5,
        ModelModality::MusicGen => 3.4,
        ModelModality::AudioSpeech => 2.2,
        ModelModality::Embedding => 0.6,
        ModelModality::Text | ModelModality::Multimodal => 8.5,
    }
}

pub fn normalize(s: &str) -> String {
    s.to_lowercase().chars().filter(|c| c.is_alphanumeric()).collect()
}

/// Strips generic effort/resolution/harness suffixes in parentheses before cross-source normalization.
pub fn normalize_arena_key(raw: &str) -> String {
    let mut s = raw.trim().to_lowercase();
    for pat in [
        "(xhigh)", "(high)", "(max)", "(medium)", "(med)", "(low)", "(minimal)",
        "(thinking)", "(non-thinking)", "(preview)", "(latest)", "(720p)", "(1080p)",
        "(audio)", "(audio, 1080p)", "(comfyui)", "(tts)",
    ] {
        s = s.replace(pat, " ");
    }
    normalize(&s)
}

pub fn generate_ollama_tag(family: &str, params_b: Option<f32>) -> Option<String> {
    let base = family.trim();
    if base.is_empty() || base.eq_ignore_ascii_case("other") {
        return None;
    }
    let slug = base.to_lowercase().replace(' ', "-");
    let p = params_b?;
    if p >= 70.0 { Some(format!("{slug}:70b")) }
    else if p >= 30.0 { Some(format!("{slug}:32b")) }
    else if p >= 14.0 { Some(format!("{slug}:14b")) }
    else if p >= 7.0 { Some(format!("{slug}:8b")) }
    else if p >= 3.0 { Some(format!("{slug}:3b")) }
    else if p >= 1.0 { Some(format!("{slug}:1.5b")) }
    else if p >= 0.3 { Some(format!("{slug}:0.5b")) }
    else { Some(format!("{slug}:latest")) }
}

/// Continuous smooth logarithmic baseline estimator for unbenchmarked open-weight models.
/// Capped cleanly below verified benchmarks so real measured scores always outrank priors.
pub fn estimate_scores(name: &str, params_b: Option<f32>) -> BenchmarkScores {
    let lower = name.to_lowercase();
    let base_intel: f32 = match params_b {
        Some(p) if p > 0.05 => (22.0 + 11.2 * (p + 0.5).ln()).clamp(15.0, 76.5),
        _ => 38.0,
    };

    let is_distill = lower.contains("distill");
    let is_reasoning = lower.contains("-r1") || lower.contains("reason") || lower.contains("think");
    let mut bonus: f32 = if is_reasoning && !is_distill { 2.5 } else { 0.0 };
    if is_distill {
        bonus -= 3.0;
    }

    let mmlu = (((base_intel + bonus).clamp(12.0, 77.5)) * 10.0).round() / 10.0;

    // Heuristic size fallback MUST NOT fabricate verified SWE-Bench (coding) or BFCL (agentic) scores
    BenchmarkScores {
        open_llm: Some(mmlu),
        average: Some(mmlu),
        ..Default::default()
    }
}

pub fn estimate_tps(params_b: Option<f32>) -> (Option<f32>, Option<String>) {
    match params_b {
        Some(p) if p <= 0.5 => (Some(280.0), Some("Micro-IoT / Pi5 CPU".to_string())),
        Some(p) if p <= 1.5 => (Some(180.0), Some("Raspberry Pi 5 CPU".to_string())),
        Some(p) if p <= 4.0 => (Some(120.0), Some("Jetson / RTX 4060".to_string())),
        Some(p) if p <= 8.0 => (Some(95.0), Some("RTX 4060 (8GB)".to_string())),
        Some(p) if p <= 14.0 => (Some(68.0), Some("RTX 4080 (16GB)".to_string())),
        Some(p) if p <= 27.0 => (Some(48.0), Some("RTX 4090 (24GB)".to_string())),
        Some(p) if p <= 35.0 => (Some(38.0), Some("RTX 4090 (Offload)".to_string())),
        _ => (Some(18.0), Some("Workstation / Offload".to_string())),
    }
}

/// Extracts a release year dynamically from repository tokens (`YYYY` or `YYMM`) and API upload date.
pub fn extract_release_year(id: &str, name: &str, created_at: Option<&str>) -> Option<u16> {
    let combined = format!("{id} {name}");
    for tok in combined.split(|c: char| !c.is_ascii_digit()).filter(|t| t.len() == 4) {
        if let Ok(num) = tok.parse::<u16>() {
            if (2022..=2030).contains(&num) { return Some(num); }
            let yy = num / 100;
            let mm = num % 100;
            if (22..=30).contains(&yy) && (1..=12).contains(&mm) { return Some(2000 + yy); }
        }
    }

    if let Some(c) = created_at.and_then(|s| s.get(0..4)).and_then(|s| s.parse::<u16>().ok()) {
        if (2020..=2030).contains(&c) { return Some(c); }
    }

    Some(2025)
}

/// Executes concurrent async tasks in polite bounded batches of 4 via `tokio::spawn` while strictly preserving input order.
pub async fn join_indexed<F, T>(futs: impl IntoIterator<Item = F>) -> Vec<Option<T>>
where
    F: std::future::Future<Output = T> + Send + 'static,
    T: Send + 'static,
{
    const BATCH_SIZE: usize = 4;
    let mut pending: Vec<F> = futs.into_iter().collect();
    let mut out = Vec::with_capacity(pending.len());
    while !pending.is_empty() {
        let take_n = BATCH_SIZE.min(pending.len());
        let handles: Vec<_> = pending.drain(..take_n).map(tokio::spawn).collect();
        for h in handles {
            out.push(h.await.ok());
        }
        if !pending.is_empty() {
            tokio::time::sleep(std::time::Duration::from_millis(50)).await;
        }
    }
    out
}
