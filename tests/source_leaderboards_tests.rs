use benchmark_llm_gui::domain::modality::ModelModality;
use benchmark_llm_gui::domain::model::{BenchmarkScores, ModelBenchmark};
use benchmark_llm_gui::domain::source_leaderboard::{
    build_fallback_pillar_leaderboards, build_source_leaderboard, find_matching_leaderboard_idx,
    SourceLeaderboardEntry, SourceLeaderboardsData,
};
use benchmark_llm_gui::domain::specialty::DomainSpecialty;
use benchmark_llm_gui::infrastructure::repository::sqlite_ecosystem_repo::SqliteEcosystemRepository;
use benchmark_llm_gui::presentation::components::sources_view::render_sources_view;
use benchmark_llm_gui::presentation::i18n::Language;
use eframe::egui;

fn sample_entry(name: &str, raw: f32, norm: f32, unit: &str) -> SourceLeaderboardEntry {
    SourceLeaderboardEntry {
        rank: 0,
        model_name: name.to_string(),
        model_id: Some(format!("org/{name}")),
        provider_or_org: Some("Org".to_string()),
        raw_score: raw,
        normalized_score: norm,
        unit_label: unit.to_string(),
        detail_note: Some("verified".to_string()),
    }
}

#[test]
fn test_build_source_leaderboard_respects_higher_and_lower_is_better() {
    let desc_board = build_source_leaderboard(
        "bigcodebench",
        "BigCodeBench",
        "Coding",
        "Pass@1 (%)",
        "https://datasets-server.huggingface.co/rows?dataset=bigcode/bigcodebench-results",
        false,
        vec![
            sample_entry("Model-Mid", 52.0, 52.0, "%"),
            sample_entry("Model-Top", 71.5, 71.5, "%"),
            sample_entry("Model-Low", 38.0, 38.0, "%"),
        ],
    );
    assert_eq!(desc_board.entries[0].rank, 1);
    assert_eq!(desc_board.entries[0].model_name, "Model-Top");
    assert_eq!(desc_board.entries[2].rank, 3);
    assert_eq!(desc_board.entries[2].model_name, "Model-Low");

    let asc_board = build_source_leaderboard(
        "open_asr",
        "Open ASR Leaderboard",
        "Speech",
        "WER (%)",
        "https://huggingface.co/datasets/hf-audio/open-asr-leaderboard",
        true,
        vec![
            sample_entry("Whisper-Large-v3", 6.8, 73.8, "% WER"),
            sample_entry("Canary-Flash", 4.9, 77.2, "% WER"),
        ],
    );
    assert_eq!(asc_board.entries[0].rank, 1);
    assert_eq!(asc_board.entries[0].model_name, "Canary-Flash");
    assert_eq!(asc_board.entries[1].rank, 2);
}

#[test]
fn test_find_matching_leaderboard_idx_and_fallback_pillars() {
    let boards = vec![
        build_source_leaderboard(
            "bigcodebench",
            "BigCodeBench (Complete & Instruct)",
            "Coding",
            "Pass@1 (%)",
            "https://datasets-server.huggingface.co/rows?dataset=bigcode/bigcodebench-results",
            false,
            vec![sample_entry("Coder-A", 65.0, 65.0, "%")],
        ),
        build_source_leaderboard(
            "proteingym_dms_subs",
            "ProteinGym DMS Substitutions",
            "Bio / DNA",
            "Spearman/AUC",
            "https://github.com/OATML-Markslab/ProteinGym",
            false,
            vec![sample_entry("ESM2-650M", 0.49, 78.0, "AUC")],
        ),
    ];

    assert_eq!(
        find_matching_leaderboard_idx(
            &boards,
            "BigCodeBench Leaderboard (Complete & Instruct)",
            "https://datasets-server.huggingface.co/rows?dataset=bigcode/bigcodebench-results",
        ),
        Some(0)
    );
    assert_eq!(
        find_matching_leaderboard_idx(
            &boards,
            "ProteinGym Biological & DNA Mutation Benchmark",
            "https://github.com/OATML-Markslab/ProteinGym",
        ),
        Some(1)
    );

    let models = vec![
        ModelBenchmark {
            id: "org/evo-dna".into(),
            name: "Evo DNA 7B".into(),
            modality: ModelModality::Text,
            specialty: DomainSpecialty::GenomicsBio,
            scores: BenchmarkScores { gpqa: Some(81.0), ..Default::default() },
            ..Default::default()
        },
        ModelBenchmark {
            id: "org/flux-2".into(),
            name: "Flux 2 Pro".into(),
            modality: ModelModality::ImageGen,
            specialty: DomainSpecialty::VisionCreative,
            scores: BenchmarkScores { image_bench: Some(86.0), ..Default::default() },
            ..Default::default()
        },
    ];
    let pillars = build_fallback_pillar_leaderboards(&models);
    assert!(pillars.iter().any(|b| b.category == "Bio / DNA" && b.entries[0].model_name == "Evo DNA 7B"));
    assert!(pillars.iter().any(|b| b.category == "Image (Génération)" && b.entries[0].model_name == "Flux 2 Pro"));
}

