use serde::{Deserialize, Serialize};
use crate::domain::modality::ModelModality;
use crate::domain::model::{BenchmarkScores, ModelBenchmark};
use crate::domain::specialty_detect::{
    detect_specialty_with_context, domain_description, domain_filter_groups_impl, is_bio_text,
};

/// Unified domain/usage classification distinguishing input comprehension vs output generation.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum DomainSpecialty {
    #[default]
    General,         // Text & General Chat LLMs
    SoftwareDev,     // Coding & Autonomous Agents (Dev, Shell, Tools)
    WebSearch,       // Live Web Search & Grounding LLMs
    VisionVlm,       // Vision & Video Analysis (Consumes images/videos -> answers text)
    DocumentOcr,     // OCR & PDF Document Parsing
    VisionCreative,  // Image Generation & Editing (Text-to-Image / I2I)
    VideoGeneration, // Video Generation & Editing (Text-to-Video / I2V)
    WorldModel3D,    // 3D Models, Mesh & CAD Generation
    VoiceSpeech,     // Audio: Speech & Voice Cloning (TTS Output)
    SpeechAsr,       // Audio: Speech-to-Text Transcription (ASR Input)
    SongVocals,      // Audio: Singing & Full Songs with Vocals
    MusicCreation,   // Audio: Instrumental Music & Sound Design
    GenomicsBio,     // Science: DNA, Genomics & Protein Models
    MedicalHealth,   // Science: Clinical Medicine & Health
    ChemistryMaterials, // Science: Chemistry, Molecules & Materials
    PhysicsEngineering, // Science: Physics, Electrical/RTL Circuits & Engineering
    RoboticsVla,     // Science: Robotics & Vision-Language-Action (VLA)
}

impl DomainSpecialty {
    pub fn all() -> [Self; 17] {
        [
            Self::General,
            Self::SoftwareDev,
            Self::WebSearch,
            Self::VisionVlm,
            Self::DocumentOcr,
            Self::VisionCreative,
            Self::VideoGeneration,
            Self::WorldModel3D,
            Self::VoiceSpeech,
            Self::SpeechAsr,
            Self::SongVocals,
            Self::MusicCreation,
            Self::GenomicsBio,
            Self::MedicalHealth,
            Self::ChemistryMaterials,
            Self::PhysicsEngineering,
            Self::RoboticsVla,
        ]
    }

    pub fn is_generative_media(self) -> bool {
        matches!(
            self,
            Self::VisionCreative | Self::VideoGeneration | Self::WorldModel3D
            | Self::VoiceSpeech | Self::SongVocals | Self::MusicCreation
        )
    }

