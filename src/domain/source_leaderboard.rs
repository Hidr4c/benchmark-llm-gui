use serde::{Deserialize, Serialize};
use crate::domain::modality::ModelModality;
use crate::domain::model::ModelBenchmark;
use crate::domain::specialty::DomainSpecialty;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SourceLeaderboardEntry {
    pub rank: usize,
    pub model_name: String,
    pub model_id: Option<String>,
    pub provider_or_org: Option<String>,
    pub raw_score: f32,
    pub normalized_score: f32,
    pub unit_label: String,
    pub detail_note: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SourceLeaderboard {
    pub source_id: String,
    pub source_name: String,
    pub category: String,
    pub metric_name: String,
    pub source_url: String,
    pub lower_is_better: bool,
    #[serde(default)]
    pub summary_fr: String,
    #[serde(default)]
    pub summary_en: String,
    #[serde(default)]
    pub is_core: bool,
    pub entries: Vec<SourceLeaderboardEntry>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct SourceLeaderboardsData {
    #[serde(default)]
    pub leaderboards: Vec<SourceLeaderboard>,
}

/// Derives clear human-readable metadata and core-reference tier dynamically for any source leaderboard.
pub fn annotate_board_metadata(source_id: &str, category: &str) -> (&'static str, &'static str, bool) {
    let core = matches!(
        source_id,
        "lmarena_text" | "aiiq_composite-iq" | "bigcodebench" | "evalplus" | "aiiq_livecodebench"
        | "hf_SWE-bench_SWE-bench_Verified" | "hf_harborframework_terminal-bench-2.1" | "lmarena_vision"
        | "hf_MME-Benchmarks_Video-MME-v2" | "hf_PaddlePaddle_Real5-OmniDocBench" | "lmarena_t2i"
        | "lmarena_t2v" | "vbench_2_official" | "vbench_1_official" | "music_arena_full"
        | "tts_arena" | "open_asr_space" | "pg_dms_subs" | "chembench_2_0" | "bridge_medical_zeroshot"
        | "hf_google_physical-engineerings-last-exam" | "aiiq_critpt" | "lmarena_search"
        | "lmarena_text_coding" | "lmarena_text_style_control" | "lmarena_text_factuality" | "lmarena_agent_main"
    );
    let (fr, en) = match category {
        "General (LLM)" | "General" => ("Conversation, logique générale, style-control et factualité LLM", "General chat, reasoning, style-control & LLM factuality"),
        "Recherche Web" => ("Modèles connectés au Web pour recherche en direct et sources (Arena Search)", "Live Web search & grounded retrieval (Arena Search)"),
        "Coding" => ("Génération, édition et correction de code logiciel (SWE-bench, Arena Coding & WebDev)", "Software engineering, code synthesis & patching"),
        "Agents" => ("Autonomie agentique, terminal CLI, coût/tâche et appels d'outils (Arena Agent, Terminal-Bench)", "Autonomous terminal/tool-calling agent reliability & task cost"),
        "Vision VLM (Entrée)" | "Vision (VLM)" => ("Analyse d'images, diagrammes et vidéos -> réponses texte (Vision QA)", "VLM comprehension consuming images/video -> text output"),
        "OCR & Docs (Entrée)" => ("Lecture PDF, tableaux et reconnaissance de texte (OCR)", "OCR, document layout & table extraction"),
        "Image (Génération)" | "Image" => ("Création et retouche d'images (Text-to-Image / I2I)", "Image synthesis & editing (T2I / I2I output)"),
        "Vidéo (Génération)" | "Video" => ("Génération et animation vidéo (Text-to-Video / I2V)", "Video synthesis & animation (T2V / I2V output)"),
        "Chant & Chansons" => ("Chant & Chansons avec paroles et voix chantée (Music Arena Song)", "Full vocal song & singing generation"),
        "Musique Instrumentale" | "Music" => ("Musique instrumentale, bandes-son et composition audio pure", "Instrumental music & audio generation"),
        "Voix (TTS Sortie)" => ("Parole & clonage vocal réaliste (Text-to-Speech)", "Text-to-Speech voice synthesis"),
        "Audio (ASR Écoute)" | "Speech & Audio" => ("Transcription parole -> texte (Reconnaissance vocale ASR)", "Automatic speech recognition & transcription (ASR)"),
        "Bio / DNA" => ("Séquences biologiques, ADN et mutations protéiques (ProteinGym)", "Biological sequences, DNA & protein fitness"),
        "Médecine & Santé" => ("Médecine clinique, diagnostic et bio-santé (BRIDGE-Medical)", "Clinical medicine, medical QA & health diagnostics"),
        "Chimie & Matériaux" => ("Chimie organique/inorganique, molécules et matériaux (ChemBench)", "Chemistry & materials science evaluation (ChemBench)"),
        "Physique & Ingénierie" => ("Physique, génie électrique/mécanique et calcul scientifique (PLE / CritPt)", "Physics, electrical/mechanical engineering & science"),
        "Academic" => ("Raisonnement scientifique, mathématiques, droit et examens avancés", "Scientific reasoning, advanced math, law & exams"),
        _ => ("Évaluation spécialisée / tâches économie réelle ou embeddings", "Specialized evaluation / economic or retrieval benchmark"),
    };
    (fr, en, core)
}

pub fn build_source_leaderboard(
    source_id: &str,
    source_name: &str,
    category: &str,
    metric_name: &str,
    source_url: &str,
    lower_is_better: bool,
    mut entries: Vec<SourceLeaderboardEntry>,
) -> SourceLeaderboard {
    entries.sort_by(|a, b| {
        if lower_is_better { a.raw_score.total_cmp(&b.raw_score) } else { b.raw_score.total_cmp(&a.raw_score) }
            .then_with(|| a.model_name.to_lowercase().cmp(&b.model_name.to_lowercase()))
    });
    for (idx, e) in entries.iter_mut().enumerate() { e.rank = idx + 1; }
    let (summary_fr, summary_en, is_core) = annotate_board_metadata(source_id, category);
    SourceLeaderboard {
        source_id: source_id.to_string(),
        source_name: source_name.to_string(),
        category: category.to_string(),
        metric_name: metric_name.to_string(),
        source_url: source_url.to_string(),
        lower_is_better,
        summary_fr: summary_fr.to_string(),
        summary_en: summary_en.to_string(),
        is_core,
        entries,
    }
}

/// Maps any catalog `BenchmarkSourceInfo` name/url dynamically to its closest fetched leaderboard index.
pub fn find_matching_leaderboard_idx(boards: &[SourceLeaderboard], source_name: &str, source_url: &str) -> Option<usize> {
    let url_low = source_url.to_lowercase();
    let name_low = source_name.to_lowercase();
    if let Some(pos) = boards.iter().position(|b| !b.source_url.is_empty() && url_low.contains(&b.source_url.to_lowercase())) {
        return Some(pos);
    }
    let name_tokens: Vec<&str> = name_low
        .split(|c: char| !c.is_alphanumeric())
        .filter(|t| t.len() >= 4 && !matches!(*t, "leaderboard" | "benchmark" | "official" | "models" | "dataset" | "multi"))
        .collect();
    boards.iter().position(|b| {
        let bn = b.source_name.to_lowercase();
        let bid = b.source_id.to_lowercase();
        bn == name_low || name_tokens.iter().any(|t| bn.contains(t) || bid.contains(t))
    })
}

/// Fallback dynamic per-domain / per-pillar leaderboards built from local DB when source snapshot is absent.
pub fn build_fallback_pillar_leaderboards(models: &[ModelBenchmark]) -> Vec<SourceLeaderboard> {
    let specs: [(&str, &str, &str, &str, Box<dyn Fn(&ModelBenchmark) -> Option<f32>>); 16] = [
        ("pillar_open_llm", "Texte & Chat Général", "General (LLM)", "Score (%)", Box::new(|m| DomainSpecialty::General.matches_model(m).then_some(m.scores.open_llm).flatten())),
        ("pillar_coding", "Code & Programmation", "Coding", "Score (%)", Box::new(|m| DomainSpecialty::SoftwareDev.matches_model(m).then_some(m.scores.coding).flatten())),
        ("pillar_agentic", "Agents Autonomes & Outils", "Agents", "Score (%)", Box::new(|m| DomainSpecialty::SoftwareDev.matches_model(m).then_some(m.scores.agentic).flatten())),
        ("pillar_search", "Recherche Web & Sources", "Recherche Web", "Score (%)", Box::new(|m| DomainSpecialty::WebSearch.matches_model(m).then_some(m.scores.real_world.or(m.scores.open_llm)).flatten())),
        ("pillar_vlm", "Analyse d'Images & Vidéos", "Vision VLM (Entrée)", "Score (%)", Box::new(|m| (m.modality == ModelModality::Multimodal && m.specialty == DomainSpecialty::VisionVlm).then_some(m.scores.open_llm.or(m.scores.average)).flatten())),
        ("pillar_ocr", "Lecture PDF & OCR", "OCR & Docs (Entrée)", "OCR (%)", Box::new(|m| (m.specialty == DomainSpecialty::DocumentOcr).then_some(m.scores.average).flatten())),
        ("pillar_image", "Génération & Retouche d'Images", "Image (Génération)", "ImageBench", Box::new(|m| (m.modality == ModelModality::ImageGen).then_some(m.scores.image_bench).flatten())),
        ("pillar_video", "Génération & Montage Vidéo", "Vidéo (Génération)", "VideoBench", Box::new(|m| (m.modality == ModelModality::VideoGen).then_some(m.scores.video_bench).flatten())),
        ("pillar_tts", "Parole & Clonage Vocal (TTS)", "Voix (TTS Sortie)", "AudioBench", Box::new(|m| (m.modality == ModelModality::AudioSpeech && m.specialty != DomainSpecialty::SpeechAsr).then_some(m.scores.audio_bench).flatten())),
        ("pillar_asr", "Transcription Vocale (ASR)", "Audio (ASR Écoute)", "AudioBench", Box::new(|m| (m.specialty == DomainSpecialty::SpeechAsr).then_some(m.scores.audio_bench).flatten())),
        ("pillar_song", "Chant & Chansons (Song)", "Chant & Chansons", "Music Arena", Box::new(|m| (m.specialty == DomainSpecialty::SongVocals).then_some(m.scores.audio_bench).flatten())),
        ("pillar_music", "Musique Instrumentale", "Musique Instrumentale", "Music Arena", Box::new(|m| (m.modality == ModelModality::MusicGen && m.specialty != DomainSpecialty::SongVocals).then_some(m.scores.audio_bench).flatten())),
        ("pillar_bio", "ADN, Protéines & Biologie", "Bio / DNA", "Score (%)", Box::new(|m| (m.specialty == DomainSpecialty::GenomicsBio).then_some(m.scores.average.or(m.scores.gpqa).or(m.scores.open_llm)).flatten())),
        ("pillar_med", "Médecine & Santé Clinique", "Médecine & Santé", "Score (%)", Box::new(|m| (m.specialty == DomainSpecialty::MedicalHealth).then_some(m.scores.average.or(m.scores.open_llm)).flatten())),
        ("pillar_chem", "Chimie & Matériaux", "Chimie & Matériaux", "Score (%)", Box::new(|m| (m.specialty == DomainSpecialty::ChemistryMaterials).then_some(m.scores.average.or(m.scores.gpqa)).flatten())),
        ("pillar_phys", "Physique, Électricité & Ingénierie", "Physique & Ingénierie", "Score (%)", Box::new(|m| (m.specialty == DomainSpecialty::PhysicsEngineering).then_some(m.scores.average.or(m.scores.gpqa)).flatten())),
    ];

    specs.into_iter().filter_map(|(sid, sname, cat, metric, extractor)| {
        let entries: Vec<SourceLeaderboardEntry> = models.iter().filter_map(|m| {
            let sc = extractor(m)?;
            Some(SourceLeaderboardEntry {
                rank: 0, model_name: m.name.clone(), model_id: Some(m.id.clone()),
                provider_or_org: m.provider.clone(), raw_score: sc, normalized_score: sc,
                unit_label: "%".into(), detail_note: Some(m.specialty.badge_text().to_string()),
            })
        }).collect();
        (!entries.is_empty()).then(|| build_source_leaderboard(sid, sname, cat, metric, "", false, entries))
    }).collect()
}