#[test]
fn test_sqlite_source_leaderboards_persistence_roundtrip() {
    let tmp_path = std::env::temp_dir().join(format!("bench_src_lb_test_{}.db", std::process::id()));
    let _ = std::fs::remove_file(&tmp_path);

    let data = SourceLeaderboardsData {
        leaderboards: vec![build_source_leaderboard(
            "evalplus",
            "EvalPlus (HumanEval+ & MBPP+)",
            "Coding",
            "Avg Pass@1 (%)",
            "https://evalplus.github.io/results.json",
            false,
            vec![sample_entry("Qwen-Coder-32B", 84.5, 84.5, "%")],
        )],
    };

    {
        let repo = SqliteEcosystemRepository::open(tmp_path.to_str().unwrap()).expect("open sqlite");
        repo.save_source_leaderboards(&data).expect("save boards");
    }
    {
        let repo = SqliteEcosystemRepository::open(tmp_path.to_str().unwrap()).expect("reopen sqlite");
        let loaded = repo.load_latest_source_leaderboards().expect("load");
        assert_eq!(loaded.leaderboards.len(), 1);
        assert_eq!(loaded.leaderboards[0].source_id, "evalplus");
        assert_eq!(loaded.leaderboards[0].entries[0].model_name, "Qwen-Coder-32B");
        assert!((loaded.leaderboards[0].entries[0].raw_score - 84.5).abs() < 0.01);
    }

    let _ = std::fs::remove_file(&tmp_path);
}

#[test]
fn test_sources_view_renders_per_source_leaderboard_headlessly() {
    let data = SourceLeaderboardsData {
        leaderboards: vec![build_source_leaderboard(
            "music_arena_full",
            "Music Arena — Full Song",
            "Music",
            "Arena ELO",
            "https://huggingface.co/spaces/music-arena/music-arena",
            false,
            vec![sample_entry("Music-Model-Alpha", 1180.0, 88.2, "ELO")],
        )],
    };
    let models = vec![ModelBenchmark {
        id: "org/Music-Model-Alpha".into(),
        name: "Music-Model-Alpha".into(),
        modality: ModelModality::MusicGen,
        specialty: DomainSpecialty::MusicCreation,
        ..Default::default()
    }];

    let ctx = egui::Context::default();
    let mut selected_model_id = None;

    // Activate subtab 1 ("Classements par Source") cleanly and render 2 frames
    ctx.memory_mut(|m| m.data.insert_temp(egui::Id::new("sources_active_subtab"), 1usize));
    let mut raw = egui::RawInput::default();
    raw.screen_rect = Some(egui::Rect::from_min_size(egui::pos2(0.0, 0.0), egui::vec2(1280.0, 800.0)));
    let _ = ctx.run(raw.clone(), |ctx| {
        egui::CentralPanel::default().show(ctx, |ui| {
            render_sources_view(ui, &models, &data, &mut selected_model_id, Language::French);
        });
    });
    let out = ctx.run(raw, |ctx| {
        egui::CentralPanel::default().show(ctx, |ui| {
            render_sources_view(ui, &models, &data, &mut selected_model_id, Language::French);
        });
    });

    let mut rendered_texts = Vec::new();
    for c in &out.shapes {
        if let egui::epaint::Shape::Text(t) = &c.shape {
            rendered_texts.push(t.galley.text().to_string());
        }
    }
    assert!(
        rendered_texts.iter().any(|s| s.contains("Music Arena")),
        "Source leaderboard header should be rendered"
    );
    assert!(
        rendered_texts.iter().any(|s| s.contains("Music-Model-Alpha")),
        "Ranked model entry inside source table should be rendered"
    );
}

