use benchmark_llm_gui::domain::modality::ModelModality;
use benchmark_llm_gui::domain::model::{BenchmarkScores, ModelBenchmark};
use benchmark_llm_gui::infrastructure::fetcher::helpers::parse_model_identity;

#[test]
fn test_root_model_name_never_erases_media_or_unsized_models() {
    let cases = [
        ("lmarena/inkling2small", "Inkling 2 Small", "Thinky", ModelModality::VideoGen, None, "Inkling 2 Small"),
        ("ResembleAI/chatterbox", "chatterbox", "Chatterbox", ModelModality::AudioSpeech, None, "chatterbox"),
        ("unsloth/GLM-5.3-Flash-GGUF", "GLM-5.3-Flash", "GLM", ModelModality::Text, None, "GLM-5.3-Flash"),
        ("lmarena/mimov26pro", "MiMo-V2.6-Pro", "Xiaomi", ModelModality::Text, None, "MiMo-V2.6-Pro"),
        ("comfy-org/trellis2", "TRELLIS.2 (ComfyUI)", "Microsoft", ModelModality::ThreeDGen, None, "TRELLIS.2"),
        ("comfy-org/flux2dev", "FLUX.2 Dev (ComfyUI)", "Black Forest Labs", ModelModality::ImageGen, Some(12.0), "FLUX.2 Dev"),
    ];

    for (id, name, fam, modality, param_b, expected) in cases {
        let m = ModelBenchmark {
            id: id.into(),
            name: name.into(),
            family: fam.into(),
            param_count_b: param_b,
            modality,
            ..Default::default()
        };
        let root = m.root_model_name();
        assert_eq!(root, expected);
        assert!(!root.ends_with(" Model"), "Must never erase model identity into generic '{root}'");
    }
}

#[test]
fn test_parse_model_identity_recognizes_modern_families() {
    assert_eq!(parse_model_identity("unsloth/GLM-5.3-Flash-GGUF").1, "GLM");
    assert_eq!(parse_model_identity("xiaomi/MiMo-V2.6-Pro-GGUF").1, "MiMo");
    assert_eq!(parse_model_identity("moonshotai/Kimi-K2.5-Instruct").1, "Kimi");
    assert_eq!(parse_model_identity("MiniMax/MiniMax-H3-GGUF").1, "MiniMax");
    assert_eq!(parse_model_identity("tiel/Tiel-Coder-35B-A3B-GGUF").1, "Tiel");
    assert_eq!(parse_model_identity("ResembleAI/chatterbox").1, "Chatterbox");
}

#[test]
fn test_non_llm_media_scores_stay_clean_without_fake_llm_metrics() {
    let media_model = ModelBenchmark {
        id: "comfy-org/wan22".into(),
        name: "Wan 2.2 14B".into(),
        family: "Alibaba Wan".into(),
        modality: ModelModality::VideoGen,
        scores: BenchmarkScores { open_llm: Some(68.0), ..Default::default() },
        ..Default::default()
    };
    assert!(media_model.scores.coding.is_none());
    assert!(media_model.scores.agentic.is_none());
    assert!(media_model.scores.mmlu_pro.is_none());
    assert!(media_model.scores.real_world.is_none());
}