    pub fn label_fr(&self) -> &'static str {
        match self {
            Self::General => "Texte & Chat Général",
            Self::SoftwareDev => "Code & Agents (Dev, Terminal)",
            Self::WebSearch => "Recherche Web & Sources",
            Self::VisionVlm => "Analyse d'Images & Vidéos",
            Self::DocumentOcr => "Lecture PDF & OCR",
            Self::VisionCreative => "Génération & Retouche Image",
            Self::VideoGeneration => "Génération & Montage Vidéo",
            Self::WorldModel3D => "Génération 3D & CAO",
            Self::VoiceSpeech => "Audio : Parole & Clonage Vocal",
            Self::SpeechAsr => "Audio : Transcription (Écoute)",
            Self::SongVocals => "Audio : Chant & Chansons",
            Self::MusicCreation => "Audio : Musique Instrumentale",
            Self::GenomicsBio => "Sciences : ADN & Biologie",
            Self::MedicalHealth => "Sciences : Médecine & Santé",
            Self::ChemistryMaterials => "Sciences : Chimie & Matériaux",
            Self::PhysicsEngineering => "Sciences : Physique & Électricité",
            Self::RoboticsVla => "Sciences : Robotique (VLA)",
        }
    }

    pub fn label_en(&self) -> &'static str {
        match self {
            Self::General => "Text & General Chat",
            Self::SoftwareDev => "Coding & Agents (Dev, Shell)",
            Self::WebSearch => "Web Search & Grounding",
            Self::VisionVlm => "Vision & Video Analysis",
            Self::DocumentOcr => "OCR & Document Parsing",
            Self::VisionCreative => "Image Generation & Editing",
            Self::VideoGeneration => "Video Generation & Editing",
            Self::WorldModel3D => "3D Generation & CAD",
            Self::VoiceSpeech => "Audio: Speech & Voice TTS",
            Self::SpeechAsr => "Audio: Speech-to-Text (ASR)",
            Self::SongVocals => "Audio: Singing & Songs",
            Self::MusicCreation => "Audio: Instrumental Music",
            Self::GenomicsBio => "Science: DNA & Biology",
            Self::MedicalHealth => "Science: Medical & Health",
            Self::ChemistryMaterials => "Science: Chemistry & Materials",
            Self::PhysicsEngineering => "Science: Physics & Electrical",
            Self::RoboticsVla => "Science: Robotics (VLA)",
        }
    }

    pub fn badge_text(&self) -> &'static str {
        match self {
            Self::General => "Texte",
            Self::SoftwareDev => "Code",
            Self::WebSearch => "Recherche",
            Self::VisionVlm => "Vision",
            Self::DocumentOcr => "OCR",
            Self::VisionCreative => "Image",
            Self::VideoGeneration => "Vidéo",
            Self::WorldModel3D => "3D",
            Self::VoiceSpeech => "Parole",
            Self::SpeechAsr => "Écoute",
            Self::SongVocals => "Chant",
            Self::MusicCreation => "Musique",
            Self::GenomicsBio => "ADN",
            Self::MedicalHealth => "Santé",
            Self::ChemistryMaterials => "Chimie",
            Self::PhysicsEngineering => "Physique",
            Self::RoboticsVla => "Robot",
        }
    }

    pub fn badge_color_rgb(&self) -> (u8, u8, u8) {
        match self {
            Self::General => (100, 180, 255),
            Self::SoftwareDev => (70, 165, 255),
            Self::WebSearch => (95, 215, 250),
            Self::VisionVlm => (255, 170, 50),
            Self::DocumentOcr => (240, 200, 90),
            Self::VisionCreative => (255, 105, 180),
            Self::VideoGeneration => (186, 85, 211),
            Self::WorldModel3D => (255, 140, 80),
            Self::VoiceSpeech => (0, 215, 235),
            Self::SpeechAsr => (90, 210, 165),
            Self::SongVocals => (255, 115, 175),
            Self::MusicCreation => (235, 155, 255),
            Self::GenomicsBio => (0, 220, 130),
            Self::MedicalHealth => (240, 95, 115),
            Self::ChemistryMaterials => (80, 215, 195),
            Self::PhysicsEngineering => (135, 165, 255),
            Self::RoboticsVla => (255, 195, 75),
        }
    }

    pub fn as_str(&self) -> &'static str {
        match self {
            Self::General => "general",
            Self::SoftwareDev => "software_dev",
            Self::WebSearch => "web_search",
            Self::VisionVlm => "vision_vlm",
            Self::DocumentOcr => "document_ocr",
            Self::VisionCreative => "vision_creative",
            Self::VideoGeneration => "video_gen",
            Self::WorldModel3D => "world_model_3d",
            Self::VoiceSpeech => "voice_speech",
            Self::SpeechAsr => "speech_asr",
            Self::SongVocals => "song_vocals",
            Self::MusicCreation => "music_creation",
            Self::GenomicsBio => "genomics_bio",
            Self::MedicalHealth => "medical_health",
            Self::ChemistryMaterials => "chemistry_materials",
            Self::PhysicsEngineering => "physics_engineering",
            Self::RoboticsVla => "robotics_vla",
        }
    }

    pub fn from_str_lenient(s: &str) -> Self {
        match s.to_lowercase().as_str() {
            "web_search" | "search" | "grounding" | "recherche" => Self::WebSearch,
            "song_vocals" | "song" | "singing" | "chant" | "vocals" => Self::SongVocals,
            "medical_health" | "medical" | "health" | "sante" => Self::MedicalHealth,
            "chemistry_materials" | "chemistry" | "chem" | "materials" | "chimie" => Self::ChemistryMaterials,
            "physics_engineering" | "physics" | "engineering" | "electrical" | "verilog" | "weather" => Self::PhysicsEngineering,
            "robotics_vla" | "robotics" | "vla" | "robot" => Self::RoboticsVla,
            "genomics_bio" | "bio" | "dna" | "adn" | "genomics" => Self::GenomicsBio,
            "video_gen" | "video" | "vidéo" => Self::VideoGeneration,
            "document_ocr" | "ocr" => Self::DocumentOcr,
            "vision_vlm" | "vlm" => Self::VisionVlm,
            "vision_creative" | "creative" | "vision" | "image_edit" | "image" => Self::VisionCreative,
            "world_model_3d" | "3d" | "world_model" | "cad" => Self::WorldModel3D,
            "music_creation" | "music" | "musique" | "music_gen" => Self::MusicCreation,
            "speech_asr" | "asr" | "stt" => Self::SpeechAsr,
            "voice_speech" | "voice" | "speech" | "audio" | "tts" => Self::VoiceSpeech,
            "multi_agent" | "swarm" | "agent" | "agents" | "software_dev" | "code" | "coding" | "swe" => Self::SoftwareDev,
            _ => Self::General,
        }
    }

    pub fn detect_with_context(
        id: &str, name: &str, pipeline_tag: Option<&str>, tags: &[String], desc: &str, scores: Option<&BenchmarkScores>, modality: ModelModality,
    ) -> Self {
        detect_specialty_with_context(id, name, pipeline_tag, tags, desc, scores, modality)
    }

    pub fn detect(id: &str, name: &str, pipeline_tag: Option<&str>, tags: &[String], desc: &str) -> Self {
        detect_specialty_with_context(id, name, pipeline_tag, tags, desc, None, ModelModality::Text)
    }

    pub fn description(self, is_fr: bool) -> &'static str {
        domain_description(self, is_fr)
    }

    pub fn filter_groups(is_fr: bool) -> [(&'static str, &'static [Self]); 4] {
        domain_filter_groups_impl(is_fr)
    }

    pub fn matches_model(&self, model: &ModelBenchmark) -> bool {
        let is_llm = matches!(model.modality, ModelModality::Text | ModelModality::Multimodal);
        let combined = format!("{} {}", model.id, model.name).to_lowercase();
        let tokens: Vec<&str> = combined.split(|c: char| !c.is_alphanumeric()).filter(|t| !t.is_empty()).collect();
        let is_specialized_sci = matches!(
            model.specialty,
            Self::DocumentOcr | Self::WebSearch | Self::GenomicsBio | Self::MedicalHealth | Self::ChemistryMaterials
            | Self::PhysicsEngineering | Self::RoboticsVla
            | Self::SpeechAsr | Self::VoiceSpeech | Self::SongVocals | Self::MusicCreation
            | Self::VisionCreative | Self::VideoGeneration | Self::WorldModel3D
        );

        match self {
            // General Chat & Reasoning excludes dedicated media generators, ASR, OCR scanners, specialized sciences, and robotics
            Self::General => is_llm && !is_specialized_sci && !is_bio_text(&tokens, &combined),
            Self::SoftwareDev => {
                is_llm && !is_specialized_sci
                    && (model.specialty == Self::SoftwareDev
                        || model.scores.coding.unwrap_or(0.0) >= 60.0
                        || model.scores.agentic.unwrap_or(0.0) >= 60.0
                        || tokens.iter().any(|t| matches!(*t, "coder" | "codestral" | "starcoder" | "agent" | "agents" | "swarm")))
            }
            Self::WebSearch => {
                model.specialty == Self::WebSearch
                    || tokens.iter().any(|t| matches!(*t, "sonar" | "perplexity" | "grounding") || t.contains("search"))
            }
            // VLM input comprehension (analyzes images/videos -> outputs text), never mixes with Image/Video generators or VLA robots
            Self::VisionVlm => {
                (model.specialty == Self::VisionVlm
                    || (model.modality == ModelModality::Multimodal && !is_specialized_sci))
                    && !matches!(model.modality, ModelModality::ImageGen | ModelModality::VideoGen | ModelModality::ThreeDGen)
            }
            Self::DocumentOcr => model.specialty == Self::DocumentOcr,
            Self::VisionCreative => model.modality == ModelModality::ImageGen || (model.specialty == Self::VisionCreative && model.modality != ModelModality::Multimodal),
            Self::VideoGeneration => model.modality == ModelModality::VideoGen || (model.specialty == Self::VideoGeneration && model.modality != ModelModality::Multimodal),
            Self::WorldModel3D => model.specialty == Self::WorldModel3D || model.modality == ModelModality::ThreeDGen,
            Self::VoiceSpeech => (model.modality == ModelModality::AudioSpeech && model.specialty != Self::SpeechAsr) || model.specialty == Self::VoiceSpeech,
            Self::SpeechAsr => model.specialty == Self::SpeechAsr,
            Self::SongVocals => model.specialty == Self::SongVocals,
            Self::MusicCreation => (model.modality == ModelModality::MusicGen && model.specialty != Self::SongVocals) || model.specialty == Self::MusicCreation,
            Self::GenomicsBio => model.specialty == Self::GenomicsBio || is_bio_text(&tokens, &combined),
            Self::MedicalHealth => model.specialty == Self::MedicalHealth,
            Self::ChemistryMaterials => model.specialty == Self::ChemistryMaterials,
            Self::PhysicsEngineering => model.specialty == Self::PhysicsEngineering,
            Self::RoboticsVla => model.specialty == Self::RoboticsVla,
        }
    }
}