#[test]
fn test_consumer_vs_generator_and_single_track_calibration_coherence() {
    use benchmark_llm_gui::domain::model::SourceSelection;
    use benchmark_llm_gui::domain::scoring::ScoreConfidence;

    // 1. Bio 3D-structure prediction (ESMFold2) must NEVER classify as 3D Mesh Generator
    let esm_mod = ModelModality::detect(
        "biohub/ESMFold2",
        "ESMFold2",
        None,
        &["biology".into(), "protein".into(), "3d-structure".into()],
    );
    assert_eq!(esm_mod, ModelModality::Text);
    assert_eq!(
        DomainSpecialty::detect_with_context("biohub/ESMFold2", "ESMFold2", None, &["protein".into()], "protein 3d structure prediction", None, esm_mod),
        DomainSpecialty::GenomicsBio
    );

    // 2. Multimodal coding/chat LLM with "3D" / "spatial" in prose description must NEVER become WorldModel3D
    let kimi_scores = BenchmarkScores { open_llm: Some(85.0), coding: Some(86.5), agentic: Some(91.0), ..Default::default() };
    let kimi_spec = DomainSpecialty::detect_with_context(
        "moonshotai/kimi-k3.1-pro",
        "Kimi K3.1 Pro",
        None,
        &[],
        "Flagship multimodal reasoning model built for long-horizon coding, 3D spatial problems and math.",
        Some(&kimi_scores),
        ModelModality::Multimodal,
    );
    assert_ne!(kimi_spec, DomainSpecialty::WorldModel3D);
    assert!(matches!(kimi_spec, DomainSpecialty::General | DomainSpecialty::SoftwareDev));

    // 3. Dedicated OCR and Speech ASR are cleanly separated from Chat LLM & TTS
    let ocr_m = ModelBenchmark {
        id: "PaddlePaddle/PaddleOCR-VL-1.6".into(),
        name: "PaddleOCR VL 1.6".into(),
        modality: ModelModality::Multimodal,
        specialty: DomainSpecialty::detect("PaddlePaddle/PaddleOCR-VL-1.6", "PaddleOCR VL 1.6", None, &["ocr".into()], "OCR"),
        scores: BenchmarkScores { average: Some(93.2), ..Default::default() },
        ..Default::default()
    };
    assert_eq!(ocr_m.specialty, DomainSpecialty::DocumentOcr);
    assert!(!DomainSpecialty::General.matches_model(&ocr_m));
    assert!(!DomainSpecialty::VisionCreative.matches_model(&ocr_m));

    let asr_spec = DomainSpecialty::detect_with_context(
        "nvidia/parakeet-tdt-0.6b", "parakeet", Some("automatic-speech-recognition"), &[], "ASR", None, ModelModality::AudioSpeech,
    );
    assert_eq!(asr_spec, DomainSpecialty::SpeechAsr);

    // 4. Video Consumer VLM vs Video Generator never mix in domain filters
    let vlm_consumer = ModelBenchmark {
        id: "Qwen/Qwen3-Omni".into(),
        name: "Qwen3 Omni".into(),
        modality: ModelModality::Multimodal,
        specialty: DomainSpecialty::VisionVlm,
        ..Default::default()
    };
    assert!(DomainSpecialty::VisionVlm.matches_model(&vlm_consumer));
    assert!(!DomainSpecialty::VideoGeneration.matches_model(&vlm_consumer));

    // 5. Single-benchmark niche LLM scaffold never beats 3+ pillar holistic frontier LLM in global score
    let niche_one_track = ModelBenchmark {
        id: "PCL-RSI-lab/Seshat-agent-pro".into(),
        name: "Seshat agent pro".into(),
        modality: ModelModality::Text,
        scores: BenchmarkScores { coding: Some(94.9), ..Default::default() },
        ..Default::default()
    };
    let holistic = ModelBenchmark {
        id: "Qwen/Qwen3.8-27B".into(),
        name: "Qwen3.8 27B".into(),
        modality: ModelModality::Text,
        scores: BenchmarkScores { open_llm: Some(89.0), coding: Some(86.3), agentic: Some(88.3), mmlu_pro: Some(76.2), ..Default::default() },
        ..Default::default()
    };
    let sel = SourceSelection::default();
    let bd_niche = niche_one_track.score_breakdown(&sel).unwrap();
    let bd_hol = holistic.score_breakdown(&sel).unwrap();
    assert_eq!(bd_niche.confidence, ScoreConfidence::Low);
    assert_eq!(bd_hol.confidence, ScoreConfidence::High);
    assert!(bd_hol.final_score > bd_niche.final_score);
}