#[test]
fn test_modality_column_filtering_sorting_and_legacy_sanitize() {
    use benchmark_llm_gui::domain::model::{SortField, SortOrder};
    use benchmark_llm_gui::domain::table_preferences::{ColumnFilter, FilterOperator, TableColumnId, TablePreferences};
    use benchmark_llm_gui::presentation::filtering::{FilterService, FilterState};

    let mut prefs = TablePreferences::default();
    assert!(prefs.is_visible(TableColumnId::Modality));
    prefs.column_order.retain(|c| *c != TableColumnId::Modality);
    prefs.sanitize();
    let model_idx = prefs.column_order.iter().position(|c| *c == TableColumnId::Model).unwrap();
    assert_eq!(prefs.column_order[model_idx + 1], TableColumnId::Modality);

    let text_m = ModelBenchmark { id: "a".into(), name: "TextM".into(), modality: ModelModality::Text, scores: BenchmarkScores { open_llm: Some(70.0), ..Default::default() }, ..Default::default() };
    let video_m = ModelBenchmark { id: "b".into(), name: "VideoM".into(), modality: ModelModality::VideoGen, scores: BenchmarkScores { open_llm: Some(72.0), ..Default::default() }, ..Default::default() };

    prefs.column_filters.insert(TableColumnId::Modality, ColumnFilter::new(FilterOperator::Contains, "VIDEO"));
    assert!(prefs.matches_model(&video_m, "#1"));
    assert!(!prefs.matches_model(&text_m, "#2"));

    let mut filters = FilterState::default();
    filters.sort_field = SortField::Modality;
    filters.sort_order = SortOrder::Ascending;
    let sorted = FilterService::compute_filtered_indices(&[video_m, text_m], &filters);
    assert_eq!(sorted, vec![1, 0]); // "TEXT" < "VIDEO" ascending
}

#[test]
fn test_zero_hardcode_dynamic_family_detection_and_filter_extraction() {
    use benchmark_llm_gui::infrastructure::fetcher::helpers::{estimate_scores, extract_dynamic_family, extract_release_year, generate_ollama_tag};
    use benchmark_llm_gui::presentation::filtering::{FilterService, FilterState};

    assert_eq!(parse_model_identity("FutureLab/HyperNova-4.2-14B-Instruct-GGUF").1, "HyperNova");
    assert_eq!(parse_model_identity("acme/synthvox-2.1").1, "Synthvox");
    assert_eq!(parse_model_identity("huihui-ai/Huihui-Aether-12B-GGUF").1, "Aether");
    assert_eq!(parse_model_identity("bartowski/gguf-Q8_0-SmolLM2-135M").1, "SmolLM");
    assert_eq!(parse_model_identity("peculiar-ragdoll/Cyber-Tiel-Coder-35B-A3B-GGUF-MTP").1, "Tiel");
    assert_eq!(parse_model_identity("bottlecapai/ThinkingCap-Qwen3.8-27B-GGUF").1, "Qwen");
    assert_eq!(parse_model_identity("aion-labs/aion-rp-llama-3.1-8b").1, "Aion");
    assert_eq!(extract_dynamic_family("", "Muse-Glimmer-30B"), "Muse");
    assert_eq!(extract_dynamic_family("", "Z-Image-Turbo"), "Z-Image");
    assert_eq!(extract_dynamic_family("", "F5-TTS 1.0"), "F5-TTS");

    let est = estimate_scores("Spam-Coder-Opus5.5-27B", Some(27.0));
    assert!(est.coding.is_none() && est.agentic.is_none(), "Heuristic fallback must never fabricate coding/agentic scores");

    assert_eq!(extract_release_year("org/Nova-2603-7B", "Nova 2603", Some("2025-11-01")), Some(2026));
    assert_eq!(extract_release_year("org/OldModel-7B", "OldModel", Some("2023-06-15")), Some(2023));
    assert_eq!(generate_ollama_tag("HyperNova", Some(14.0)), Some("hypernova:14b".to_string()));
    assert_eq!(generate_ollama_tag("Other", Some(7.0)), None);

    let m1 = ModelBenchmark { id: "a".into(), name: "FLUX.2 Dev".into(), family: "FLUX".into(), scores: BenchmarkScores { open_llm: Some(70.0), ..Default::default() }, ..Default::default() };
    let m2 = ModelBenchmark { id: "b".into(), name: "Flux.1 Inpaint".into(), family: "Flux".into(), scores: BenchmarkScores { open_llm: Some(68.0), ..Default::default() }, ..Default::default() };
    let m3 = ModelBenchmark { id: "c".into(), name: "HyperNova 4.2 14B".into(), family: "HyperNova".into(), param_count_b: Some(14.0), modality: ModelModality::Text, scores: BenchmarkScores { open_llm: Some(75.0), ..Default::default() }, ..Default::default() };
    let m4 = ModelBenchmark { id: "d".into(), name: "MiscModel".into(), family: "Other".into(), ..Default::default() };

    assert_eq!(m3.root_model_name(), "HyperNova 4.2 14B");

    let catalog = vec![m1, m2, m3, m4];
    let fams = FilterService::extract_unique_families(&catalog);
    assert_eq!(fams, vec!["FLUX", "HyperNova", "Other"]);

    let mut filters = FilterState::default();
    filters.selected_family = "flux".to_string();
    let matched = FilterService::compute_filtered_indices(&catalog, &filters);
    assert_eq!(matched.len(), 2);
}

