use std::collections::{HashMap, HashSet};
use crate::domain::modality::ModelModality;
use crate::domain::model::{BenchmarkScores, ModelBenchmark};
use crate::domain::specialty::DomainSpecialty;
use super::aiiq_adapter::AiiqScoreRecord;
use super::code_eval_adapter::CodeEvalRecord;
use super::helpers::{canonicalize_provider_slug, estimate_gguf_size_for_modality, extract_dynamic_family, normalize_arena_key};
use super::hf_leaderboards_adapter::HfLbModelRecord;
use super::music_bio_adapter::{MusicArenaEntry, ProteinGymEntry};

/// Ensures fuzzy key matching preserves numeric version tokens so "3.8" never collides with "3.5".
pub fn version_digits_match(a: &str, b: &str) -> bool {
    let da: String = a.chars().filter(|c| c.is_ascii_digit()).collect();
    let db: String = b.chars().filter(|c| c.is_ascii_digit()).collect();
    da.is_empty() || db.is_empty() || da == db
}

/// Ensures distinct variant qualifiers (`tiny`, `mini`, `lora`, `pruned`, etc.) never borrow base flagship scores.
pub fn variant_qualifiers_match(a: &str, b: &str) -> bool {
    const QUALS: [&str; 9] = ["tiny", "mini", "nano", "small", "lite", "lora", "pruned", "distill", "flash"];
    let ca = a.replace("minimax", "mmax");
    let cb = b.replace("minimax", "mmax");
    QUALS.iter().all(|q| ca.contains(q) == cb.contains(q))
}

pub fn safe_fuzzy_find<'a, V>(map: &'a HashMap<String, V>, kn: &str, ki: &str) -> Option<&'a V> {
    let a = normalize_arena_key(kn);
    let b = normalize_arena_key(ki);
    let tail_b = ki.split('/').last().map(normalize_arena_key).unwrap_or_default();
    if let Some(hit) = map.get(&a).or_else(|| map.get(&b)).or_else(|| map.get(&tail_b)) {
        return Some(hit);
    }
    map.iter().find_map(|(k, v)| {
        if k.len() < 4 { return None; }
        let matched = a == *k || b.ends_with(k) || tail_b == *k
            || (a.contains(k) && a.len() <= k.len() + 6)
            || (k.contains(&a) && a.len() >= 5 && ks_len_ok(k.len(), a.len()));
        if matched && version_digits_match(&a, k) && variant_qualifiers_match(&a, k) { Some(v) } else { None }
    })
}

fn ks_len_ok(k_len: usize, a_len: usize) -> bool {
    k_len <= a_len + 5
}

