use serde::{Deserialize, Serialize};

/// Represents the functional I/O pipeline role (consumer/input vs generator/output) of a model.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum ModelModality {
    #[default]
    Text,           // Text & Code LLM (Reasoning, Chat, Coding, Bio Sequences)
    Multimodal,     // Vision / Video / Doc Understanding LLM (Consumes Media -> Outputs Text)
    ImageGen,       // Image Generator & Editor (Text-to-Image / Image-to-Image Output)
    VideoGen,       // Video Generator & Editor (Text-to-Video / Image-to-Video Output)
    AudioSpeech,    // Voice & Speech Models (TTS Synthesis / ASR Transcription)
    MusicGen,       // Music Generator & Composition Synthesis (Text-to-Music Output)
    ThreeDGen,      // 3D Generator, Mesh & CAD Synthesis (Text/Image-to-3D Output)
    Embedding,      // Dense Vector Embeddings & Retrieval Rerankers
}

impl ModelModality {
    pub fn all() -> [Self; 8] {
        [
            Self::Text,
            Self::Multimodal,
            Self::ImageGen,
            Self::VideoGen,
            Self::AudioSpeech,
            Self::MusicGen,
            Self::ThreeDGen,
            Self::Embedding,
        ]
    }

    pub fn label(&self) -> &'static str {
        match self {
            Self::Text => "Text / Code (LLM)",
            Self::Multimodal => "Vision & Video QA (VLM Input -> Text)",
            Self::ImageGen => "Image Generator (T2I / I2I Output)",
            Self::VideoGen => "Video Generator (T2V / I2V Output)",
            Self::AudioSpeech => "Speech & Voice (TTS / ASR)",
            Self::MusicGen => "Music Generator (T2M Output)",
            Self::ThreeDGen => "3D / Mesh / CAD Generator (Output)",
            Self::Embedding => "Embeddings & Retrieval",
        }
    }

    pub fn icon(&self) -> &'static str {
        match self {
            Self::Text => "TXT",
            Self::Multimodal => "VIS",
            Self::ImageGen => "IMG",
            Self::VideoGen => "VID",
            Self::AudioSpeech => "VOX",
            Self::MusicGen => "MUS",
            Self::ThreeDGen => "3D",
            Self::Embedding => "EMB",
        }
    }

    pub fn tag_short(&self) -> &'static str {
        match self {
            Self::Text => "TEXT",
            Self::Multimodal => "VLM",
            Self::ImageGen => "IMAGE",
            Self::VideoGen => "VIDEO",
            Self::AudioSpeech => "SPEECH",
            Self::MusicGen => "MUSIC",
            Self::ThreeDGen => "3D",
            Self::Embedding => "EMBED",
        }
    }

    pub fn badge_color_rgb(&self) -> (u8, u8, u8) {
        match self {
            Self::Text => (100, 180, 255),
            Self::Multimodal => (255, 170, 50),
            Self::ImageGen => (255, 105, 180),
            Self::VideoGen => (186, 85, 211),
            Self::AudioSpeech => (72, 209, 204),
            Self::MusicGen => (255, 130, 195),
            Self::ThreeDGen => (255, 140, 80),
            Self::Embedding => (144, 238, 144),
        }
    }

    pub fn as_str(&self) -> &'static str {
        match self {
            Self::Text => "text",
            Self::Multimodal => "multimodal",
            Self::ImageGen => "image_gen",
            Self::VideoGen => "video_gen",
            Self::AudioSpeech => "audio_speech",
            Self::MusicGen => "music_gen",
            Self::ThreeDGen => "3d_gen",
            Self::Embedding => "embedding",
        }
    }

    pub fn from_str_lenient(s: &str) -> Self {
        match s.to_lowercase().as_str() {
            "multimodal" | "vision" | "vlm" => Self::Multimodal,
            "image_gen" | "image" | "diffusion" => Self::ImageGen,
            "video_gen" | "video" => Self::VideoGen,
            "music_gen" | "music" | "text-to-music" => Self::MusicGen,
            "audio_speech" | "audio" | "transcription" | "speech" => Self::AudioSpeech,
            "3d_gen" | "3d" | "mesh" => Self::ThreeDGen,
            "embedding" | "embeddings" | "embed" => Self::Embedding,
            _ => Self::Text,
        }
    }

    pub fn detect(id: &str, name: &str, pipeline_tag: Option<&str>, tags: &[String]) -> Self {
        let id_low = id.to_lowercase();
        let name_low = name.to_lowercase();
        let combined = format!("{id_low} {name_low}");
        let tokens: Vec<&str> = combined
            .split(|c: char| !c.is_alphanumeric())
            .filter(|t| !t.is_empty())
            .collect();
        let has_tok = |pat: &str| tokens.contains(&pat);
        let has_any_tok = |pats: &[&str]| pats.iter().any(|p| has_tok(p));
        let has_tag = |pats: &[&str]| tags.iter().any(|t| {
            let tl = t.to_lowercase();
            pats.iter().any(|p| tl == *p || tl.contains(p))
        });

        let has_music_signals = has_tag(&["text-to-music", "music-generation", "musicgen"])
            || tags.iter().any(|t| t.eq_ignore_ascii_case("music"))
            || has_any_tok(&["music", "musicgen", "lyria", "sonauto", "riffusion", "diffrhythm", "song", "instrumental", "acestep", "yue2"])
            || combined.contains("ace-step")
            || combined.contains("stable-audio")
            || combined.contains("stable audio")
            || combined.contains("magenta");

        let is_bio_seq = has_tag(&["dna", "genomics", "genetics", "protein", "biology", "crispr", "biomedical", "protein-structure-prediction"])
            || has_any_tok(&["dna", "genomics", "genomic", "protein", "nucleotide", "dnabert", "hyenadna", "evo2", "esmfold", "esmfold2", "esm2", "esm3", "esmc", "ankh"]);

        // Biological protein/DNA sequence models NEVER leak into 3D Mesh generation ("3d-structure")
        if is_bio_seq {
            return Self::Text;
        }

        if let Some(pt) = pipeline_tag {
            let pt_low = pt.to_lowercase();
            if pt_low.contains("video-text-to-text") || pt_low.contains("image-text") || pt_low.contains("visual") || pt_low.contains("document-question") {
                return Self::Multimodal;
            }
            if pt_low.contains("to-3d") { return Self::ThreeDGen; }
            if pt_low.contains("text-to-video") || pt_low.contains("image-to-video") { return Self::VideoGen; }
            if pt_low.contains("image-to-image") || pt_low.contains("text-to-image") { return Self::ImageGen; }
            if pt_low.contains("text-to-music") || (has_music_signals && pt_low.contains("audio")) { return Self::MusicGen; }
            if pt_low.contains("speech") || pt_low.contains("audio") || pt_low.contains("transcription") { return Self::AudioSpeech; }
            if pt_low.contains("sentence-similarity") || pt_low.contains("feature-extraction") { return Self::Embedding; }
            if pt_low.contains("token-classification") || pt_low.contains("fill-mask") { return Self::Text; }
        }

        if has_tag(&["text-to-3d", "image-to-3d", "text-to-cad", "mesh", "gaussian-splatting"])
            || has_any_tok(&["3d", "trellis", "hunyuan3d", "triposplat", "triposr", "moge", "nerf", "splat", "mesh"])
            || combined.contains("hunyuan-3d") || combined.contains("sam 3d") || combined.contains("llama-mesh")
        {
            return Self::ThreeDGen;
        }

        let is_consumer_vlm = has_tag(&["video-text-to-text", "image-text-to-text", "visual-question-answering", "document-question-answering"])
            || has_any_tok(&["vision", "vl", "vlm", "pixtral", "llava", "internvl", "paligemma", "florence", "cogvlm", "ocr", "videomme"]);

        // Strict generation checks: video/image consumers never misclassify into VideoGen/ImageGen
        if !is_consumer_vlm
            && (has_tag(&["text-to-video", "image-to-video", "video-generation"])
                || has_any_tok(&["t2v", "i2v", "ti2v", "cogvideo", "cogvideox", "hunyuanvideo", "seedance", "pika", "sora", "veo", "kling", "runway", "mochi", "ltx2", "ltxv"])
                || combined.contains("ltx-video") || combined.contains("ltx-2") || combined.contains("wan-2")
                || combined.contains("wan2.") || combined.contains("video-generation") || combined.contains("text-to-video")
                || tokens.iter().any(|t| (*t == "kling" || t.starts_with("kling") || *t == "veo" || t.starts_with("veo2") || t.starts_with("veo3")) && *t != "inkling"))
        {
            return Self::VideoGen;
        }

        if has_music_signals {
            return Self::MusicGen;
        }

        if !is_consumer_vlm
            && (has_tag(&["text-to-image", "image-to-image"])
                || has_any_tok(&["flux", "diffusion", "sdxl", "imagen", "recraft", "midjourney", "firered", "riverflow", "inpaint", "inpainting"])
                || combined.contains("dall-e") || combined.contains("qwen-image") || combined.contains("qwen image")
                || combined.contains("z-image") || combined.contains("moss-image") || combined.contains("muse-image")
                || combined.contains("krea-2") || combined.contains("banana"))
        {
            return Self::ImageGen;
        }

        if has_tag(&["text-to-speech", "automatic-speech-recognition", "voice-conversion"])
            || has_any_tok(&["whisper", "moonshine", "tts", "stt", "asr", "bark", "kokoro", "chatterbox", "sovits", "orpheus", "parakeet", "voice", "speech"])
            || (has_tok("audio") && !has_any_tok(&["wan", "veo", "sora", "video"]))
        {
            return Self::AudioSpeech;
        }

        if is_consumer_vlm
            || has_tag(&["multimodal", "vision"])
            || has_any_tok(&["omni", "4o"])
            || combined.contains("minicpm-v")
            || combined.contains("gemini-1.5") || combined.contains("gemini-2.") || name_low.contains("gemini 2")
            || combined.contains("gemini-3") || name_low.contains("gemini 3")
        {
            return Self::Multimodal;
        }

        if has_any_tok(&["embedding", "embeddings", "embed", "bge", "gte", "rerank", "reranker"])
            || id_low.contains("bge-") || id_low.contains("nomic-embed")
        {
            return Self::Embedding;
        }

        Self::Text
    }
}
