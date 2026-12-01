use serde::{Deserialize, Serialize};
use crate::domain::modality::ModelModality;
use crate::domain::specialty::DomainSpecialty;

/// Domain theme categorizing AI harnesses by the kind of models & workflows they orchestrate.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize, Default)]
pub enum HarnessTheme {
    #[default]
    DevCoding,
    LlmAgents,
    Image,
    Video,
    ThreeD,
    Audio,
    Multimodal,
}

impl HarnessTheme {
    pub fn all() -> [Self; 7] {
        [
            Self::DevCoding,
            Self::LlmAgents,
            Self::Image,
            Self::Video,
            Self::ThreeD,
            Self::Audio,
            Self::Multimodal,
        ]
    }

    pub fn short_tag(&self) -> &'static str {
        match self {
            Self::DevCoding => "DEV",
            Self::LlmAgents => "LLM",
            Self::Image => "IMG",
            Self::Video => "VID",
            Self::ThreeD => "3D",
            Self::Audio => "AUD",
            Self::Multimodal => "VLM",
        }
    }

    pub fn label(&self, is_fr: bool) -> &'static str {
        match (self, is_fr) {
            (Self::DevCoding, true) => "Dev (Code Agentique)",
            (Self::DevCoding, false) => "Dev (Agentic Code)",
            (Self::LlmAgents, true) => "LLM & Agents",
            (Self::LlmAgents, false) => "LLM & Agents",
            (Self::Image, true) => "Image",
            (Self::Image, false) => "Image Gen",
            (Self::Video, true) => "Vidéo",
            (Self::Video, false) => "Video Gen",
            (Self::ThreeD, true) => "3D & Mesh",
            (Self::ThreeD, false) => "3D & Mesh",
            (Self::Audio, true) => "Audio & Voix",
            (Self::Audio, false) => "Audio & Speech",
            (Self::Multimodal, true) => "Multimodal / Vision",
            (Self::Multimodal, false) => "Multimodal / VLM",
        }
    }

    pub fn as_str(&self) -> &'static str {
        match self {
            Self::DevCoding => "dev_coding",
            Self::LlmAgents => "llm_agents",
            Self::Image => "image",
            Self::Video => "video",
            Self::ThreeD => "3d",
            Self::Audio => "audio",
            Self::Multimodal => "multimodal",
        }
    }

    pub fn from_str_lenient(s: &str) -> Self {
        match s.to_lowercase().as_str() {
            "llm_agents" | "llm" | "agents" | "rag" => Self::LlmAgents,
            "image" | "img" => Self::Image,
            "video" | "vid" => Self::Video,
            "3d" | "threed" | "mesh" => Self::ThreeD,
            "audio" | "speech" | "tts" => Self::Audio,
            "multimodal" | "vision" | "vlm" => Self::Multimodal,
            _ => Self::DevCoding,
        }
    }

    /// Maps a target benchmark model modality & specialty to the ideal primary harness theme.
    pub fn from_model_context(modality: ModelModality, specialty: DomainSpecialty) -> Self {
        match modality {
            ModelModality::VideoGen => Self::Video,
            ModelModality::ThreeDGen => Self::ThreeD,
            ModelModality::ImageGen => Self::Image,
            ModelModality::AudioSpeech | ModelModality::MusicGen => Self::Audio,
            ModelModality::Multimodal => Self::Multimodal,
            ModelModality::Embedding => Self::LlmAgents,
            ModelModality::Text => match specialty {
                DomainSpecialty::SoftwareDev => Self::DevCoding,
                DomainSpecialty::VideoGeneration => Self::Video,
                DomainSpecialty::WorldModel3D => Self::ThreeD,
                DomainSpecialty::VisionVlm => Self::Multimodal,
                DomainSpecialty::VisionCreative => Self::Image,
                DomainSpecialty::VoiceSpeech | DomainSpecialty::SpeechAsr | DomainSpecialty::SongVocals | DomainSpecialty::MusicCreation => Self::Audio,
                _ => Self::LlmAgents,
            },
        }
    }

    pub fn from_specialty(specialty: DomainSpecialty) -> Option<Self> {
        match specialty {
            DomainSpecialty::General => None,
            DomainSpecialty::SoftwareDev => Some(Self::DevCoding),
            DomainSpecialty::WebSearch | DomainSpecialty::GenomicsBio | DomainSpecialty::MedicalHealth
            | DomainSpecialty::ChemistryMaterials | DomainSpecialty::PhysicsEngineering => Some(Self::LlmAgents),
            DomainSpecialty::VisionVlm | DomainSpecialty::DocumentOcr | DomainSpecialty::RoboticsVla => Some(Self::Multimodal),
            DomainSpecialty::VisionCreative => Some(Self::Image),
            DomainSpecialty::VideoGeneration => Some(Self::Video),
            DomainSpecialty::WorldModel3D => Some(Self::ThreeD),
            DomainSpecialty::VoiceSpeech | DomainSpecialty::SpeechAsr | DomainSpecialty::SongVocals | DomainSpecialty::MusicCreation => Some(Self::Audio),
        }
    }
}