#[test]
fn test_filter_bar_domain_groups_keep_audio_and_sciences_separate() {
    use benchmark_llm_gui::presentation::components::filter_bar::domain_filter_groups;
    for is_fr in [true, false] {
        let groups = domain_filter_groups(is_fr);
        assert_eq!(groups.len(), 4);

        let mut seen = Vec::new();
        for (hdr, specs) in groups {
            assert!(
                !(hdr.contains("Audio") && hdr.contains("Scien")),
                "Audio and Sciences must never share a dropdown group header: {hdr}"
            );
            if specs.contains(&DomainSpecialty::SpeechAsr) || specs.contains(&DomainSpecialty::VoiceSpeech) {
                assert!(!specs.contains(&DomainSpecialty::GenomicsBio));
                assert!(specs.contains(&DomainSpecialty::SongVocals));
                assert!(specs.contains(&DomainSpecialty::MusicCreation));
            }
            if specs.contains(&DomainSpecialty::GenomicsBio) {
                assert!(specs.contains(&DomainSpecialty::MedicalHealth));
                assert!(specs.contains(&DomainSpecialty::ChemistryMaterials));
                assert!(specs.contains(&DomainSpecialty::PhysicsEngineering));
                assert!(specs.contains(&DomainSpecialty::RoboticsVla));
                assert!(!specs.contains(&DomainSpecialty::SpeechAsr));
                assert!(!specs.contains(&DomainSpecialty::VoiceSpeech));
            }
            seen.extend_from_slice(specs);
        }
        assert_eq!(seen.len(), DomainSpecialty::all().len());
        for spec in DomainSpecialty::all() {
            assert!(!spec.description(is_fr).is_empty());
            assert_eq!(
                seen.iter().filter(|&&s| s == spec).count(),
                1,
                "Domain specialty {:?} must appear exactly once across filter_bar groups",
                spec
            );
        }
    }
}

