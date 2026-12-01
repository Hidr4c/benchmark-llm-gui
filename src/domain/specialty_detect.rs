use crate::domain::modality::ModelModality;
use crate::domain::model::BenchmarkScores;
use crate::domain::specialty::DomainSpecialty;

pub fn is_bio_text(tokens: &[&str], text_lower: &str) -> bool {
    const BIO_TOKENS: [&str; 22] = [
        "dna", "adn", "genomic", "genomics", "genome", "dnadetect", "genomicdetect", "genomedetect",
        "crispr", "protein", "proteomics", "proteindetect", "nucleotide", "bioresearch",
        "biology", "genetics", "evo2", "dnabert", "hyenadna", "caduceus", "esmfold", "esmfold2",
    ];
    tokens.iter().any(|t| {
        BIO_TOKENS.contains(t)
            || *t == "esmc" || *t == "ankh"
            || *t == "esm2" || *t == "esm3" || *t == "esm1b" || *t == "esm1v"
            || t.starts_with("proteingym") || t.starts_with("geneformer") || t.starts_with("alphagenome")
            || t.starts_with("openmed-ner-dna") || t.starts_with("openmed-ner-genom") || t.starts_with("openmed-ner-protein")
    }) || text_lower.contains("dna-") || text_lower.contains("-dna")
}