/// Applies AIIQ, BigCodeBench/EvalPlus, Hugging Face Official 2026 Leaderboards, Music Arena,
/// and ProteinGym scores strictly without hardcoding any model names or scores.
pub fn integrate_external_leaderboards(
    unified: &mut Vec<ModelBenchmark>,
    aiiq_map: &HashMap<String, AiiqScoreRecord>,
    hf_lb_map: &HashMap<String, HfLbModelRecord>,
    music_map: &HashMap<String, MusicArenaEntry>,
    bio_map: &HashMap<String, ProteinGymEntry>,
    code_eval_map: &HashMap<String, CodeEvalRecord>,
    existing_keys: &mut HashSet<String>,
) {
    for m in unified.iter_mut() {
        let is_llm = matches!(m.modality, ModelModality::Text | ModelModality::Multimodal);
        let kn = normalize_arena_key(&m.name);
        let ki = normalize_arena_key(&m.id);

        if is_llm {
            if let Some(aiiq) = safe_fuzzy_find(aiiq_map, &kn, &ki) {
                apply_aiiq(m, aiiq);
            }
            if let Some(lb) = safe_fuzzy_find(hf_lb_map, &kn, &ki) {
                apply_hf_lb(m, lb);
            }
            if let Some(ce) = safe_fuzzy_find(code_eval_map, &kn, &ki) {
                m.scores.coding = Some(m.scores.coding.map_or(ce.coding_score, |o| o.max(ce.coding_score)));
            }
            if m.specialty == DomainSpecialty::GenomicsBio {
                if let Some(pg) = safe_fuzzy_find(bio_map, &kn, &ki) {
                    // Never inject biological sequence AUC into generalist OpenLLM/GPQA LLM pillars
                    m.scores.average = Some(m.scores.average.map_or(pg.score, |o| o.max(pg.score)));
                }
            }
        } else if m.modality == ModelModality::AudioSpeech {
            if let Some(lb) = safe_fuzzy_find(hf_lb_map, &kn, &ki) {
                if let Some(ab) = lb.audio_bench {
                    m.scores.audio_bench = Some(m.scores.audio_bench.map_or(ab, |o| o.max(ab)));
                }
                if lb.specialty_hint == Some(DomainSpecialty::SpeechAsr) {
                    m.specialty = DomainSpecialty::SpeechAsr;
                }
            }
        } else if m.modality == ModelModality::MusicGen {
            if let Some(mu) = safe_fuzzy_find(music_map, &kn, &ki) {
                m.scores.audio_bench = Some(m.scores.audio_bench.map_or(mu.score, |o| o.max(mu.score)));
                m.scores.average = Some(mu.score);
            }
        }
    }

    // Add unrepresented Hugging Face 2026 Official Leaderboard flagship repos with exact parameter sizes
    let mut seen_lb_ids = HashSet::new();
    for (key, rec) in hf_lb_map {
        if !seen_lb_ids.insert(rec.model_id.clone()) { continue; }
        if existing_keys.contains(key) || safe_key_exists(existing_keys, key) { continue; }
        let mod_det = rec.modality_hint.unwrap_or_else(|| ModelModality::detect(&rec.model_id, &rec.display_name, None, &[]));
        let mut spec = rec.specialty_hint.unwrap_or_else(|| DomainSpecialty::detect_with_context(&rec.model_id, &rec.display_name, None, &[], "", None, mod_det));
        if mod_det == ModelModality::Multimodal && spec == DomainSpecialty::General {
            spec = DomainSpecialty::VisionVlm;
        }
        let (_, _, parsed_p) = super::helpers::parse_model_identity(&rec.model_id);
        let eff_params = rec.params_b.or(parsed_p);
        let mut size_gb = estimate_gguf_size_for_modality(eff_params, &rec.display_name, mod_det);
        if eff_params.is_none() && matches!(mod_det, ModelModality::Text | ModelModality::Multimodal) {
            size_gb = size_gb.max(48.0);
        }
        let vram_rec_gb = ModelBenchmark::calculate_vram(size_gb);
        let primary_avg = rec.coding.or(rec.agentic).or(rec.mmlu_pro).or(rec.gpqa).or(rec.audio_bench).or(rec.video_bench).or(rec.domain_avg);
        existing_keys.insert(key.clone());
        unified.push(ModelBenchmark {
            id: rec.model_id.clone(),
            name: rec.display_name.clone(),
            family: extract_dynamic_family(&rec.model_id, &rec.display_name),
            param_count_b: rec.params_b,
            size_gb,
            vram_rec_gb,
            tps_hardware: Some("HF Leaderboard (Verified)".into()),
            scores: BenchmarkScores {
                coding: rec.coding,
                agentic: rec.agentic,
                mmlu_pro: rec.mmlu_pro,
                gpqa: rec.gpqa,
                math_lvl5: rec.math_lvl5,
                ifeval: rec.ifeval,
                open_llm: rec.mmlu_pro.or(rec.gpqa),
                video_bench: rec.video_bench,
                audio_bench: rec.audio_bench,
                average: primary_avg,
                ..Default::default()
            },
            downloads: 600_000,
            likes: 1_500,
            hf_url: format!("https://huggingface.co/{}", rec.model_id),
            is_moe: rec.params_b.is_some_and(|p| p >= 100.0),
            context_k: 128,
            is_cloud: false,
            release_year: Some(2026),
            modality: mod_det,
            specialty: spec,
            ..Default::default()
        });
    }

    // Add standalone Music Arena entries cleanly typed as SongVocals (vocals) or MusicCreation (instrumental)
    for (key, mu) in music_map {
        if existing_keys.contains(key) || safe_key_exists(existing_keys, key) { continue; }
        existing_keys.insert(key.clone());
        let (size_gb, vram_rec_gb) = if mu.is_cloud { (0.0, 0.0) } else { (3.4, ModelBenchmark::calculate_vram(3.4)) };
        let prov = canonicalize_provider_slug(&mu.org);
        let det_spec = DomainSpecialty::detect_with_context(key, &mu.display_name, Some("text-to-audio"), &[], "", None, ModelModality::MusicGen);
        let music_spec = if det_spec == DomainSpecialty::SongVocals || mu.is_vocal_song { DomainSpecialty::SongVocals } else { DomainSpecialty::MusicCreation };
        unified.push(ModelBenchmark {
            id: format!("music-arena/{key}"),
            name: mu.display_name.clone(),
            family: extract_dynamic_family("", &mu.display_name),
            size_gb,
            vram_rec_gb,
            tps_hardware: Some("Music Arena ELO".into()),
            scores: BenchmarkScores { audio_bench: Some(mu.score), average: Some(mu.score), ..Default::default() },
            downloads: mu.votes * 2_000,
            likes: mu.votes,
            hf_url: "https://huggingface.co/spaces/music-arena/music-arena".into(),
            context_k: 8,
            is_cloud: mu.is_cloud,
            provider: if mu.is_cloud { Some(prov) } else { None },
            release_year: Some(2026),
            modality: ModelModality::MusicGen,
            specialty: music_spec,
            ..Default::default()
        });
    }

    // Add standout ProteinGym biological foundation models cleanly under GenomicsBio
    for (key, pg) in bio_map {
        if existing_keys.contains(key) || safe_key_exists(existing_keys, key) { continue; }
        existing_keys.insert(key.clone());
        let (_, fam, p) = super::helpers::parse_model_identity(&pg.display_name);
        let size_gb = estimate_gguf_size_for_modality(p, &pg.display_name, ModelModality::Text);
        unified.push(ModelBenchmark {
            id: format!("proteingym/{key}"),
            name: format!("{} (ProteinGym)", pg.display_name),
            family: fam,
            param_count_b: p,
            size_gb,
            vram_rec_gb: ModelBenchmark::calculate_vram(size_gb),
            tps_hardware: Some(format!("ProteinGym AUC {:.3}", pg.mean_auc)),
            scores: BenchmarkScores { average: Some(pg.score), ..Default::default() },
            downloads: 180_000,
            likes: 600,
            hf_url: "https://github.com/OATML-Markslab/ProteinGym".into(),
            context_k: 4,
            is_cloud: false,
            release_year: Some(2025),
            modality: ModelModality::Text,
            specialty: DomainSpecialty::GenomicsBio,
            ..Default::default()
        });
    }
}