#[test]
fn test_arena_parquet_configs_are_bounded_and_fully_used() {
    use benchmark_llm_gui::infrastructure::fetcher::helpers::join_indexed;
    use benchmark_llm_gui::infrastructure::fetcher::lmarena_parquet::{
        ARENA_CONFIGS, ARENA_EXTRA_SLICES, ARENA_SLICES,
    };
    use std::collections::HashSet;

    assert!(ARENA_CONFIGS.len() <= 15);
    let cfg_set: HashSet<&str> = ARENA_CONFIGS.iter().copied().collect();
    let used_cfgs: HashSet<&str> = ARENA_SLICES
        .iter()
        .chain(ARENA_EXTRA_SLICES.iter())
        .map(|s| s.config)
        .collect();

    for cfg in &ARENA_CONFIGS {
        assert!(
            used_cfgs.contains(cfg),
            "Unused Arena Parquet config {cfg} wastes CDN requests"
        );
    }
    for slice in ARENA_SLICES.iter().chain(ARENA_EXTRA_SLICES.iter()) {
        assert!(
            cfg_set.contains(slice.config),
            "Slice {} references unconfigured Parquet config {}",
            slice.source_id,
            slice.config
        );
    }

    let rt = tokio::runtime::Builder::new_current_thread()
        .enable_time()
        .build()
        .expect("tokio runtime");
    let res = rt.block_on(join_indexed((0..9).map(|i| async move { i * 10 })));
    assert_eq!(res, (0..9).map(|i| Some(i * 10)).collect::<Vec<_>>());
}

#[test]
fn test_filter_bar_and_domain_chip_bar_headless_render_and_coherence() {
    use benchmark_llm_gui::infrastructure::fetcher::unifier_external::variant_qualifiers_match;
    use benchmark_llm_gui::presentation::components::filter_bar::{render_filter_bar, FilterState};

    for (width, height) in [(1280.0_f32, 800.0_f32), (1440.0_f32, 900.0_f32)] {
        for lang in [Language::French, Language::English] {
            let ctx = egui::Context::default();
            let mut filters = FilterState::default();
            let families = vec!["Qwen".to_string(), "Claude".to_string()];
            let mut auto_det = false;
            let mut do_exp = false;
            let mut bar_h = 0.0_f32;

            let mut raw = egui::RawInput::default();
            raw.screen_rect = Some(egui::Rect::from_min_size(egui::pos2(0.0, 0.0), egui::vec2(width, height)));
            let _ = ctx.run(raw.clone(), |ctx| {
                egui::CentralPanel::default().show(ctx, |ui| {
                    render_filter_bar(ui, &mut filters, &families, 2285, 732, &mut auto_det, &mut do_exp, lang);
                });
            });
            let out = ctx.run(raw, |ctx| {
                egui::CentralPanel::default().show(ctx, |ui| {
                    let resp = ui.vertical(|ui| {
                        render_filter_bar(ui, &mut filters, &families, 2285, 732, &mut auto_det, &mut do_exp, lang);
                    }).response;
                    bar_h = resp.rect.height();
                });
            });

            if width >= 1440.0 {
                assert!(bar_h < 160.0, "Filter + domain chip bar exceeded compact height at 1440px: {bar_h}");
            }

            let mut rendered = Vec::new();
            for c in &out.shapes {
                if let egui::epaint::Shape::Text(t) = &c.shape {
                    let s = t.galley.text();
                    assert!(
                        !s.chars().any(|ch| ch == '\u{fe0f}' || ('\u{1F300}'..='\u{1FAFF}').contains(&ch)),
                        "Emoji/tofu glyph found in rendered text: {s}"
                    );
                    rendered.push(s.to_string());
                }
            }
            let joined = rendered.join(" | ");
            for spec in DomainSpecialty::all() {
                assert!(
                    joined.contains(spec.badge_text()),
                    "Missing domain badge '{}' in rendered filter bar ({lang:?} @ {width}x{height})",
                    spec.badge_text()
                );
            }
        }
    }

    assert!(!variant_qualifiers_match("minimaxh3tiny", "minimaxh3"));
    assert!(variant_qualifiers_match("minimaxh3", "minimaxh3"));
    assert_ne!(
        DomainSpecialty::detect(
            "reaperdoesntknow/Qwen3-1.7B-Distilled-30B-A3B-SFT-GGUF",
            "Qwen3-1.7B-Distilled-30B-A3B-SFT",
            None,
            &["physics".into()],
            "",
        ),
        DomainSpecialty::PhysicsEngineering
    );
}

