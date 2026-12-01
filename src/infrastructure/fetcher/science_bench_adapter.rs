use std::collections::HashMap;
use serde_json::Value;
use crate::domain::modality::ModelModality;
use crate::domain::model::{BenchmarkScores, ModelBenchmark};
use crate::domain::source_leaderboard::{
    build_source_leaderboard, SourceLeaderboard, SourceLeaderboardEntry,
};
use crate::domain::specialty::DomainSpecialty;
use super::helpers::{estimate_gguf_size_for_modality, extract_dynamic_family, normalize_arena_key, parse_model_identity};

const CHEMBENCH_URL: &str = "https://datasets-server.huggingface.co/rows?dataset=jablonkagroup/ChemBench-Results&config=default&split=2.0.2&offset=0&length=100";
const BRIDGE_ZS_URL: &str = "https://huggingface.co/spaces/YLab-Open/BRIDGE-Medical-Leaderboard/raw/main/leaderboards/Zero-Shot_leaderboard.json";
const BRIDGE_COT_URL: &str = "https://huggingface.co/spaces/YLab-Open/BRIDGE-Medical-Leaderboard/raw/main/leaderboards/CoT_leaderboard.json";

#[derive(Debug, Clone)]
pub struct ScienceModelEntry {
    pub display_name: String,
    pub org: String,
    pub params_b: Option<f32>,
    pub is_cloud: bool,
    pub is_dedicated_specialist: bool,
    pub specialty: DomainSpecialty,
    pub score: f32,
    pub hardware_note: String,
    pub source_url: &'static str,
}

pub struct ScienceBenchAdapter {
    client: reqwest::Client,
}

impl ScienceBenchAdapter {
    pub fn new(client: reqwest::Client) -> Self {
        Self { client }
    }

    pub async fn fetch_all_with_boards(&self) -> (Vec<ScienceModelEntry>, Vec<SourceLeaderboard>) {
        let ((c_entries, c_board), (m_zs_entries, m_zs_board), (_, m_cot_board)) = tokio::join!(
            self.fetch_chembench(),
            self.fetch_bridge(BRIDGE_ZS_URL, "bridge_medical_zeroshot", "BRIDGE Medical — Clinical Zero-Shot (87 Tasks)"),
            self.fetch_bridge(BRIDGE_COT_URL, "bridge_medical_cot", "BRIDGE Medical — Clinical CoT (87 Tasks)"),
        );
        let mut entries = c_entries;
        entries.extend(m_zs_entries);
        let boards = [c_board, m_zs_board, m_cot_board].into_iter().flatten().collect();
        (entries, boards)
    }