#[test]
fn test_video_image_audio_dedicated_benchmarks_no_open_llm_pollution() {
    use benchmark_llm_gui::domain::model::SourceSelection;
    use benchmark_llm_gui::domain::scoring::ScoreConfidence;
    use benchmark_llm_gui::domain::table_column::TableColumnId;
    use benchmark_llm_gui::domain::traits::IBenchmarkRepository;
    use benchmark_llm_gui::infrastructure::repository::sqlite_repo::SqliteRepository;

    let vid = ModelBenchmark {
        id: "Wan-AI/Wan2.2".into(),
        name: "Wan 2.2".into(),
        family: "Wan".into(),
        modality: ModelModality::VideoGen,
        scores: BenchmarkScores { video_bench: Some(78.5), average: Some(78.5), ..Default::default() },
        ..Default::default()
    };
    let img = ModelBenchmark {
        id: "black-forest-labs/FLUX.2".into(),
        name: "FLUX.2 Dev".into(),
        family: "FLUX".into(),
        modality: ModelModality::ImageGen,
        scores: BenchmarkScores { image_bench: Some(81.0), average: Some(81.0), ..Default::default() },
        ..Default::default()
    };
    let aud = ModelBenchmark {
        id: "Qwen/Qwen3-TTS".into(),
        name: "Qwen3-TTS".into(),
        family: "Qwen".into(),
        modality: ModelModality::AudioSpeech,
        scores: BenchmarkScores { audio_bench: Some(74.2), average: Some(74.2), ..Default::default() },
        ..Default::default()
    };

    assert_eq!(TableColumnId::OpenLlm.extract_value(&vid, "#1"), "-");
    assert_eq!(TableColumnId::VideoBench.extract_value(&vid, "#1"), "78.5");
    assert_eq!(TableColumnId::ImageBench.extract_value(&img, "#2"), "81.0");
    assert_eq!(TableColumnId::AudioBench.extract_value(&aud, "#3"), "74.2");

    let sel = SourceSelection::default();
    let bd = vid.score_breakdown(&sel).expect("Video model must compute score from video_bench");
    assert_eq!(bd.confidence, ScoreConfidence::Medium);
    assert!(bd.formula.contains("Median(78.5)"));

    let mut repo = SqliteRepository::open(":memory:").expect("in-memory db");
    let snap_id = repo.save_snapshot(&[vid, img, aud], "media-bench").expect("save");
    let loaded = repo.load_snapshot_models(snap_id).expect("load");
    assert!(loaded[0].scores.open_llm.is_none());
    assert_eq!(loaded[0].scores.video_bench, Some(78.5));
    assert_eq!(loaded[1].scores.image_bench, Some(81.0));
    assert_eq!(loaded[2].scores.audio_bench, Some(74.2));
}