pub fn detect_specialty_with_context(
    id: &str,
    name: &str,
    pipeline_tag: Option<&str>,
    tags: &[String],
    desc: &str,
    scores: Option<&BenchmarkScores>,
    modality: ModelModality,
) -> DomainSpecialty {
    let id_name_pipe = format!("{} {} {}", id, name, pipeline_tag.unwrap_or("")).to_lowercase();
    let tokens_id: Vec<&str> = id_name_pipe.split(|c: char| !c.is_alphanumeric()).filter(|t| !t.is_empty()).collect();
    let has_id_tok = |pats: &[&str]| tokens_id.iter().any(|t| pats.contains(t));
    let has_tag = |pats: &[&str]| tags.iter().any(|tg| {
        let tl = tg.to_lowercase();
        pats.iter().any(|p| tl == *p || tl.contains(p))
    });

    // 1. Multi-Agent Swarms & Autonomous Workflows take precedence when explicitly tagged as agent/swarm
    let text_all = format!("{id_name_pipe} {}", desc.to_lowercase());
    if id_name_pipe.contains("agent-swarm") || id_name_pipe.contains("multi-agent")
        || has_id_tok(&["swarm", "crewai", "autogen"])
        || has_tag(&["multi-agent", "swarm"])
        || (has_id_tok(&["agent", "agents"]) && has_id_tok(&["multi", "team", "swarm", "framework", "orchestrator"]))
        || (desc.to_lowercase().contains("multi-agent") && desc.to_lowercase().contains("swarm"))
    {
        return DomainSpecialty::SoftwareDev;
    }

    // 2. Robotics & Embodied Vision-Language-Action (VLA) outrank generic physics/video keywords
    if pipeline_tag == Some("robotics")
        || has_tag(&["robotics", "vision-language-action", "imitation-learning", "lerobot"])
        || has_id_tok(&["openvla", "smolvla", "lerobot", "worlddit", "microduck", "robotics"])
    {
        return DomainSpecialty::RoboticsVla;
    }

    // 3. Biology / DNA / Proteins always outrank accidental 3D-structure keywords (e.g. ESMFold2)
    let tokens_all: Vec<&str> = text_all.split(|c: char| !c.is_alphanumeric()).filter(|t| !t.is_empty()).collect();
    if is_bio_text(&tokens_all, &text_all)
        || has_tag(&["dna", "genomics", "genetics", "biology", "crispr", "protein"])
    {
        return DomainSpecialty::GenomicsBio;
    }

    // 4. Clinical Medicine & Health vs Chemistry (strictly exclude multi-domain grab-bag LLMs)
    let is_grab_bag_llm = has_tag(&["cybersecurity", "roleplay", "uncensored"]) || has_id_tok(&["uncensored", "mythos"]);
    if has_id_tok(&["chembench", "chemdfm", "chemllm", "molformer", "chemicaldetect", "mattergen", "nexussciagent"])
        || (!is_grab_bag_llm && has_tag(&["chemistry", "materials-science"]))
    {
        return DomainSpecialty::ChemistryMaterials;
    }

    // 5. Clinical Medicine & Health (strictly exclude multi-domain grab-bag fine-tunes like cybersecurity+bio)
    if has_id_tok(&["medgemma", "biomistral", "meditron", "openbiollm", "mellama", "biomedclip", "biolord", "clinicaldetect"])
        || id_name_pipe.contains("baichuan-m") || id_name_pipe.contains("openmed-ner")
        || (!is_grab_bag_llm && (has_tag(&["medical", "biomedical", "healthcare", "clinical"]) || has_id_tok(&["medical", "clinical"])))
    {
        return DomainSpecialty::MedicalHealth;
    }

    // 6. Physics, Electrical/RTL Circuits, Weather & Physical Engineering (exclude video physics LoRAs & generic distills)
    let is_generic_distill = has_id_tok(&["distilled", "distill", "sft"])
        && !has_id_tok(&["physics", "verilog", "circuit", "weather", "meteorology", "isobar"]);
    if modality != ModelModality::VideoGen && !is_grab_bag_llm && !is_generic_distill
        && (has_id_tok(&["verireason", "verilog", "rtlcoder", "circuit", "circuitry", "kurophysics", "isobar", "meteorology", "physics"])
            || has_tag(&["verilog", "weather", "meteorology", "physics", "electrical-engineering"]))
    {
        return DomainSpecialty::PhysicsEngineering;
    }

    // 7. Explicit Speech Recognition (ASR) vs Speech Synthesis (TTS) vs Singing/Song vs Instrumental Music
    let is_asr_sig = has_tag(&["automatic-speech-recognition"])
        || has_id_tok(&["asr", "stt", "whisper", "parakeet", "moonshine", "zipformer", "transcribe", "conformer", "canary"]);
    let is_song_vocals = has_id_tok(&["yue", "yue2", "acestep", "songgeneration", "diffrhythm", "lyria", "suno", "udio", "singing", "vocals", "song"])
        || id_name_pipe.contains("ace-step") || id_name_pipe.contains("minimax-music") || id_name_pipe.contains("minimax_music")
        || id_name_pipe.contains("seed-music") || id_name_pipe.contains("fuzz")
        || has_tag(&["singing", "song", "vocals"]);

    // 8. Dedicated generative modalities never leak into text/VLM specialties
    match modality {
        ModelModality::ThreeDGen => return DomainSpecialty::WorldModel3D,
        ModelModality::VideoGen => return DomainSpecialty::VideoGeneration,
        ModelModality::MusicGen => {
            return if is_song_vocals { DomainSpecialty::SongVocals } else { DomainSpecialty::MusicCreation };
        }
        ModelModality::ImageGen => return DomainSpecialty::VisionCreative,
        ModelModality::AudioSpeech => {
            return if is_asr_sig { DomainSpecialty::SpeechAsr } else { DomainSpecialty::VoiceSpeech };
        }
        _ => {}
    }

    // 4. Dedicated OCR / Document Parsers (strictly isolated from general/MMLU LLM rankings; never hijack multimodal flagship LLMs via "ocr" capability tags)
    if has_id_tok(&["ocr", "paddleocr", "teleocr", "olmocr", "mineru", "parsebench", "omnidoc", "oxr", "docling"])
        || id_name_pipe.contains("infinity-parser") || id_name_pipe.contains("glm-ocr") || id_name_pipe.contains("glm ocr")
        || (pipeline_tag.is_some_and(|p| p.contains("document-question-answering")) && scores.and_then(|s| s.coding).unwrap_or(0.0) < 50.0)
    {
        return DomainSpecialty::DocumentOcr;
    }

    // 5. 3D World Models & CAD: check ONLY explicit metadata (`id/name/tags`), NEVER prose inside `desc`
    if has_tag(&["text-to-3d", "image-to-3d", "text-to-cad", "3d", "world-model", "cad", "mesh"])
        || has_id_tok(&["3d", "mesh", "cad", "trellis", "hunyuan3d", "tripo", "triposr"])
        || id_name_pipe.contains("world-model") || id_name_pipe.contains("world model")
    {
        return DomainSpecialty::WorldModel3D;
    }

    // 6. Image/Music/Speech hints on fallback-typed wrappers
    if id_name_pipe.contains("image-to-image") || pipeline_tag.is_some_and(|p| p.contains("image-to-image") || p.contains("text-to-image")) {
        return DomainSpecialty::VisionCreative;
    }
    if is_song_vocals {
        return DomainSpecialty::SongVocals;
    }
    if pipeline_tag == Some("text-to-audio") || has_id_tok(&["musicgen", "audiocraft", "audiogen", "audioldm"])
        || id_name_pipe.contains("stable-audio") || has_tag(&["text-to-music", "music-generation"])
    {
        return DomainSpecialty::MusicCreation;
    }
    if is_asr_sig {
        return DomainSpecialty::SpeechAsr;
    }
    if text_all.contains("speech-to-speech") || text_all.contains("voice-conversion") || has_id_tok(&["tts", "voice"]) {
        return DomainSpecialty::VoiceSpeech;
    }

    // 9. Dedicated Live Web Search & Grounding LLMs
    if has_id_tok(&["sonar", "perplexity", "grounding"]) || id_name_pipe.contains("web-search") || id_name_pipe.contains("-search") {
        return DomainSpecialty::WebSearch;
    }

    // 7. Unified Coding & Software Engineering signals (Agent Swarms already handled in step 1)
    if id_name_pipe.contains("swe-bench") || id_name_pipe.contains("deepseek-coder")
        || has_id_tok(&["coder", "codestral", "starcoder", "coding", "code"])
        || (has_tag(&["code", "coding"]) && !has_id_tok(&["tokenizer", "unicode"]))
    {
        return DomainSpecialty::SoftwareDev;
    }

    // 8. Dedicated Vision-Language (VL / LLaVA / InternVL) vs Flagship Multimodal Chat/Coding LLMs
    let explicit_vlm_name = has_id_tok(&["vl", "vlm", "vision", "llava", "internvl", "pixtral", "paligemma", "florence", "cogvlm"]);
    if let Some(sc) = scores {
        let c = sc.coding.unwrap_or(0.0);
        let a = sc.agentic.unwrap_or(0.0);
        let g = sc.open_llm.unwrap_or(0.0);
        if c > 70.0 && (c > g + 5.0 || g == 0.0) { return DomainSpecialty::SoftwareDev; }
        if a > 70.0 && (a > g + 10.0 || g == 0.0) { return DomainSpecialty::SoftwareDev; }
        if modality == ModelModality::Multimodal && !explicit_vlm_name && (c >= 65.0 || g >= 65.0) {
            return if c >= g + 2.0 || a >= g + 5.0 { DomainSpecialty::SoftwareDev } else { DomainSpecialty::General };
        }
    }

    if modality == ModelModality::Multimodal || explicit_vlm_name {
        return DomainSpecialty::VisionVlm;
    }

    DomainSpecialty::General
}

