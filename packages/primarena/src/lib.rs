use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::OnceLock;
use tokenizers::Tokenizer;

// ── model registry ────────────────────────────────────────────────────────

#[derive(Debug, Clone)]
struct ModelEntry {
    /// Human label for reports.
    label: &'static str,
    /// Backend: "tiktoken" uses tiktoken-rs (offline-capable after first fetch).
    /// "hf" downloads tokenizer.json from HuggingFace.
    backend: &'static str,
    /// tiktoken factory variant name, or HF repo id.
    id: &'static str,
}

fn models() -> &'static HashMap<&'static str, ModelEntry> {
    static MODELS: OnceLock<HashMap<&str, ModelEntry>> = OnceLock::new();
    MODELS.get_or_init(|| {
        HashMap::from([
            // ── OpenAI · tiktoken backend ──
            (
                "gpt4",
                ModelEntry { label: "gpt4", backend: "tiktoken", id: "cl100k_base" },
            ),
            (
                "gpt4-turbo",
                ModelEntry { label: "gpt4-turbo", backend: "tiktoken", id: "cl100k_base" },
            ),
            (
                "gpt4o",
                ModelEntry { label: "gpt4o", backend: "tiktoken", id: "o200k_base" },
            ),
            (
                "gpt35-turbo",
                ModelEntry { label: "gpt35-turbo", backend: "tiktoken", id: "cl100k_base" },
            ),
            // ── HuggingFace tokenizer backend ──
            (
                "llama3",
                ModelEntry {
                    label: "llama3",
                    backend: "hf",
                    id: "NousResearch/Meta-Llama-3.1-8B-Instruct",
                },
            ),
            (
                "llama3.2",
                ModelEntry {
                    label: "llama3.2",
                    backend: "hf",
                    id: "meta-llama/Llama-3.2-1B-Instruct",
                },
            ),
            (
                "mistral",
                ModelEntry {
                    label: "mistral",
                    backend: "hf",
                    id: "mistralai/Mistral-7B-Instruct-v0.3",
                },
            ),
            (
                "gemma2",
                ModelEntry {
                    label: "gemma2",
                    backend: "hf",
                    id: "google/gemma-2-2b",
                },
            ),
            (
                "qwen2.5",
                ModelEntry {
                    label: "qwen2.5",
                    backend: "hf",
                    id: "Qwen/Qwen2.5-0.5B-Instruct",
                },
            ),
        ])
    })
}

pub fn list_presets() -> Vec<&'static str> {
    let mut names: Vec<&str> = models().keys().copied().collect();
    names.sort();
    names
}

// ── token counting ────────────────────────────────────────────────────────

/// A tokenizer that can count tokens in text.
enum TokenCounter {
    Tiktoken(tiktoken_rs::CoreBPE),
    Hf(Tokenizer),
}

impl TokenCounter {
    fn count(&self, text: &str) -> anyhow::Result<usize> {
        match self {
            TokenCounter::Tiktoken(bpe) => {
                Ok(bpe.encode_ordinary(text).len())
            }
            TokenCounter::Hf(tokenizer) => {
                let encoding = tokenizer
                    .encode(text, false)
                    .map_err(|e| anyhow::anyhow!("tokenization failed: {e}"))?;
                Ok(encoding.len())
            }
        }
    }
}

/// Resolve a model name to a TokenCounter.
///
/// Resolution order:
/// 1. Known preset name (e.g. "gpt4", "llama3")
/// 2. Path to a local tokenizer.json file
/// 3. HuggingFace repo id (downloads + caches)
fn resolve_tokenizer(model_or_path: &str) -> anyhow::Result<(String, TokenCounter)> {
    // 1 — known preset
    if let Some(entry) = models().get(model_or_path) {
        let counter = match entry.backend {
            "tiktoken" => {
                let bpe = tiktoken_by_name(entry.id)?;
                TokenCounter::Tiktoken(bpe)
            }
            "hf" => {
                let tok = load_hf_tokenizer(entry.id)?;
                TokenCounter::Hf(tok)
            }
            other => anyhow::bail!("unknown backend `{other}` for model `{model_or_path}`"),
        };
        return Ok((entry.label.to_string(), counter));
    }

    // 2 — local file
    let p = Path::new(model_or_path);
    if p.is_file() {
        let tok = Tokenizer::from_file(p)
            .map_err(|e| anyhow::anyhow!("failed to load tokenizer from {}: {e}", p.display()))?;
        return Ok((model_or_path.to_string(), TokenCounter::Hf(tok)));
    }

    // 3 — treat as HF repo id
    let tok = load_hf_tokenizer(model_or_path)?;
    Ok((model_or_path.to_string(), TokenCounter::Hf(tok)))
}