#[test]
fn test_cloud_confidence_and_modality_size_fallback_coherence() {
    use benchmark_llm_gui::domain::model::SourceSelection;
    use benchmark_llm_gui::domain::scoring::ScoreConfidence;
    use benchmark_llm_gui::infrastructure::fetcher::helpers::estimate_gguf_size_for_modality;

    // 1. Unbenchmarked Cloud endpoint (name prior only in `average`) MUST NOT receive High confidence
    let cloud_unverified = ModelBenchmark {
        id: "minimax/minimax-m3.1-flash".into(),
        name: "MiniMax M3.1 Flash".into(),
        is_cloud: true,
        scores: BenchmarkScores { average: Some(67.0), ..Default::default() },
        ..Default::default()
    };
    let bd_unverified = cloud_unverified.score_breakdown(&SourceSelection::default()).expect("score");
    assert_eq!(bd_unverified.confidence, ScoreConfidence::Low);
    assert!(bd_unverified.final_score < 65.0);

    // 2. LMArena + WebDev verified Cloud model receives Medium (1.0x); 3+ concordant pillars -> High
    let cloud_two_sources = ModelBenchmark {
        id: "anthropic/claude-sonnet".into(),
        name: "Claude Sonnet".into(),
        is_cloud: true,
        scores: BenchmarkScores { open_llm: Some(86.0), coding: Some(85.0), average: Some(86.0), ..Default::default() },
        ..Default::default()
    };
    let bd_two = cloud_two_sources.score_breakdown(&SourceSelection::default()).expect("score");
    assert_eq!(bd_two.confidence, ScoreConfidence::Medium);
    assert!(bd_two.final_score > 80.0);

    let cloud_three_sources = ModelBenchmark {
        id: "anthropic/claude-opus".into(),
        name: "Claude Opus".into(),
        is_cloud: true,
        scores: BenchmarkScores { open_llm: Some(88.0), coding: Some(87.0), real_world: Some(85.0), ..Default::default() },
        ..Default::default()
    };
    let bd_three = cloud_three_sources.score_breakdown(&SourceSelection::default()).expect("score");
    assert_eq!(bd_three.confidence, ScoreConfidence::High);
    assert!(bd_three.final_score > 84.0);

    // 3. Modality-aware weight sizes never drop untagged Video/Image/Flagship models onto fake 3.5GB Pi tier
    assert!(estimate_gguf_size_for_modality(None, "Wan2.1", ModelModality::VideoGen) >= 12.0);
    assert!(estimate_gguf_size_for_modality(None, "Qwen-Image-2.1", ModelModality::ImageGen) >= 8.0);
    assert!(estimate_gguf_size_for_modality(None, "DeepSeek-V4", ModelModality::Text) >= 8.0);
    assert!(estimate_gguf_size_for_modality(None, "Acme-Nano", ModelModality::Text) <= 3.0);
}

#[test]
#[ignore = "Live network model sync coherence smoke test"]
fn test_live_model_sync_coherence_smoke() {
    use benchmark_llm_gui::domain::traits::IModelFetcher;
    use benchmark_llm_gui::infrastructure::fetcher::unifier::LiveModelFetcher;

    let rt = tokio::runtime::Runtime::new().unwrap();
    let fetcher = LiveModelFetcher::default();
    let models = rt.block_on(fetcher.fetch_and_unify()).expect("LiveModelFetcher fetch_and_unify failed");
    println!("LIVE unified models: {}", models.len());
    assert!(models.len() >= 500);

    let default_35 = models.iter().filter(|m| !m.is_cloud && (m.size_gb - 3.5).abs() < 0.05).count();
    println!("Local fallback 3.5GB count: {}", default_35);
    assert!(default_35 < 20, "Too many untagged 3.5GB fallbacks remaining: {default_35}");

    if let Some(flash_next) = models.iter().find(|m| m.name.contains("Qwen3.8-Flash-Next")) {
        println!("Qwen3.8-Flash-Next size_gb={:.1} param_b={:?}", flash_next.size_gb, flash_next.param_count_b);
        assert!(flash_next.size_gb > 50.0, "180B MoE must not fall back to tiny edge size");
    }

    if let Some(mm) = models.iter().find(|m| m.id == "minimax/minimax-m3.1-flash") {
        println!("minimax/minimax-m3.1-flash score={:?} open_llm={:?} coding={:?}", mm.intelligence(), mm.scores.open_llm, mm.scores.coding);
        assert!(mm.intelligence().unwrap_or(0.0) < 85.0, "MiniMax Flash must not receive substring flagship inflation");
    }
}