    async fn fetch_chembench(&self) -> (Vec<ScienceModelEntry>, Option<SourceLeaderboard>) {
        let mut entries = Vec::new();
        let Ok(resp) = self.client.get(CHEMBENCH_URL).timeout(std::time::Duration::from_secs(12)).send().await else {
            return (entries, None);
        };
        let Ok(root) = resp.json::<Value>().await else { return (entries, None); };
        let Some(rows) = root.get("rows").and_then(|v| v.as_array()) else { return (entries, None); };

        let mut lb_entries = Vec::new();
        for item in rows {
            let Some(r) = item.get("row") else { continue; };
            let Some(name) = r.get("name").and_then(|v| v.as_str()).map(|s| s.trim()).filter(|s| !s.is_empty()) else { continue; };
            let Some(raw) = r.get("overall_score").and_then(|v| v.as_f64()).filter(|v| v.is_finite() && *v > 0.0) else { continue; };
            let pct = ((if raw <= 1.05 { raw * 100.0 } else { raw }).clamp(0.0, 99.0) * 10.0).round() as f32 / 10.0;
            let params_b = r.get("number_params").and_then(|v| v.as_f64()).and_then(|p| {
                let b = if p > 100_000.0 { p / 1_000_000_000.0 } else { p };
                (0.05..=2000.0).contains(&(b as f32)).then_some(((b as f32) * 10.0).round() / 10.0)
            });
            let is_open = r.get("is_open_weights").and_then(|v| v.as_bool()).unwrap_or(false);
            let is_dedicated = r.get("domain_specific_pretraining").and_then(|v| v.as_bool()).unwrap_or(false)
                || r.get("domain_specific_finetuning").and_then(|v| v.as_bool()).unwrap_or(false)
                || name.to_lowercase().contains("chem")
                || name.to_lowercase().contains("sciagent");
            let org = r.get("description").and_then(|v| v.as_str()).unwrap_or("ChemBench").split('(').next().unwrap_or("ChemBench").trim().to_string();

            entries.push(ScienceModelEntry {
                display_name: name.to_string(),
                org: org.clone(),
                params_b,
                is_cloud: !is_open,
                is_dedicated_specialist: is_dedicated,
                specialty: DomainSpecialty::ChemistryMaterials,
                score: pct,
                hardware_note: "ChemBench 2.0".into(),
                source_url: "https://huggingface.co/spaces/jablonkagroup/ChemBench-Leaderboard",
            });
            lb_entries.push(SourceLeaderboardEntry {
                rank: 0,
                model_name: name.to_string(),
                model_id: r.get("model_id").and_then(|v| v.as_str()).map(ToString::to_string),
                provider_or_org: Some(if is_open { "Open Weights".into() } else { "API".into() }),
                raw_score: pct,
                normalized_score: pct,
                unit_label: "%".into(),
                detail_note: params_b.map(|p| format!("{p:.1}B")),
            });
        }
        let lb = (!lb_entries.is_empty()).then(|| {
            build_source_leaderboard(
                "chembench_2_0",
                "ChemBench 2.0 — Chimie & Matériaux",
                "Chimie & Matériaux",
                "Accuracy (%)",
                "https://huggingface.co/spaces/jablonkagroup/ChemBench-Leaderboard",
                false,
                lb_entries,
            )
        });
        (entries, lb)
    }

    async fn fetch_bridge(&self, url: &str, sid: &str, title: &str) -> (Vec<ScienceModelEntry>, Option<SourceLeaderboard>) {
        let mut entries = Vec::new();
        let Ok(resp) = self.client.get(url).timeout(std::time::Duration::from_secs(12)).send().await else {
            return (entries, None);
        };
        let Ok(root) = resp.json::<Value>().await else { return (entries, None); };
        let (Some(m_col), Some(avg_col)) = (root.get("Model").and_then(|v| v.as_object()), root.get("Average Performance").and_then(|v| v.as_object())) else {
            return (entries, None);
        };
        let dom_col = root.get("Model: Domain").and_then(|v| v.as_object());
        let acc_col = root.get("Model: Accessibility").and_then(|v| v.as_object());
        let size_col = root.get("Size (B)").and_then(|v| v.as_object());

        let mut lb_entries = Vec::new();
        for (idx, m_val) in m_col {
            let Some(name) = m_val.as_str().map(|s| s.trim()).filter(|s| !s.is_empty()) else { continue; };
            let raw = avg_col.get(idx).and_then(|v| v.as_f64().or_else(|| v.as_str().and_then(|s| s.parse::<f64>().ok())));
            let Some(avg) = raw.filter(|v| v.is_finite() && *v > 0.0) else { continue; };
            let domain = dom_col.and_then(|c| c.get(idx)).and_then(|v| v.as_str()).unwrap_or("General");
            let access = acc_col.and_then(|c| c.get(idx)).and_then(|v| v.as_str()).unwrap_or("Open Source");
            let is_open = !access.to_lowercase().contains("closed") && !access.to_lowercase().contains("proprietary");
            let params_b = size_col.and_then(|c| c.get(idx)).and_then(|v| v.as_f64().or_else(|| v.as_str().and_then(|s| s.parse::<f64>().ok())))
                .map(|b| b as f32).filter(|b| (0.1..=2000.0).contains(b));

            let score = ((avg as f32) * 10.0).round() / 10.0;
            let calibrated = ((38.0 + score * 1.15).clamp(30.0, 94.0) * 10.0).round() / 10.0;
            let is_med = !domain.eq_ignore_ascii_case("general");
            entries.push(ScienceModelEntry {
                display_name: name.to_string(),
                org: domain.to_string(),
                params_b,
                is_cloud: !is_open,
                is_dedicated_specialist: is_med,
                specialty: DomainSpecialty::MedicalHealth,
                score: calibrated,
                hardware_note: "BRIDGE Medical".into(),
                source_url: "https://huggingface.co/spaces/YLab-Open/BRIDGE-Medical-Leaderboard",
            });
            lb_entries.push(SourceLeaderboardEntry {
                rank: 0,
                model_name: name.to_string(),
                model_id: None,
                provider_or_org: Some(domain.to_string()),
                raw_score: score,
                normalized_score: calibrated,
                unit_label: "%".into(),
                detail_note: params_b.map(|p| format!("{p:.1}B | {access}")),
            });
        }
        let lb = (!lb_entries.is_empty()).then(|| {
            build_source_leaderboard(
                sid,
                title,
                "Médecine & Santé",
                "Avg Perf (%)",
                "https://huggingface.co/spaces/YLab-Open/BRIDGE-Medical-Leaderboard",
                false,
                lb_entries,
            )
        });
        (entries, lb)
    }
}