// ── tiktoken backend ──────────────────────────────────────────────────────

fn tiktoken_by_name(name: &str) -> anyhow::Result<tiktoken_rs::CoreBPE> {
    match name {
        "cl100k_base" => Ok(tiktoken_rs::cl100k_base()?),
        "o200k_base" => Ok(tiktoken_rs::o200k_base()?),
        "p50k_base" => Ok(tiktoken_rs::p50k_base()?),
        "p50k_edit" => Ok(tiktoken_rs::p50k_edit()?),
        "r50k_base" => Ok(tiktoken_rs::r50k_base()?),
        _ => anyhow::bail!("unknown tiktoken model: {name}"),
    }
}

// ── HuggingFace backend ───────────────────────────────────────────────────

fn cache_dir() -> PathBuf {
    dirs::cache_dir()
        .unwrap_or_else(|| PathBuf::from("."))
        .join("primarena")
        .join("tokenizers")
}

fn load_hf_tokenizer(repo_id: &str) -> anyhow::Result<Tokenizer> {
    let cache = cache_dir();
    let safe_name = repo_id.replace('/', "--");
    let cached_path = cache.join(&safe_name).join("tokenizer.json");

    if cached_path.exists() {
        return Tokenizer::from_file(&cached_path).map_err(|e| {
            anyhow::anyhow!("failed to load cached tokenizer {}: {e}", cached_path.display())
        });
    }

    eprintln!("downloading tokenizer for {repo_id} ...");
    eprintln!("(first use only — cached at {})", cache.display());

    let api = hf_hub::api::sync::Api::new()
        .map_err(|e| anyhow::anyhow!("failed to initialize HuggingFace API: {e}"))?;
    let repo = api.model(repo_id.to_string());
    let path = repo
        .get("tokenizer.json")
        .map_err(|e| anyhow::anyhow!(
            "failed to download tokenizer.json for {repo_id}: {e}\n\
             hint: try a tiktoken-backed model (gpt4, gpt4o) or pass a local tokenizer.json with --model"
        ))?;

    if let Some(parent) = cached_path.parent() {
        std::fs::create_dir_all(parent)
            .map_err(|e| anyhow::anyhow!("failed to create cache dir {}: {e}", parent.display()))?;
    }
    std::fs::copy(&path, &cached_path)
        .map_err(|e| anyhow::anyhow!("failed to cache tokenizer to {}: {e}", cached_path.display()))?;

    Tokenizer::from_file(&path)
        .map_err(|e| anyhow::anyhow!("failed to load tokenizer from {}: {e}", path.display()))
}

// ── public API ────────────────────────────────────────────────────────────

pub struct CompareResult {
    pub model_name: String,
    pub json_tokens: usize,
    pub prim_tokens: usize,
}

impl CompareResult {
    pub fn smaller_format(&self) -> &str {
        if self.prim_tokens < self.json_tokens {
            "prim"
        } else if self.json_tokens < self.prim_tokens {
            "json"
        } else {
            "tie"
        }
    }

    pub fn reduction_pct(&self) -> f64 {
        let larger = self.json_tokens.max(self.prim_tokens) as f64;
        let smaller = self.json_tokens.min(self.prim_tokens) as f64;
        if larger == 0.0 {
            return 0.0;
        }
        ((larger - smaller) / larger) * 100.0
    }

    pub fn reduction_tokens(&self) -> usize {
        self.json_tokens.max(self.prim_tokens) - self.json_tokens.min(self.prim_tokens)
    }

    pub fn format_report(&self) -> String {
        format!(
            "{}: .json use {} | .prim use {} | {} reduce {:.1}% | reduce {} tokens",
            self.model_name,
            self.json_tokens,
            self.prim_tokens,
            self.smaller_format(),
            self.reduction_pct(),
            self.reduction_tokens(),
        )
    }
}

pub fn compare_files(
    model: &str,
    json_path: &Path,
    prim_path: &Path,
) -> anyhow::Result<CompareResult> {
    let (model_name, tokenizer) = resolve_tokenizer(model)?;

    let json_text = std::fs::read_to_string(json_path)
        .map_err(|e| anyhow::anyhow!("failed to read {}: {e}", json_path.display()))?;
    let prim_text = std::fs::read_to_string(prim_path)
        .map_err(|e| anyhow::anyhow!("failed to read {}: {e}", prim_path.display()))?;

    let json_tokens = tokenizer.count(&json_text)?;
    let prim_tokens = tokenizer.count(&prim_text)?;

    Ok(CompareResult { model_name, json_tokens, prim_tokens })
}
