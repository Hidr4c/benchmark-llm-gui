use std::collections::HashMap;
use serde::Deserialize;
use crate::domain::modality::ModelModality;
use crate::domain::source_leaderboard::{
    build_source_leaderboard, SourceLeaderboard, SourceLeaderboardEntry,
};
use crate::domain::specialty::DomainSpecialty;
use super::helpers::normalize_arena_key;

struct HfLbSpec<'a> {
    dataset_id: &'a str,
    title: &'a str,
    cat: &'a str,
    kind: &'a str,
    metric: &'a str,
}

const HF_LB_SPECS: [HfLbSpec<'static>; 31] = [
    HfLbSpec { dataset_id: "SWE-bench/SWE-bench_Verified", title: "HF — SWE-bench Verified", cat: "Coding", kind: "coding", metric: "Resolved (%)" },
    HfLbSpec { dataset_id: "ScaleAI/SWE-bench_Pro", title: "HF — SWE-bench Pro", cat: "Coding", kind: "coding", metric: "Resolved (%)" },
    HfLbSpec { dataset_id: "datacurve/deep-swe", title: "HF — DeepSWE", cat: "Coding", kind: "coding", metric: "Resolved (%)" },
    HfLbSpec { dataset_id: "SWE-bench/SWE-bench_Multilingual", title: "HF — SWE-bench Multilingual", cat: "Coding", kind: "coding", metric: "Resolved (%)" },
    HfLbSpec { dataset_id: "harborframework/terminal-bench-2.1", title: "HF — Terminal-Bench 2.1", cat: "Agents", kind: "agentic", metric: "Success (%)" },
    HfLbSpec { dataset_id: "harborframework/terminal-bench-2.0", title: "HF — Terminal-Bench 2.0", cat: "Agents", kind: "agentic", metric: "Success (%)" },
    HfLbSpec { dataset_id: "internlm/WildClawBench", title: "HF — WildClawBench", cat: "Agents", kind: "agentic", metric: "Score (pts)" },
    HfLbSpec { dataset_id: "claw-eval/Claw-Eval", title: "HF — Claw-Eval", cat: "Agents", kind: "agentic", metric: "Success (%)" },
    HfLbSpec { dataset_id: "hkust-nlp/Toolathlon", title: "HF — Toolathlon", cat: "Agents", kind: "agentic", metric: "Success (%)" },
    HfLbSpec { dataset_id: "mercor/apex-agents", title: "HF — APEX-Agents", cat: "Agents", kind: "agentic", metric: "Pass@1 (%)" },
    HfLbSpec { dataset_id: "likaixin/ScreenSpot-Pro", title: "HF — ScreenSpot-Pro (GUI Agents)", cat: "Agents", kind: "agentic", metric: "Grounding (%)" },
    HfLbSpec { dataset_id: "agents-last-exam/agents-last-exam", title: "HF — Agents' Last Exam", cat: "Agents", kind: "agentic", metric: "Pass (%)" },
    HfLbSpec { dataset_id: "InternScience/ResearchClawBench", title: "HF — ResearchClawBench (Science)", cat: "Physique & Ingénierie", kind: "science", metric: "Score" },
    HfLbSpec { dataset_id: "google/physical-engineerings-last-exam", title: "HF — PLE-Bench (Physical & Electrical Eng)", cat: "Physique & Ingénierie", kind: "science", metric: "Solved (%)" },
    HfLbSpec { dataset_id: "harborframework/terminal-bench-science", title: "HF — Terminal-Bench Science", cat: "Physique & Ingénierie", kind: "science", metric: "Success (%)" },
    HfLbSpec { dataset_id: "LEXam-Benchmark/LEXam", title: "HF — LEXam (Legal / Droit)", cat: "Academic", kind: "gpqa", metric: "Score (%)" },
    HfLbSpec { dataset_id: "TIGER-Lab/MMLU-Pro", title: "HF — MMLU-Pro Official", cat: "Academic", kind: "mmlu_pro", metric: "Accuracy (%)" },
    HfLbSpec { dataset_id: "Idavidrein/gpqa", title: "HF — GPQA Diamond Official", cat: "Academic", kind: "gpqa", metric: "Accuracy (%)" },
    HfLbSpec { dataset_id: "cais/hle", title: "HF — Humanity's Last Exam", cat: "Academic", kind: "gpqa", metric: "Accuracy (%)" },
    HfLbSpec { dataset_id: "MathArena/aime_2026", title: "HF — AIME 2026 (MathArena)", cat: "Academic", kind: "math", metric: "Score (%)" },
    HfLbSpec { dataset_id: "MathArena/hmmt_feb_2026", title: "HF — HMMT Feb 2026 (MathArena)", cat: "Academic", kind: "math", metric: "Score (%)" },
    HfLbSpec { dataset_id: "allenai/IFBench_test", title: "HF — IFBench", cat: "Academic", kind: "ifeval", metric: "Score (%)" },
    HfLbSpec { dataset_id: "MMMU/MMMU_Pro", title: "HF — MMMU-Pro (Vision VLM)", cat: "Vision VLM (Entrée)", kind: "mmlu_pro", metric: "Accuracy (%)" },
    HfLbSpec { dataset_id: "MME-Benchmarks/Video-MME-v2", title: "HF — Video-MME v2 (Analyse Vidéo VLM)", cat: "Vision VLM (Entrée)", kind: "vlm_video", metric: "Accuracy (%)" },
    HfLbSpec { dataset_id: "MBZUAI/longshot-bench", title: "HF — LongShot Bench (Omni VLM)", cat: "Vision VLM (Entrée)", kind: "vlm_video", metric: "Score (%)" },
    HfLbSpec { dataset_id: "PaddlePaddle/Real5-OmniDocBench", title: "HF — Real5-OmniDocBench (OCR)", cat: "OCR & Docs (Entrée)", kind: "ocr_doc", metric: "Score (%)" },
    HfLbSpec { dataset_id: "allenai/olmOCR-bench", title: "HF — olmOCR-bench (OCR PDF)", cat: "OCR & Docs (Entrée)", kind: "ocr_doc", metric: "Score (%)" },
    HfLbSpec { dataset_id: "llamaindex/ParseBench", title: "HF — ParseBench (Doc Parsing)", cat: "OCR & Docs (Entrée)", kind: "ocr_doc", metric: "Score (%)" },
    HfLbSpec { dataset_id: "meituan-longcat/WBench", title: "HF — WBench (Video Generation)", cat: "Vidéo (Génération)", kind: "video", metric: "Score (%)" },
    HfLbSpec { dataset_id: "hf-audio/open-asr-leaderboard", title: "HF — Open ASR Leaderboard", cat: "Audio (ASR Écoute)", kind: "audio", metric: "WER (%) v" },
    HfLbSpec { dataset_id: "mteb/arguana", title: "HF — MTEB ArguAna Retrieval", cat: "Embeddings", kind: "embedding", metric: "nDCG@10" },
];