pub fn domain_filter_groups_impl(is_fr: bool) -> [(&'static str, &'static [DomainSpecialty]); 4] {
    [
        (if is_fr { "Texte, Code, Recherche & Analyse" } else { "Text, Coding, Search & Analysis" },
         &[DomainSpecialty::General, DomainSpecialty::SoftwareDev, DomainSpecialty::WebSearch, DomainSpecialty::VisionVlm, DomainSpecialty::DocumentOcr]),
        (if is_fr { "Création Visuelle & 3D (Génération)" } else { "Visual & 3D Generation" },
         &[DomainSpecialty::VisionCreative, DomainSpecialty::VideoGeneration, DomainSpecialty::WorldModel3D]),
        (if is_fr { "Audio : Parole, Chant & Musique" } else { "Audio: Speech, Singing & Music" },
         &[DomainSpecialty::VoiceSpeech, DomainSpecialty::SpeechAsr, DomainSpecialty::SongVocals, DomainSpecialty::MusicCreation]),
        (if is_fr { "Sciences, Santé & Ingénierie Spécialisée" } else { "Specialized Sciences, Health & Engineering" },
         &[DomainSpecialty::GenomicsBio, DomainSpecialty::MedicalHealth, DomainSpecialty::ChemistryMaterials, DomainSpecialty::PhysicsEngineering, DomainSpecialty::RoboticsVla]),
    ]
}