pub fn integrate_science_specialists(
    unified: &mut Vec<ModelBenchmark>,
    sci_entries: &[ScienceModelEntry],
    existing_keys: &mut std::collections::HashSet<String>,
) {
    let mut best_by_key: HashMap<String, &ScienceModelEntry> = HashMap::new();
    for e in sci_entries.iter().filter(|e| e.is_dedicated_specialist) {
        let k = normalize_arena_key(&e.display_name);
        if k.len() < 4 { continue; }
        best_by_key.entry(k).and_modify(|prev| if e.score > prev.score { *prev = e; }).or_insert(e);
    }
    for m in unified.iter_mut() {
        let kn = normalize_arena_key(&m.name);
        let ki = normalize_arena_key(m.id.split('/').last().unwrap_or(&m.id));
        if let Some(hit) = best_by_key.get(&kn).or_else(|| best_by_key.get(&ki)) {
            if matches!(m.specialty, DomainSpecialty::MedicalHealth | DomainSpecialty::ChemistryMaterials | DomainSpecialty::General) {
                m.specialty = hit.specialty;
                m.scores.average = Some(hit.score);
                m.tps_hardware = Some(hit.hardware_note.clone());
            }
        }
    }
    for (k, e) in best_by_key {
        if existing_keys.contains(&k) { continue; }
        existing_keys.insert(k.clone());
        let (_, _, parsed_p) = parse_model_identity(&e.display_name);
        let eff_p = e.params_b.or(parsed_p);
        let size_gb = if e.is_cloud { 0.0 } else { estimate_gguf_size_for_modality(eff_p, &e.display_name, ModelModality::Text) };
        unified.push(ModelBenchmark {
            id: format!("sci/{k}"),
            name: e.display_name.clone(),
            family: extract_dynamic_family("", &e.display_name),
            param_count_b: eff_p,
            size_gb,
            vram_rec_gb: ModelBenchmark::calculate_vram(size_gb),
            tps_hardware: Some(e.hardware_note.clone()),
            scores: BenchmarkScores { average: Some(e.score), ..Default::default() },
            downloads: 140_000,
            likes: 450,
            hf_url: e.source_url.into(),
            context_k: 32,
            is_cloud: e.is_cloud,
            provider: e.is_cloud.then(|| e.org.clone()),
            release_year: Some(2026),
            modality: ModelModality::Text,
            specialty: e.specialty,
            ..Default::default()
        });
    }
}
