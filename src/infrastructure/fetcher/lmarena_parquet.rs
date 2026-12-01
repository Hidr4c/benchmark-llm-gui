use parquet::file::reader::{FileReader, SerializedFileReader};
use parquet::record::Field;

/// Unified row parsed from any `lmarena-ai/leaderboard-dataset` official Apache Parquet split.
#[derive(Debug, Clone, Default)]
pub struct ArenaRow {
    pub model_name: Option<String>,
    pub organization: Option<String>,
    pub license: Option<String>,
    pub rating: Option<f64>,
    pub index_score: Option<f64>,
    pub score: Option<f64>,
    pub vote_count: Option<f64>,
    pub session_count: Option<f64>,
    pub category: Option<String>,
    pub leaderboard_publish_date: Option<String>,
    pub cost_per_task_p50: Option<f64>,
    pub output_tokens_per_task_p50: Option<f64>,
}

const ARENA_CDN_BASE: &str = "https://huggingface.co/datasets/lmarena-ai/leaderboard-dataset/resolve/main";

/// Downloads and decodes an entire official Arena.ai Parquet config (`latest-00000-of-00001.parquet`)
/// directly from Hugging Face CDN with zero pagination truncation and zero API rate limits.
pub async fn fetch_arena_parquet_config(client: reqwest::Client, config: &'static str) -> Vec<ArenaRow> {
    let url = format!("{ARENA_CDN_BASE}/{config}/latest-00000-of-00001.parquet");
    let Ok(resp) = client.get(&url).timeout(std::time::Duration::from_secs(18)).send().await else {
        return Vec::new();
    };
    // Bail immediately on HTTP 429 or any non-success status (zero retry spam)
    if !resp.status().is_success() {
        return Vec::new();
    }
    let Ok(raw) = resp.bytes().await else {
        return Vec::new();
    };
    parse_arena_parquet_bytes(raw)
}

pub fn parse_arena_parquet_bytes(data: bytes::Bytes) -> Vec<ArenaRow> {
    let Ok(reader) = SerializedFileReader::new(data) else {
        return Vec::new();
    };
    let Ok(iter) = reader.get_row_iter(None) else {
        return Vec::new();
    };
    let mut rows = Vec::new();
    for row_res in iter {
        let Ok(rec) = row_res else { continue; };
        let mut r = ArenaRow::default();
        for (name, field) in rec.get_column_iter() {
            match name.as_str() {
                "model_name" => r.model_name = field_as_str(field),
                "organization" => r.organization = field_as_str(field),
                "license" => r.license = field_as_str(field),
                "rating" => r.rating = field_as_f64(field),
                "index_score" => r.index_score = field_as_f64(field),
                "score" => r.score = field_as_f64(field),
                "vote_count" | "observation_count" => {
                    if r.vote_count.is_none() { r.vote_count = field_as_f64(field); }
                }
                "session_count" => r.session_count = field_as_f64(field),
                "category" => r.category = field_as_str(field),
                "leaderboard_publish_date" => r.leaderboard_publish_date = field_as_str(field),
                "cost_per_task_p50" => r.cost_per_task_p50 = field_as_f64(field),
                "output_tokens_per_task_p50" => r.output_tokens_per_task_p50 = field_as_f64(field),
                _ => {}
            }
        }
        if r.model_name.as_deref().is_some_and(|s| !s.trim().is_empty()) {
            rows.push(r);
        }
    }
    rows
}

fn field_as_str(f: &Field) -> Option<String> {
    match f {
        Field::Str(s) => Some(s.clone()),
        Field::Bytes(b) => std::str::from_utf8(b.data()).ok().map(ToString::to_string),
        _ => None,
    }
}

fn field_as_f64(f: &Field) -> Option<f64> {
    let val = match *f {
        Field::Double(v) => v,
        Field::Float(v) => v as f64,
        Field::Long(v) => v as f64,
        Field::Int(v) => v as f64,
        Field::ULong(v) => v as f64,
        Field::UInt(v) => v as f64,
        _ => return None,
    };
    val.is_finite().then_some(val)
}

/// Declarative slice descriptor mapping an official Arena.ai Parquet config + category into a leaderboard.
pub struct ArenaSliceSpec {
    pub config: &'static str,
    pub sub_category: &'static str,
    pub source_id: &'static str,
    pub title: &'static str,
    pub cat: &'static str,
    pub metric: &'static str,
    pub enrich_kind: &'static str,
    pub floor: f64,
    pub ceil: f64,
}

pub const ARENA_CONFIGS: [&str; 15] = [
    "text", "text_style_control", "text_factuality",
    "search", "search_factuality",
    "vision", "document", "webdev",
    "agent", "agent_capability",
    "text_to_image", "image_edit",
    "text_to_video", "image_to_video", "video_edit",
];