#[derive(Deserialize, Debug)]
struct HfLbEntry {
    #[serde(rename = "modelId")]
    model_id: Option<String>,
    value: Option<f64>,
    #[serde(default)]
    lower_is_better: Option<bool>,
    #[serde(default)]
    num_parameters: Option<f64>,
    #[serde(default)]
    notes: Option<String>,
}

#[derive(Debug, Clone, Default)]
pub struct HfLbModelRecord {
    pub model_id: String,
    pub display_name: String,
    pub params_b: Option<f32>,
    pub coding: Option<f32>,
    pub agentic: Option<f32>,
    pub mmlu_pro: Option<f32>,
    pub gpqa: Option<f32>,
    pub math_lvl5: Option<f32>,
    pub ifeval: Option<f32>,
    pub video_bench: Option<f32>,
    pub audio_bench: Option<f32>,
    pub domain_avg: Option<f32>,
    pub modality_hint: Option<ModelModality>,
    pub specialty_hint: Option<DomainSpecialty>,
}

pub struct HfLeaderboardsAdapter {
    client: reqwest::Client,
}

impl HfLeaderboardsAdapter {
    pub fn new(client: reqwest::Client) -> Self {
        Self { client }
    }

    async fn fetch_dataset_lb(client: reqwest::Client, dataset_id: &'static str) -> Vec<HfLbEntry> {
        let url = format!("https://huggingface.co/api/datasets/{dataset_id}/leaderboard");
        let Ok(resp) = client.get(&url).timeout(std::time::Duration::from_secs(12)).send().await else {
            return Vec::new();
        };
        resp.json::<Vec<HfLbEntry>>().await.unwrap_or_default()
    }

    /// Queries 28 official Hugging Face Hub Benchmark Leaderboards and builds individual rankings.
    pub async fn fetch_all_with_boards(&self) -> (HashMap<String, HfLbModelRecord>, Vec<SourceLeaderboard>) {
        let futs = HF_LB_SPECS.iter().map(|s| Self::fetch_dataset_lb(self.client.clone(), s.dataset_id));
        let results = super::helpers::join_indexed(futs).await;
        let mut map = HashMap::new();
        let mut boards = Vec::new();
        for (spec, rows) in HF_LB_SPECS.iter().zip(results) {
            if let Some(lb) = Self::ingest_rows(&mut map, spec, rows.unwrap_or_default()) {
                boards.push(lb);
            }
        }
        (map, boards)
    }

    pub async fn fetch_all(&self) -> HashMap<String, HfLbModelRecord> {
        self.fetch_all_with_boards().await.0
    }