pub fn domain_description(spec: DomainSpecialty, is_fr: bool) -> &'static str {
    match (spec, is_fr) {
        (DomainSpecialty::General, true) => "Conversation, logique, écriture et culture générale (Arena Text, MMLU-Pro, GPQA).",
        (DomainSpecialty::General, false) => "General chat, writing, knowledge and logical reasoning (Arena Text, MMLU-Pro, GPQA).",
        (DomainSpecialty::SoftwareDev, true) => "Code & Agents réunis : écrire/débugger du code, exécuter en terminal, piloter outils/Web/MCP (SWE-bench, Arena WebDev, Terminal-Bench).",
        (DomainSpecialty::SoftwareDev, false) => "Unified Coding & Autonomous Agents: writing/patching code, shell workflows & tools (SWE-bench, Arena WebDev, Terminal-Bench).",
        (DomainSpecialty::WebSearch, true) => "Recherche Web en direct, synthèse d'actualités et vérification factuelle sourcée (Arena Search, Search Factuality).",
        (DomainSpecialty::WebSearch, false) => "Live Web search retrieval, real-time synthesis and grounded citations (Arena Search, Search Factuality).",
        (DomainSpecialty::VisionVlm, true) => "Modèles qui ANALYSENT des images ou vidéos existantes pour répondre en texte (Arena Vision, MMMU-Pro, Video-MME).",
        (DomainSpecialty::VisionVlm, false) => "Models that ANALYZE input images or videos and answer in text (Arena Vision, MMMU-Pro, Video-MME).",
        (DomainSpecialty::DocumentOcr, true) => "Lecture de PDF complexes, tableaux, reçus et reconnaissance OCR (OmniDocBench, olmOCR, Arena OCR).",
        (DomainSpecialty::DocumentOcr, false) => "Complex PDF reading, table extraction and OCR parsing (OmniDocBench, olmOCR, Arena OCR).",
        (DomainSpecialty::VisionCreative, true) => "Création et retouche d'images depuis du texte (Arena Text-to-Image, Image Edit, ComfyUI).",
        (DomainSpecialty::VisionCreative, false) => "Image synthesis and editing from prompts (Arena Text-to-Image, Image Edit, ComfyUI).",
        (DomainSpecialty::VideoGeneration, true) => "Génération de vidéos animées depuis texte ou image (Arena T2V/I2V/VidEdit, VBench).",
        (DomainSpecialty::VideoGeneration, false) => "Video generation and animation from text or images (Arena T2V/I2V/VidEdit, VBench).",
        (DomainSpecialty::WorldModel3D, true) => "Génération d'objets 3D, maillages (mesh), Gaussian splats et CAO (Trellis 2, Hunyuan3D).",
        (DomainSpecialty::WorldModel3D, false) => "3D object synthesis, meshes, Gaussian splatting and CAD generation (Trellis 2, Hunyuan3D).",
        (DomainSpecialty::VoiceSpeech, true) => "Parole parlée (Speech) : synthèse vocale réaliste TTS et clonage de voix (TTS Arena, Kokoro, Chatterbox).",
        (DomainSpecialty::VoiceSpeech, false) => "Spoken Speech TTS: realistic voice synthesis and cloning (TTS Arena, Kokoro, Chatterbox).",
        (DomainSpecialty::SpeechAsr, true) => "Écoute & Transcription (ASR) : transformer une voix parlée en texte (Open ASR, Whisper, Parakeet).",
        (DomainSpecialty::SpeechAsr, false) => "Speech-to-Text (ASR): transcribe spoken audio recordings cleanly (Open ASR, Whisper, Parakeet).",
        (DomainSpecialty::SongVocals, true) => "Chant & Chansons complètes avec voix chantée et paroles (Music Arena Full Song, YuE2, ACE-Step, Lyria).",
        (DomainSpecialty::SongVocals, false) => "Full vocal songs with lyrics and singing synthesis (Music Arena Full Song, YuE2, ACE-Step, Lyria).",
        (DomainSpecialty::MusicCreation, true) => "Musique instrumentale, bandes-son et effets audio sans chant (Music Arena Instrumental, Stable Audio, MusicGen).",
        (DomainSpecialty::MusicCreation, false) => "Instrumental music, soundtracks and SFX without singing vocals (Music Arena Instrumental, Stable Audio, MusicGen).",
        (DomainSpecialty::GenomicsBio, true) => "Séquences ADN, génomique, repliement et mutations protéiques (ProteinGym, DNABERT, ESM).",
        (DomainSpecialty::GenomicsBio, false) => "DNA, genomics and protein structure/mutation models (ProteinGym, DNABERT, ESM).",
        (DomainSpecialty::MedicalHealth, true) => "Médecine clinique, imagerie biomédicale et Q&A médical (BRIDGE-Medical, MedGemma, BioMistral).",
        (DomainSpecialty::MedicalHealth, false) => "Clinical medicine, medical QA and diagnostics (BRIDGE-Medical, MedGemma, BioMistral).",
        (DomainSpecialty::ChemistryMaterials, true) => "Chimie organique/inorganique, molécules et science des matériaux (ChemBench, MoLFormer).",
        (DomainSpecialty::ChemistryMaterials, false) => "Organic/inorganic chemistry, molecules and materials science (ChemBench, MoLFormer).",
        (DomainSpecialty::PhysicsEngineering, true) => "Physique, génie électrique / circuits RTL (Verilog), mécanique et météo (PLE-Bench, CritPt).",
        (DomainSpecialty::PhysicsEngineering, false) => "Physics, electrical/RTL circuits (Verilog), meteorology and engineering (PLE-Bench, CritPt).",
        (DomainSpecialty::RoboticsVla, true) => "Contrôle robotique et modèles Vision-Langage-Action (OpenVLA, SmolVLA, LeRobot).",
        (DomainSpecialty::RoboticsVla, false) => "Robotics policies and Vision-Language-Action control (OpenVLA, SmolVLA, LeRobot).",
    }
}
