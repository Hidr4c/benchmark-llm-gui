use crate::domain::harness_theme::HarnessTheme;
use crate::domain::modality::ModelModality;
use crate::domain::model::{ModelBenchmark, SourceSelection};
use crate::domain::specialty::DomainSpecialty;

/// Unified Simulator Domain selector aligned with `DomainSpecialty`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum SimGoal {
    GeneralLlm,
    SoftwareDev,
    WebSearch,
    VisionVlm,
    DocumentOcr,
    VisionCreative,
    VideoGeneration,
    WorldModel3D,
    VoiceSpeech,
    SpeechAsr,
    SongVocals,
    MusicCreation,
    GenomicsBio,
    MedicalHealth,
    ChemistryMaterials,
    PhysicsEngineering,
    RoboticsVla,
    #[default]
    All,
}

impl SimGoal {
    pub fn all() -> [Self; 18] {
        [
            Self::GeneralLlm,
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
            Self::All,
        ]
    }

    pub fn specialty(self) -> Option<DomainSpecialty> {
        match self {
            Self::All => None,
            Self::GeneralLlm => Some(DomainSpecialty::General),
            Self::SoftwareDev => Some(DomainSpecialty::SoftwareDev),
            Self::WebSearch => Some(DomainSpecialty::WebSearch),
            Self::VisionVlm => Some(DomainSpecialty::VisionVlm),
            Self::DocumentOcr => Some(DomainSpecialty::DocumentOcr),
            Self::VisionCreative => Some(DomainSpecialty::VisionCreative),
            Self::VideoGeneration => Some(DomainSpecialty::VideoGeneration),
            Self::WorldModel3D => Some(DomainSpecialty::WorldModel3D),
            Self::VoiceSpeech => Some(DomainSpecialty::VoiceSpeech),
            Self::SpeechAsr => Some(DomainSpecialty::SpeechAsr),
            Self::SongVocals => Some(DomainSpecialty::SongVocals),
            Self::MusicCreation => Some(DomainSpecialty::MusicCreation),
            Self::GenomicsBio => Some(DomainSpecialty::GenomicsBio),
            Self::MedicalHealth => Some(DomainSpecialty::MedicalHealth),
            Self::ChemistryMaterials => Some(DomainSpecialty::ChemistryMaterials),
            Self::PhysicsEngineering => Some(DomainSpecialty::PhysicsEngineering),
            Self::RoboticsVla => Some(DomainSpecialty::RoboticsVla),
        }
    }

    pub fn from_specialty(spec: Option<DomainSpecialty>) -> Self {
        match spec {
            None => Self::All,
            Some(DomainSpecialty::General) => Self::GeneralLlm,
            Some(DomainSpecialty::SoftwareDev) => Self::SoftwareDev,
            Some(DomainSpecialty::WebSearch) => Self::WebSearch,
            Some(DomainSpecialty::VisionVlm) => Self::VisionVlm,
            Some(DomainSpecialty::DocumentOcr) => Self::DocumentOcr,
            Some(DomainSpecialty::VisionCreative) => Self::VisionCreative,
            Some(DomainSpecialty::VideoGeneration) => Self::VideoGeneration,
            Some(DomainSpecialty::WorldModel3D) => Self::WorldModel3D,
            Some(DomainSpecialty::VoiceSpeech) => Self::VoiceSpeech,
            Some(DomainSpecialty::SpeechAsr) => Self::SpeechAsr,
            Some(DomainSpecialty::SongVocals) => Self::SongVocals,
            Some(DomainSpecialty::MusicCreation) => Self::MusicCreation,
            Some(DomainSpecialty::GenomicsBio) => Self::GenomicsBio,
            Some(DomainSpecialty::MedicalHealth) => Self::MedicalHealth,
            Some(DomainSpecialty::ChemistryMaterials) => Self::ChemistryMaterials,
            Some(DomainSpecialty::PhysicsEngineering) => Self::PhysicsEngineering,
            Some(DomainSpecialty::RoboticsVla) => Self::RoboticsVla,
        }
    }

    pub fn chip_label(self, is_fr: bool) -> String {
        match self.specialty() {
            None => if is_fr { "Tous les domaines".into() } else { "All Domains".into() },
            Some(s) => format!("[{}] {}", s.badge_text(), if is_fr { s.label_fr() } else { s.label_en() }),
        }
    }

    pub fn badge_rgb(self) -> Option<(u8, u8, u8)> {
        self.specialty().map(|s| s.badge_color_rgb())
    }