    fn ingest_rows(map: &mut HashMap<String, HfLbModelRecord>, spec: &HfLbSpec<'_>, rows: Vec<HfLbEntry>) -> Option<SourceLeaderboard> {
        let vals: Vec<f64> = rows.iter().filter_map(|r| r.value.filter(|v| v.is_finite())).collect();
        if vals.is_empty() { return None; }
        let min_v = vals.iter().copied().fold(f64::INFINITY, f64::min);
        let max_v = vals.iter().copied().fold(f64::NEG_INFINITY, f64::max);
        let span = (max_v - min_v).max(1.0);
        let any_lower = rows.iter().any(|r| r.lower_is_better == Some(true));

        let mut lb_entries = Vec::with_capacity(rows.len());
        for r in rows {
            let (Some(model_id), Some(raw)) = (r.model_id.as_deref(), r.value.filter(|v| v.is_finite())) else { continue; };
            let is_lower_better = r.lower_is_better.unwrap_or(any_lower);
            if !is_lower_better && raw <= 0.0 { continue; }
            let cal_f64 = if spec.kind == "audio" && is_lower_better {
                (86.0 - raw * 1.8).clamp(32.0, 84.0)
            } else if max_v <= 1.05 {
                (raw * 100.0).clamp(0.0, 99.0)
            } else if max_v > 100.5 {
                48.0 + 44.0 * ((raw - min_v) / span).clamp(0.0, 1.0)
            } else {
                raw.clamp(0.0, 99.0)
            };
            let score = ((cal_f64 * 10.0).round() / 10.0) as f32;
            let params_b = r.num_parameters.and_then(|p| {
                let b = (p / 1_000_000_000.0) as f32;
                (0.05..=5000.0).contains(&b).then_some((b * 10.0).round() / 10.0)
            });

            let short = model_id.split('/').last().unwrap_or(model_id);
            let org = model_id.split('/').next().unwrap_or("").to_string();
            let mod_hint = match spec.dataset_id {
                "hf-audio/open-asr-leaderboard" => Some(ModelModality::AudioSpeech),
                "MMMU/MMMU_Pro" | "PaddlePaddle/Real5-OmniDocBench" | "allenai/olmOCR-bench" | "llamaindex/ParseBench" | "MBZUAI/longshot-bench" | "MME-Benchmarks/Video-MME-v2" => Some(ModelModality::Multimodal),
                "meituan-longcat/WBench" => Some(ModelModality::VideoGen),
                "mteb/arguana" => Some(ModelModality::Embedding),
                _ => None,
            };
            let spec_hint = match spec.kind {
                "ocr_doc" => Some(DomainSpecialty::DocumentOcr),
                "vlm_video" => Some(DomainSpecialty::VisionVlm),
                "audio" => Some(DomainSpecialty::SpeechAsr),
                "video" => Some(DomainSpecialty::VideoGeneration),
                _ => None,
            };

            for k in [normalize_arena_key(model_id), normalize_arena_key(short)] {
                if k.len() < 3 { continue; }
                let entry = map.entry(k).or_insert_with(|| HfLbModelRecord {
                    model_id: model_id.to_string(),
                    display_name: short.replace('-', " "),
                    params_b,
                    modality_hint: mod_hint,
                    specialty_hint: spec_hint,
                    ..Default::default()
                });
                if entry.params_b.is_none() { entry.params_b = params_b; }
                if entry.modality_hint.is_none() { entry.modality_hint = mod_hint; }
                if entry.specialty_hint.is_none() { entry.specialty_hint = spec_hint; }
                match spec.kind {
                    "coding" => entry.coding = Some(entry.coding.map_or(score, |o| o.max(score))),
                    "agentic" => entry.agentic = Some(entry.agentic.map_or(score, |o| o.max(score))),
                    "mmlu_pro" => entry.mmlu_pro = Some(entry.mmlu_pro.map_or(score, |o| o.max(score))),
                    "gpqa" | "science" => entry.gpqa = Some(entry.gpqa.map_or(score, |o| o.max(score))),
                    "math" => entry.math_lvl5 = Some(entry.math_lvl5.map_or(score, |o| o.max(score))),
                    "ifeval" => entry.ifeval = Some(entry.ifeval.map_or(score, |o| o.max(score))),
                    "video" => entry.video_bench = Some(entry.video_bench.map_or(score, |o| o.max(score))),
                    "audio" => entry.audio_bench = Some(entry.audio_bench.map_or(score, |o| o.max(score))),
                    "ocr_doc" | "vlm_video" | "embedding" => entry.domain_avg = Some(entry.domain_avg.map_or(score, |o| o.max(score))),
                    _ => {}
                }
            }

            let note = params_b.map(|p| format!("{p:.1}B")).or(r.notes);
            lb_entries.push(SourceLeaderboardEntry {
                rank: 0,
                model_name: short.to_string(),
                model_id: Some(model_id.to_string()),
                provider_or_org: (!org.is_empty()).then_some(org),
                raw_score: ((raw as f32) * 100.0).round() / 100.0,
                normalized_score: score,
                unit_label: if spec.kind == "audio" && is_lower_better { "WER %".into() } else if max_v > 100.5 { "pts".into() } else { "%".into() },
                detail_note: note,
            });
        }
        Some(build_source_leaderboard(
            &format!("hf_{}", spec.dataset_id.replace('/', "_")),
            spec.title,
            spec.cat,
            spec.metric,
            &format!("https://huggingface.co/datasets/{}", spec.dataset_id),
            any_lower,
            lb_entries,
        ))
    }
}