#[test]
fn test_modality_separation_and_false_positive_guards() {
    use benchmark_llm_gui::domain::specialty::DomainSpecialty;
    use benchmark_llm_gui::infrastructure::fetcher::helpers::normalize_arena_key;
    use benchmark_llm_gui::infrastructure::fetcher::unifier_external::{safe_fuzzy_find, version_digits_match};
    use std::collections::HashMap;

    // 1. "inkling" must never match video keyword "kling"
    let inkling_mod = ModelModality::detect("thinkingmachines/Inkling-2-Small", "Inkling 2 Small", None, &[]);
    assert_eq!(inkling_mod, ModelModality::Text);
    assert_eq!(ModelModality::detect("kuaishou/kling-video-v2", "Kling Video v2", None, &[]), ModelModality::VideoGen);

    // 2. Video models with "(Audio)" stay strictly in VideoGeneration
    let veo_mod = ModelModality::detect("lmarena/veo31audio1080p", "Veo 3.1 (Audio, 1080p)", None, &[]);
    assert_eq!(veo_mod, ModelModality::VideoGen);
    assert_eq!(
        DomainSpecialty::detect_with_context("lmarena/veo31audio1080p", "Veo 3.1 (Audio, 1080p)", None, &[], "", None, veo_mod),
        DomainSpecialty::VideoGeneration
    );

    // 3. Music Generation strictly separated from Voice & Speech
    let music_mod = ModelModality::detect("Serveurperso/ACE-Step-1.5-GGUF", "ACE-Step 1.5", Some("text-to-audio"), &["text-to-music".into()]);
    let lyria_mod = ModelModality::detect("google/lyria-3-pro-preview", "Lyria 3 Pro Preview", None, &[]);
    let voice_mod = ModelModality::detect("ResembleAI/chatterbox", "chatterbox", Some("text-to-speech"), &[]);
    assert_eq!(music_mod, ModelModality::MusicGen);
    assert_eq!(lyria_mod, ModelModality::MusicGen);
    assert_eq!(voice_mod, ModelModality::AudioSpeech);
    assert_eq!(
        DomainSpecialty::detect_with_context("google/lyria-3-pro-preview", "Lyria 3 Pro", None, &[], "", None, lyria_mod),
        DomainSpecialty::SongVocals
    );
    assert_eq!(
        DomainSpecialty::detect_with_context("facebook/musicgen-medium", "MusicGen Medium", Some("text-to-audio"), &[], "", None, ModelModality::MusicGen),
        DomainSpecialty::MusicCreation
    );

    // 4. DNA / Genomics strict guards: zero false positives on "Medium" or high GPQA, real DNA/Bio matches
    let mistral_med = ModelBenchmark {
        id: "mistralai/mistral-medium-3-5".into(),
        name: "Mistral Medium 3.5".into(),
        scores: BenchmarkScores { gpqa: Some(72.0), ..Default::default() },
        ..Default::default()
    };
    assert!(!DomainSpecialty::GenomicsBio.matches_model(&mistral_med));
    let evo2_spec = DomainSpecialty::detect("arcinstitute/evo2_40b", "evo2 40b", None, &["genomics".into()], "DNA foundation model");
    assert_eq!(evo2_spec, DomainSpecialty::GenomicsBio);

    // 5. Generic version-safe matching across arenas
    assert!(!version_digits_match("qwen38", "qwen35"));
    assert!(!version_digits_match("opus55", "opus5"));
    let mut map = HashMap::new();
    map.insert(normalize_arena_key("Gemini 4 Carbon (High)"), 92.5_f32);
    assert_eq!(safe_fuzzy_find(&map, "Gemini 4 Carbon", "google/gemini-4-carbon"), Some(&92.5_f32));
}