/// Classifies a dynamically discovered harness from its catalog section, name, description & optional hint.
pub fn classify_harness_theme(
    section: &str,
    name: &str,
    description: &str,
    hint: Option<HarnessTheme>,
) -> HarnessTheme {
    let sec = section.to_lowercase();
    let txt = format!("{name} {description}").to_lowercase();

    if contains_any(&txt, &[
        "3d-pack", "hunyuan3d", "trellis", "triposr", "tripo", "mesh", "gaussian splat",
        "3dgs", "nerf", "3d generation", "text-to-3d", "image-to-3d", "point cloud", "voxel",
    ]) || contains_any(&sec, &["3d", "gaussian splatting", "mesh"]) {
        return HarnessTheme::ThreeD;
    }

    if contains_any(&txt, &[
        "wanvideo", "wan2", "ltxvideo", "ltx-video", "fastvideo", "animatediff", "videohelpersuite",
        "text-to-video", "image-to-video", "video generation", "video synthesis", "lip sync", "talking head",
        "framepack", "diffsynth", "cogvideo", "mochi",
    ]) || contains_any(&sec, &["video", "animation", "avatars"]) {
        return HarnessTheme::Video;
    }

    if contains_any(&txt, &[
        "text-to-speech", "speech-to-text", "tts", "voice cloning", "whisper", "audiocraft",
        "music generation", "sovits", "chatterbox", "kokoro", "f5-tts", "bark", "podcast",
    ]) || contains_any(&sec, &["audio", "speech", "music", "text-to-speech", "speech-to-text"]) {
        return HarnessTheme::Audio;
    }

    if contains_any(&txt, &[
        "comfy-desktop", "comfyui", "workflow_templates", "comfy-mcp", "comfy-cli",
        "stabilitymatrix", "swarmui", "modular diffusion model gui",
        "computer use", "browser automation", "vlm", "multimodal", "ocr", "document parsing",
        "vision-language", "screen agent", "gui agent", "playwright agent",
    ]) || contains_any(&sec, &["multimodal", "computer use", "browser automation"]) {
        return HarnessTheme::Multimodal;
    }

    if contains_any(&txt, &[
        "stable diffusion", "sdxl", "flux", "controlnet", "ipadapter", "ip-adapter", "upscal",
        "inpaint", "txt2img", "img2img", "image generation", "diffusion webui", "layer style",
        "impact pack", "fooocus", "invokeai", "swarmui", "krita", "deforum",
    ]) || contains_any(&sec, &["image", "stable diffusion", "graphic design"]) {
        return HarnessTheme::Image;
    }

    if contains_any(&txt, &[
        "coding agent", "code assistant", "ide extension", "vs code", "vscode", "jetbrains",
        "swe-bench", "terminal-bench", "aider", "pull request", "git diff", "pair programming",
        "vibe coding", "cli coding",
    ]) || contains_any(&sec, &["coding", "vibe coding", "developer tools"]) {
        return HarnessTheme::DevCoding;
    }

    if contains_any(&txt, &[
        "rag", "retrieval-augmented", "multi-agent", "mcp", "model context protocol",
        "agent framework", "langchain", "chatbot", "llm orchestration", "memory management",
        "prompt engineering", "local llm", "llmops",
    ]) || contains_any(&sec, &["agent frameworks", "retrieval", "autonomous llm", "multi-agents", "text", "agents"]) {
        return HarnessTheme::LlmAgents;
    }

    hint.unwrap_or(HarnessTheme::LlmAgents)
}

/// Classifies a leaderboard run suite into its corresponding HarnessTheme.
pub fn classify_run_theme(suite: &str, harness_name: &str) -> HarnessTheme {
    let s = suite.to_lowercase();
    let h = harness_name.to_lowercase();
    if s.contains("multimodal") || h.contains("vision") || h.contains("osworld") {
        HarnessTheme::Multimodal
    } else if s.contains("video") || s.contains("vbench") {
        HarnessTheme::Video
    } else if s.contains("3d") {
        HarnessTheme::ThreeD
    } else if s.contains("image") {
        HarnessTheme::Image
    } else if s.contains("audio") || s.contains("tts") || s.contains("asr") {
        HarnessTheme::Audio
    } else {
        HarnessTheme::DevCoding
    }
}

fn contains_any(haystack: &str, needles: &[&str]) -> bool {
    needles.iter().any(|n| haystack.contains(n))
}