    pub fn ranking_criterion_label(self, is_fr: bool) -> &'static str {
        match (self, is_fr) {
            (Self::All, true) => "Tri : Tous domaines mélangés",
            (Self::All, false) => "Sort: Mixed Global Score",
            (Self::GeneralLlm, true) => "Tri : LLM Chat & Raisonnement",
            (Self::GeneralLlm, false) => "Sort: General Chat & Reasoning LLM",
            (Self::SoftwareDev, true) => "Tri : Code & Agents (SWE-Bench + Arena)",
            (Self::SoftwareDev, false) => "Sort: Code & Agents (SWE-Bench + Arena)",
            (Self::WebSearch, true) => "Tri : Recherche Web (Arena Search)",
            (Self::WebSearch, false) => "Sort: Web Search (Arena Search)",
            (Self::VisionVlm, true) => "Tri : Analyse Images & Vidéos (Vision QA)",
            (Self::VisionVlm, false) => "Sort: Vision & Video QA",
            (Self::DocumentOcr, true) => "Tri : Lecture PDF & OCR",
            (Self::DocumentOcr, false) => "Sort: OCR & Doc Parsing",
            (Self::VisionCreative, true) => "Tri : Génération Image",
            (Self::VisionCreative, false) => "Sort: Image Generation",
            (Self::VideoGeneration, true) => "Tri : Génération Vidéo",
            (Self::VideoGeneration, false) => "Sort: Video Generation",
            (Self::WorldModel3D, true) => "Tri : Génération 3D & CAO",
            (Self::WorldModel3D, false) => "Sort: 3D & CAD Generation",
            (Self::VoiceSpeech, true) => "Tri : Parole & Clonage Vocal (TTS)",
            (Self::VoiceSpeech, false) => "Sort: Speech Synthesis TTS",
            (Self::SpeechAsr, true) => "Tri : Transcription Vocale (Écoute)",
            (Self::SpeechAsr, false) => "Sort: Speech Recognition ASR",
            (Self::SongVocals, true) => "Tri : Chant & Chansons (Song Arena)",
            (Self::SongVocals, false) => "Sort: Singing & Full Songs",
            (Self::MusicCreation, true) => "Tri : Musique Instrumentale",
            (Self::MusicCreation, false) => "Sort: Instrumental Music",
            (Self::GenomicsBio, true) => "Tri : ADN / Bio (ProteinGym)",
            (Self::GenomicsBio, false) => "Sort: DNA / Bio (ProteinGym)",
            (Self::MedicalHealth, true) => "Tri : Médecine (BRIDGE-Medical)",
            (Self::MedicalHealth, false) => "Sort: Medical (BRIDGE-Medical)",
            (Self::ChemistryMaterials, true) => "Tri : Chimie & Matériaux (ChemBench)",
            (Self::ChemistryMaterials, false) => "Sort: Chemistry & Materials (ChemBench)",
            (Self::PhysicsEngineering, true) => "Tri : Physique & Ingénierie (PLE / CritPt)",
            (Self::PhysicsEngineering, false) => "Sort: Physics & Engineering (PLE / CritPt)",
            (Self::RoboticsVla, true) => "Tri : Robotique VLA (LeRobot / OpenVLA)",
            (Self::RoboticsVla, false) => "Sort: Robotics VLA (LeRobot / OpenVLA)",
        }
    }

    pub fn default_sort_col(self) -> usize {
        match self {
            Self::SoftwareDev => 4,
            _ => 3,
        }
    }

    pub fn target_modality(self) -> Option<ModelModality> {
        match self {
            Self::All | Self::GeneralLlm => None,
            Self::SoftwareDev | Self::WebSearch | Self::GenomicsBio | Self::MedicalHealth
            | Self::ChemistryMaterials | Self::PhysicsEngineering => Some(ModelModality::Text),
            Self::VisionVlm | Self::DocumentOcr | Self::RoboticsVla => Some(ModelModality::Multimodal),
            Self::VisionCreative => Some(ModelModality::ImageGen),
            Self::VideoGeneration => Some(ModelModality::VideoGen),
            Self::WorldModel3D => Some(ModelModality::ThreeDGen),
            Self::VoiceSpeech | Self::SpeechAsr => Some(ModelModality::AudioSpeech),
            Self::SongVocals | Self::MusicCreation => Some(ModelModality::MusicGen),
        }
    }

    pub fn harness_theme(self) -> Option<HarnessTheme> {
        self.specialty().and_then(HarnessTheme::from_specialty)
    }

    pub fn matches_model(self, m: &ModelBenchmark) -> bool {
        match self.specialty() {
            None => true,
            Some(s) => s.matches_model(m),
        }
    }

    pub fn score_model(self, m: &ModelBenchmark, sources: &SourceSelection) -> f32 {
        let base = m.score_for_sources(sources).unwrap_or(0.0);
        match self {
            Self::SoftwareDev => match (m.scores.coding, m.scores.agentic) {
                (Some(c), Some(a)) => c.max(a),
                (Some(c), None) => c,
                (None, Some(a)) => a,
                (None, None) => base,
            },
            Self::VisionVlm => m.scores.open_llm.or(m.scores.mmlu_pro).unwrap_or(base),
            Self::WebSearch => m.scores.real_world.or(m.scores.open_llm).unwrap_or(base),
            Self::DocumentOcr | Self::GenomicsBio | Self::MedicalHealth
            | Self::ChemistryMaterials | Self::PhysicsEngineering | Self::RoboticsVla => m.scores.average.unwrap_or(base),
            Self::VisionCreative | Self::WorldModel3D => m.scores.image_bench.unwrap_or(base),
            Self::VideoGeneration => m.scores.video_bench.unwrap_or(base),
            Self::VoiceSpeech | Self::SpeechAsr | Self::SongVocals | Self::MusicCreation => m.scores.audio_bench.unwrap_or(base),
            Self::GeneralLlm | Self::All => base,
        }
    }
}