pub const ARENA_SLICES: [ArenaSliceSpec; 28] = [
    // Text & Multilingual / Domain Arenas (all >400 ranks from single Parquet download)
    ArenaSliceSpec { config: "text", sub_category: "overall", source_id: "lmarena_text", title: "Arena.ai — Text Overall (420+ LLMs)", cat: "General (LLM)", metric: "Arena ELO", enrich_kind: "text", floor: 50.0, ceil: 94.0 },
    ArenaSliceSpec { config: "text_style_control", sub_category: "overall", source_id: "lmarena_text_style_control", title: "Arena.ai — Text (Style Control ELO)", cat: "General (LLM)", metric: "ELO (Style Ctrl)", enrich_kind: "", floor: 50.0, ceil: 94.0 },
    ArenaSliceSpec { config: "text_factuality", sub_category: "overall", source_id: "lmarena_text_factuality", title: "Arena.ai — Text Factuality (Anti-Hallucination)", cat: "General (LLM)", metric: "Factuality ELO", enrich_kind: "", floor: 50.0, ceil: 93.0 },
    ArenaSliceSpec { config: "text", sub_category: "coding", source_id: "lmarena_text_coding", title: "Arena.ai — Coding (420+ Models)", cat: "Coding", metric: "Arena ELO", enrich_kind: "webdev", floor: 50.0, ceil: 93.0 },
    ArenaSliceSpec { config: "text", sub_category: "math", source_id: "lmarena_text_math", title: "Arena.ai — Math Reasoning", cat: "Academic", metric: "Arena ELO", enrich_kind: "math", floor: 48.0, ceil: 93.0 },
    ArenaSliceSpec { config: "text", sub_category: "hard_prompts", source_id: "lmarena_text_hard", title: "Arena.ai — Hard Prompts", cat: "General (LLM)", metric: "Arena ELO", enrich_kind: "", floor: 50.0, ceil: 93.5 },
    ArenaSliceSpec { config: "text", sub_category: "creative_writing", source_id: "lmarena_text_creative", title: "Arena.ai — Creative Writing", cat: "General (LLM)", metric: "Arena ELO", enrich_kind: "", floor: 48.0, ceil: 92.0 },
    ArenaSliceSpec { config: "text", sub_category: "french", source_id: "lmarena_text_french", title: "Arena.ai — Français (300+ Models)", cat: "General (LLM)", metric: "Arena ELO FR", enrich_kind: "", floor: 48.0, ceil: 92.5 },
    ArenaSliceSpec { config: "text", sub_category: "expert", source_id: "lmarena_text_expert", title: "Arena.ai — Expert Evaluators", cat: "Academic", metric: "Arena ELO", enrich_kind: "", floor: 50.0, ceil: 93.5 },
    ArenaSliceSpec { config: "text", sub_category: "industry_medicine_and_healthcare", source_id: "lmarena_ind_medical", title: "Arena.ai — Médecine & Santé (Humains)", cat: "Médecine & Santé", metric: "Arena ELO", enrich_kind: "", floor: 48.0, ceil: 92.0 },
    ArenaSliceSpec { config: "text", sub_category: "industry_life_and_physical_and_social_science", source_id: "lmarena_ind_science", title: "Arena.ai — Sciences Physiques & Vie", cat: "Physique & Ingénierie", metric: "Arena ELO", enrich_kind: "", floor: 48.0, ceil: 92.0 },
    ArenaSliceSpec { config: "text", sub_category: "industry_legal_and_government", source_id: "lmarena_ind_legal", title: "Arena.ai — Droit & Gouvernance", cat: "Academic", metric: "Arena ELO", enrich_kind: "", floor: 48.0, ceil: 92.0 },
    // Web Search & Grounding Arena
    ArenaSliceSpec { config: "search", sub_category: "overall", source_id: "lmarena_search", title: "Arena.ai — Search Arena (Recherche Web)", cat: "Recherche Web", metric: "Search ELO", enrich_kind: "search", floor: 50.0, ceil: 93.0 },
    ArenaSliceSpec { config: "search_factuality", sub_category: "overall", source_id: "lmarena_search_fact", title: "Arena.ai — Search Factuality (Sources)", cat: "Recherche Web", metric: "Factuality ELO", enrich_kind: "search", floor: 50.0, ceil: 93.0 },
    // WebDev & Agents
    ArenaSliceSpec { config: "webdev", sub_category: "overall", source_id: "lmarena_webdev", title: "Arena.ai — WebDev Arena (Apps & Code)", cat: "Coding", metric: "Arena ELO", enrich_kind: "webdev", floor: 48.0, ceil: 92.5 },
    ArenaSliceSpec { config: "webdev", sub_category: "image_to_webdev", source_id: "lmarena_img_webdev", title: "Arena.ai — Image-to-WebDev (UI -> Code)", cat: "Coding", metric: "Arena ELO", enrich_kind: "", floor: 48.0, ceil: 91.5 },
    ArenaSliceSpec { config: "agent", sub_category: "overall", source_id: "lmarena_agent_main", title: "Arena.ai — Agent Arena (Outcome & $/Task)", cat: "Agents", metric: "Success (%)", enrich_kind: "agentic", floor: 45.0, ceil: 92.0 },
    ArenaSliceSpec { config: "agent_capability", sub_category: "overall", source_id: "lmarena_agent", title: "Arena.ai — Agent Capability Index", cat: "Agents", metric: "Index Score", enrich_kind: "agentic", floor: 48.0, ceil: 91.0 },
    // Vision QA & Document OCR
    ArenaSliceSpec { config: "vision", sub_category: "overall", source_id: "lmarena_vision", title: "Arena.ai — Vision QA (Analyse Image -> Texte)", cat: "Vision VLM (Entrée)", metric: "Arena ELO", enrich_kind: "vision", floor: 52.0, ceil: 93.0 },
    ArenaSliceSpec { config: "vision", sub_category: "ocr", source_id: "lmarena_vision_ocr", title: "Arena.ai — Vision OCR (Lecture Texte)", cat: "OCR & Docs (Entrée)", metric: "Arena ELO", enrich_kind: "", floor: 48.0, ceil: 92.0 },
    ArenaSliceSpec { config: "vision", sub_category: "diagram", source_id: "lmarena_vision_diagram", title: "Arena.ai — Diagrammes & Schémas", cat: "Vision VLM (Entrée)", metric: "Arena ELO", enrich_kind: "", floor: 48.0, ceil: 91.5 },
    ArenaSliceSpec { config: "document", sub_category: "overall", source_id: "lmarena_document", title: "Arena.ai — Document & Long-Context", cat: "General (LLM)", metric: "Arena ELO", enrich_kind: "", floor: 50.0, ceil: 91.0 },
    // Image Generation, Editing & Video Generation
    ArenaSliceSpec { config: "text_to_image", sub_category: "overall", source_id: "lmarena_t2i", title: "Arena.ai — Text-to-Image (Génération)", cat: "Image (Génération)", metric: "Arena ELO", enrich_kind: "image", floor: 48.0, ceil: 92.0 },
    ArenaSliceSpec { config: "text_to_image", sub_category: "photorealistic", source_id: "lmarena_t2i_photo", title: "Arena.ai — T2I Photoréalisme", cat: "Image (Génération)", metric: "Arena ELO", enrich_kind: "", floor: 48.0, ceil: 91.5 },
    ArenaSliceSpec { config: "text_to_image", sub_category: "3d_modeling", source_id: "lmarena_t2i_3d", title: "Arena.ai — T2I Rendu 3D & Objets", cat: "Image (Génération)", metric: "Arena ELO", enrich_kind: "", floor: 48.0, ceil: 91.0 },
    ArenaSliceSpec { config: "text_to_image", sub_category: "text_rendering", source_id: "lmarena_t2i_text", title: "Arena.ai — T2I Typographie & Texte", cat: "Image (Génération)", metric: "Arena ELO", enrich_kind: "", floor: 48.0, ceil: 91.0 },
    ArenaSliceSpec { config: "image_edit", sub_category: "overall", source_id: "lmarena_img_edit", title: "Arena.ai — Image Edit (Retouche)", cat: "Image (Génération)", metric: "Arena ELO", enrich_kind: "image", floor: 48.0, ceil: 91.5 },
    ArenaSliceSpec { config: "text_to_video", sub_category: "overall", source_id: "lmarena_t2v", title: "Arena.ai — Text-to-Video (Génération)", cat: "Vidéo (Génération)", metric: "Arena ELO", enrich_kind: "video", floor: 48.0, ceil: 91.5 },
];

pub const ARENA_EXTRA_SLICES: [ArenaSliceSpec; 3] = [
    ArenaSliceSpec { config: "image_edit", sub_category: "multi_image_edit", source_id: "lmarena_img_multi", title: "Arena.ai — Multi-Image Edit", cat: "Image (Génération)", metric: "Arena ELO", enrich_kind: "", floor: 48.0, ceil: 90.5 },
    ArenaSliceSpec { config: "image_to_video", sub_category: "overall", source_id: "lmarena_i2v", title: "Arena.ai — Image-to-Video (Animation)", cat: "Vidéo (Génération)", metric: "Arena ELO", enrich_kind: "video", floor: 48.0, ceil: 91.5 },
    ArenaSliceSpec { config: "video_edit", sub_category: "overall", source_id: "lmarena_vid_edit", title: "Arena.ai — Video Edit (Édition)", cat: "Vidéo (Génération)", metric: "Arena ELO", enrich_kind: "video", floor: 48.0, ceil: 89.5 },
];