fn safe_key_exists(existing: &HashSet<String>, candidate: &str) -> bool {
    existing.iter().any(|k| {
        k.len() >= 5 && candidate.len() >= 5
            && (k == candidate || ((k.contains(candidate) && k.len() <= candidate.len() + 4) || (candidate.contains(k) && candidate.len() <= k.len() + 4)))
            && version_digits_match(k, candidate)
    })
}

fn apply_aiiq(m: &mut ModelBenchmark, rec: &AiiqScoreRecord) {
    if let Some(v) = rec.open_llm { m.scores.open_llm = Some(if m.is_cloud { v } else { m.scores.open_llm.map_or(v, |o| o.max(v)) }); }
    if let Some(v) = rec.coding { m.scores.coding = Some(m.scores.coding.map_or(v, |o| o.max(v))); }
    if let Some(v) = rec.agentic { m.scores.agentic = Some(m.scores.agentic.map_or(v, |o| o.max(v))); }
    if let Some(v) = rec.mmlu_pro { m.scores.mmlu_pro = Some(m.scores.mmlu_pro.map_or(v, |o| o.max(v))); }
    if let Some(v) = rec.gpqa { m.scores.gpqa = Some(m.scores.gpqa.map_or(v, |o| o.max(v))); }
    if let Some(v) = rec.math_lvl5 { m.scores.math_lvl5 = Some(m.scores.math_lvl5.map_or(v, |o| o.max(v))); }
    if let Some(v) = rec.ifeval { m.scores.ifeval = Some(m.scores.ifeval.map_or(v, |o| o.max(v))); }
    if let Some(v) = rec.real_world { m.scores.real_world = Some(m.scores.real_world.map_or(v, |o| o.max(v))); }
}

pub fn refresh_post_merge_specialties(unified: &mut [ModelBenchmark]) {
    for m in unified.iter_mut() {
        if matches!(m.modality, ModelModality::Text | ModelModality::Multimodal)
            && !matches!(
                m.specialty,
                DomainSpecialty::DocumentOcr | DomainSpecialty::WebSearch | DomainSpecialty::GenomicsBio | DomainSpecialty::MedicalHealth
                | DomainSpecialty::ChemistryMaterials | DomainSpecialty::PhysicsEngineering | DomainSpecialty::RoboticsVla
                | DomainSpecialty::SpeechAsr | DomainSpecialty::VoiceSpeech | DomainSpecialty::SongVocals | DomainSpecialty::MusicCreation
                | DomainSpecialty::VisionCreative | DomainSpecialty::VideoGeneration | DomainSpecialty::WorldModel3D
            )
        {
            m.specialty = DomainSpecialty::detect_with_context(&m.id, &m.name, None, &[], "", Some(&m.scores), m.modality);
        }
    }
}

fn apply_hf_lb(m: &mut ModelBenchmark, rec: &HfLbModelRecord) {
    if let Some(v) = rec.coding { m.scores.coding = Some(m.scores.coding.map_or(v, |o| o.max(v))); }
    if let Some(v) = rec.agentic { m.scores.agentic = Some(m.scores.agentic.map_or(v, |o| o.max(v))); }
    if let Some(v) = rec.mmlu_pro { m.scores.mmlu_pro = Some(m.scores.mmlu_pro.map_or(v, |o| o.max(v))); }
    if let Some(v) = rec.gpqa { m.scores.gpqa = Some(m.scores.gpqa.map_or(v, |o| o.max(v))); }
    if let Some(v) = rec.math_lvl5 { m.scores.math_lvl5 = Some(m.scores.math_lvl5.map_or(v, |o| o.max(v))); }
    if let Some(v) = rec.ifeval { m.scores.ifeval = Some(m.scores.ifeval.map_or(v, |o| o.max(v))); }
}
