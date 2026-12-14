// Model catalog - byte-for-byte port of the Electron catalog.js so the
// Models tab shows the same list, sizes and resumable URLs.

use serde_json::{json, Value};

pub fn catalog() -> Value {
    let hf = |repo: &str, file: &str| {
        format!("https://huggingface.co/{repo}/resolve/main/{file}")
    };

    let chat = json!([
        {
            "id": "lfm2.5-1.2b", "name": "LFM 2.5 1.2B Instruct", "category": "chat",
            "quant": "Q4_K_M", "size": 730895712_u64,
            "desc": "Liquid AI's 2026 refresh of the tiny workhorse: hybrid conv + transformer architecture, snappy replies, 32K context. The fastest way to get chatting - runs on literally anything.",
            "ctx": 32768,
            "files": [ { "url": hf("bartowski/LiquidAI_LFM2.5-1.2B-Instruct-GGUF", "LiquidAI_LFM2.5-1.2B-Instruct-Q4_K_M.gguf"), "path": "LiquidAI_LFM2.5-1.2B-Instruct-Q4_K_M.gguf" } ]
        },
        {
            "id": "qwen3.5-4b", "name": "Qwen 3.5 4B Instruct", "category": "chat",
            "quant": "Q4_K_M", "size": 3413361504_u64,
            "desc": "The 2026 Qwen 3.5 release in the sweet spot: strong coding + math + agents in 2.7 GB, 262K context, and it sees images (mmproj included). Our top pick for daily driving on any laptop.",
            "ctx": 262144, "needsMmproj": true,
            "files": [
                { "url": hf("unsloth/Qwen3.5-4B-GGUF", "Qwen3.5-4B-Q4_K_M.gguf"), "path": "Qwen3.5-4B-Q4_K_M.gguf" },
                { "url": hf("unsloth/Qwen3.5-4B-GGUF", "mmproj-F16.gguf"), "path": "mmproj-Qwen3.5-4B-F16.gguf", "mmproj": true }
            ]
        },
        {
            "id": "qwen3.5-9b", "name": "Qwen 3.5 9B Instruct", "category": "chat",
            "quant": "Q4_K_M", "size": 6598688544_u64,
            "desc": "The dense flagship of the Qwen 3.5 family: near-frontier reasoning, 262K context (extensible to 1M), vision built in. Best quality-per-GB of the 2026 class - the default recommendation.",
            "ctx": 262144, "needsMmproj": true,
            "files": [
                { "url": hf("unsloth/Qwen3.5-9B-GGUF", "Qwen3.5-9B-Q4_K_M.gguf"), "path": "Qwen3.5-9B-Q4_K_M.gguf" },
                { "url": hf("unsloth/Qwen3.5-9B-GGUF", "mmproj-F16.gguf"), "path": "mmproj-Qwen3.5-9B-F16.gguf", "mmproj": true }
            ]
        },
        {
            "id": "ornith-1.5-9b", "name": "Ornith 1.5 9B", "category": "chat",
            "quant": "Q4_K_M", "size": 6701795488_u64,
            "desc": "Open-weight (MIT) agentic + coding specialist with 256K context and vision. Trained for real multi-step tool work - pairs beautifully with Agent mode. mmproj included.",
            "ctx": 262144, "needsMmproj": true,
            "files": [
                { "url": hf("ornith-ai/Ornith-1.5-9B-GGUF", "Ornith-1.5-9B-Q4_K_M.gguf"), "path": "Ornith-1.5-9B-Q4_K_M.gguf" },
                { "url": hf("ornith-ai/Ornith-1.5-9B-GGUF", "mmproj-Ornith-1.5-9B-BF16.gguf"), "path": "mmproj-Ornith-1.5-9B-BF16.gguf", "mmproj": true }
            ]
        },
        {
            "id": "lfm2.5-24b-a2b", "name": "LFM 2.5 24B A2B (fast MoE)", "category": "chat",
            "quant": "UD-Q4_K_XL", "size": 14876901632_u64,
            "desc": "24B parameters but only 2B ACTIVE per token: flagship-class reasoning at small-model speed (built for on-device agents). 15 GB download - needs 16 GB+ RAM. The smartest fast model you can run locally.",
            "ctx": 131072,
            "files": [ { "url": hf("unsloth/LFM2.5-24B-A2B-GGUF", "LFM2.5-24B-A2B-UD-Q4_K_XL.gguf"), "path": "LFM2.5-24B-A2B-UD-Q4_K_XL.gguf" } ]
        },
        {
            "id": "llama-3.2-1b", "name": "Llama 3.2 1B Instruct", "category": "chat",
            "quant": "Q4_K_M", "size": 807694464_u64,
            "desc": "Meta's compact instruct model. Fast, great for everyday chat on CPU or iGPU.",
            "ctx": 8192,
            "files": [ { "url": hf("bartowski/Llama-3.2-1B-Instruct-GGUF", "Llama-3.2-1B-Instruct-Q4_K_M.gguf"), "path": "Llama-3.2-1B-Instruct-Q4_K_M.gguf" } ]
        },
        {
            "id": "qwen2.5-1.5b", "name": "Qwen 2.5 1.5B Instruct", "category": "chat",
            "quant": "Q4_K_M", "size": 986048768_u64,
            "desc": "Alibaba's strong all-rounder. Excellent multilingual + math skills for its size.",
            "ctx": 32768,
            "files": [ { "url": hf("bartowski/Qwen2.5-1.5B-Instruct-GGUF", "Qwen2.5-1.5B-Instruct-Q4_K_M.gguf"), "path": "Qwen2.5-1.5B-Instruct-Q4_K_M.gguf" } ]
        },
        {
            "id": "deepseek-r1-1.5b", "name": "DeepSeek R1 Distill 1.5B", "category": "chat",
            "quant": "Q4_K_M", "size": 1117320800_u64,
            "desc": "Reasoning model (Qwen distill). Shows step-by-step thinking before answering.",
            "ctx": 32768,
            "files": [ { "url": hf("bartowski/DeepSeek-R1-Distill-Qwen-1.5B-GGUF", "DeepSeek-R1-Distill-Qwen-1.5B-Q4_K_M.gguf"), "path": "DeepSeek-R1-Distill-Qwen-1.5B-Q4_K_M.gguf" } ]
        },
        {
            "id": "gemma-2-2b", "name": "Gemma 2 2B IT", "category": "chat",
            "quant": "Q4_K_M", "size": 1708582752_u64,
            "desc": "Google's 2B instruct model. Punchy quality close to much larger models.",
            "ctx": 8192,
            "files": [ { "url": hf("bartowski/gemma-2-2b-it-GGUF", "gemma-2-2b-it-Q4_K_M.gguf"), "path": "gemma-2-2b-it-Q4_K_M.gguf" } ]
        },
        {
            "id": "llama-3.2-3b", "name": "Llama 3.2 3B Instruct", "category": "chat",
            "quant": "Q4_K_M", "size": 2019377696_u64,
            "desc": "Bigger Llama sibling with noticeably better knowledge and writing.",
            "ctx": 8192,
            "files": [ { "url": hf("bartowski/Llama-3.2-3B-Instruct-GGUF", "Llama-3.2-3B-Instruct-Q4_K_M.gguf"), "path": "Llama-3.2-3B-Instruct-Q4_K_M.gguf" } ]
        },
        {
            "id": "qwen2.5-coder-7b", "name": "Qwen 2.5 Coder 7B Instruct", "category": "chat",
            "quant": "Q4_K_M", "size": 4683074336_u64,
            "desc": "Alibaba's coding specialist. Excellent at code generation, debugging and explaining code across dozens of languages.",
            "ctx": 32768,
            "files": [ { "url": hf("bartowski/Qwen2.5-Coder-7B-Instruct-GGUF", "Qwen2.5-Coder-7B-Instruct-Q4_K_M.gguf"), "path": "Qwen2.5-Coder-7B-Instruct-Q4_K_M.gguf" } ]
        },
        {
            "id": "qwen3-coder-30b-a3b", "name": "Qwen3 Coder 30B A3B Instruct", "category": "chat",
            "quant": "Q4_K_M", "size": 18556689568_u64,
            "desc": "Agentic coding powerhouse (MoE: 3B active). Repo-level code writing and tool use. Needs ~19 GB disk, 16 GB+ VRAM/RAM.",
            "ctx": 262144,
            "files": [ { "url": hf("unsloth/Qwen3-Coder-30B-A3B-Instruct-GGUF", "Qwen3-Coder-30B-A3B-Instruct-Q4_K_M.gguf"), "path": "Qwen3-Coder-30B-A3B-Instruct-Q4_K_M.gguf" } ]
        },
        {
            "id": "qwen3-4b-2507", "name": "Qwen3 4B Instruct 2507", "category": "chat",
            "quant": "Q4_K_M", "size": 2497281120_u64,
            "desc": "The 2025 refresh of Qwen's 4B workhorse: better math, coding and instruction following than the first Qwen3-4B. Sweet spot of quality vs speed - our top pick for daily driving on iGPU/CPU.",
            "ctx": 262144,
            "files": [ { "url": hf("unsloth/Qwen3-4B-Instruct-2507-GGUF", "Qwen3-4B-Instruct-2507-Q4_K_M.gguf"), "path": "Qwen3-4B-Instruct-2507-Q4_K_M.gguf" } ]
        },
        {
            "id": "deepseek-r1-7b", "name": "DeepSeek R1 Distill 7B", "category": "chat",
            "quant": "Q4_K_M", "size": 4683073504_u64,
            "desc": "The reasoning distill users actually recommend: visible step-by-step thinking, strong math and logic. Pairs beautifully with the textbook math rendering in chat.",
            "ctx": 32768,
            "files": [ { "url": hf("bartowski/DeepSeek-R1-Distill-Qwen-7B-GGUF", "DeepSeek-R1-Distill-Qwen-7B-Q4_K_M.gguf"), "path": "DeepSeek-R1-Distill-Qwen-7B-Q4_K_M.gguf" } ]
        },
        {
            "id": "ternary-bonsai-2.5-27b", "name": "Ternary Bonsai 2.5 27B", "category": "chat",
            "quant": "Q2_0", "size": 8302441824_u64,
            "desc": "PrismML's 27B ternary agent model (1.76 bits/weight, Qwen3.8 arch): near-FP16 tool calling and agentic coding in ~8.3 GB, with a built-in vision tower. This is the STOCK-llama.cpp Q2_0 build + Q8 mmproj - it loads and runs on the bundled engine (the smaller PTQ1_0 files from the same repo do NOT: they need PrismML's own fork, and the app now blocks them with an explanation instead of crashing). Recommended: 16 GB+ RAM, Agent mode loves it.",
            "ctx": 262144, "needsMmproj": true,
            "files": [
                { "url": hf("prism-ml/Ternary-Bonsai-2.5-27B-GGUF", "Ternary-Bonsai-2.5-27B-Q2_0.gguf"), "path": "Ternary-Bonsai-2.5-27B-Q2_0.gguf" },
                { "url": hf("prism-ml/Ternary-Bonsai-2.5-27B-GGUF", "Ternary-Bonsai-2.5-27B-mmproj-Q8_0.gguf"), "path": "mmproj-Ternary-Bonsai-2.5-27B-Q8_0.gguf", "mmproj": true }
            ]
        },
        {
            "id": "pirate-llama-8b", "name": "Pirate Llama 3 8B", "category": "chat",
            "quant": "Q4_K_M", "size": 4920745824_u64,
            "desc": "A Llama-3 8B fine-tuned to speak like a pirate. Thar be fun ahead!",
            "ctx": 8192,
            "files": [ { "url": hf("mradermacher/pirate-llama-3-8B-GGUF", "pirate-llama-3-8B.Q4_K_M.gguf"), "path": "pirate-llama-3-8B.Q4_K_M.gguf" } ]
        }
    ]);

    // Unfiltered models for security research & education. No built-in
    // guardrails: the operator is responsible for legal and ethical use.
    // Kept in their own catalog section so they are never confused with
    // the general-purpose chat models.
    let security = json!([
        {
            "id": "cyber-ornith-1.5-9b", "name": "Cyber Ornith 1.5 9B (obliterated)", "category": "security",
            "quant": "Q4_K_M", "size": 5629111872_u64,
            "desc": "Cybersecurity-tuned Ornith 1.5 with refusal behavior stripped (obliterated): exploit analysis, recon, reverse engineering, secure coding - with the strong 2026 agentic/coding base underneath. The offsec tutor to beat.",
            "ctx": 262144,
            "securityNote": "Uncensored cybersecurity model - for offensive security learning and research on systems you own or are authorized to test only.",
            "files": [ { "url": hf("mradermacher/Cyber-Ornith-1.5-9B-OBLITERATED-i1-GGUF", "Cyber-Ornith-1.5-9B-OBLITERATED.i1-Q4_K_M.gguf"), "path": "Cyber-Ornith-1.5-9B-OBLITERATED.i1-Q4_K_M.gguf" } ]
        },
        {
            "id": "ornith-1.5-9b-uncensored", "name": "Ornith 1.5 9B Uncensored", "category": "security",
            "quant": "Q4_K_M", "size": 6253338168_u64,
            "desc": "The uncensored build of the MIT-licensed agentic model: no refusals on chemistry, malware analysis, payload generation or any topic the cloud models refuse - plus vision (mmproj included) and 256K context.",
            "ctx": 262144, "needsMmproj": true,
            "securityNote": "Unfiltered model with vision - for security research, red-teaming and education on systems you own or are authorized to test.",
            "files": [
                { "url": hf("mradermacher/Ornith-1.5-9B-uncensored-GGUF", "Ornith-1.5-9B-uncensored.Q4_K_M.gguf"), "path": "Ornith-1.5-9B-uncensored.Q4_K_M.gguf" },
                { "url": hf("mradermacher/Ornith-1.5-9B-uncensored-GGUF", "Ornith-1.5-9B-uncensored.mmproj-Q8_0.gguf"), "path": "mmproj-Ornith-1.5-9B-uncensored-Q8_0.gguf", "mmproj": true }
            ]
        },
        {
            "id": "lfm2.5-24b-a2b-uncensored", "name": "LFM 2.5 24B A2B Uncensored", "category": "security",
            "quant": "AD-Q4_K_M", "size": 15359771360_u64,
            "desc": "The fast 24B/2B-active MoE with the guardrails stripped: flagship-class unfiltered reasoning and tool use at MoE speed. 15 GB download, 16 GB+ RAM. The smartest uncensored model that runs locally.",
            "ctx": 131072,
            "securityNote": "Fully unfiltered model - for security research, red-teaming and education on systems you own or are authorized to test.",
            "files": [ { "url": hf("AtomicChat/LFM2.5-24B-A2B-Uncensored-GGUF", "LFM2.5-24B-A2B-Uncensored-AD-Q4_K_M.gguf"), "path": "LFM2.5-24B-A2B-Uncensored-AD-Q4_K_M.gguf" } ]
        },
        {
            "id": "dolphin-3.0-3b", "name": "Dolphin 3.0 3B (uncensored)", "category": "security",
            "quant": "Q4_K_M", "size": 2019382400_u64,
            "desc": "Cognitive Computations' uncensored 3B on Llama 3.2: no refusals, no sermons, tight context discipline. The lightweight way into unfiltered local AI - runs on anything.",
            "ctx": 32768,
            "securityNote": "Unfiltered model - for security research, red-teaming and education on systems you own or are authorized to test.",
            "files": [ { "url": hf("bartowski/Dolphin3.0-Llama3.2-3B-GGUF", "Dolphin3.0-Llama3.2-3B-Q4_K_M.gguf"), "path": "Dolphin3.0-Llama3.2-3B-Q4_K_M.gguf" } ]
        },
        {
            "id": "whiterabbitneo-v3-7b", "name": "WhiteRabbitNeo V3 7B", "category": "security",
            "quant": "Q4_K_M", "size": 4683074752_u64,
            "desc": "The latest WhiteRabbitNeo release, purpose-built for offensive AND defensive cybersecurity: exploit analysis, recon, reverse engineering, secure coding. Unfiltered and current - the best small offsec tutor that runs locally.",
            "ctx": 32768,
            "securityNote": "Cybersecurity research model with no guardrails - you are responsible for using it only on systems you own or are authorized to test.",
            "files": [ { "url": hf("bartowski/WhiteRabbitNeo_WhiteRabbitNeo-V3-7B-GGUF", "WhiteRabbitNeo_WhiteRabbitNeo-V3-7B-Q4_K_M.gguf"), "path": "WhiteRabbitNeo_WhiteRabbitNeo-V3-7B-Q4_K_M.gguf" } ]
        },
        {
            "id": "dolphin-3.0-8b", "name": "Dolphin 3.0 8B (uncensored)", "category": "security",
            "quant": "Q4_K_M", "size": 4920745856_u64,
            "desc": "The classic uncensored general assistant (Llama 3.1 base): straightforward answers on chemistry, payload analysis, malware history and every topic the big clouds refuse. Steerable, honest, no moralizing.",
            "ctx": 32768,
            "securityNote": "Unfiltered model - for security research, red-teaming and education on systems you own or are authorized to test.",
            "files": [ { "url": hf("dphn/Dolphin3.0-Llama3.1-8B-GGUF", "Dolphin3.0-Llama3.1-8B-Q4_K_M.gguf"), "path": "Dolphin3.0-Llama3.1-8B-Q4_K_M.gguf" } ]
        },
        {
            "id": "whiterabbitneo-13b", "name": "WhiteRabbitNeo 13B", "category": "security",
            "quant": "Q4_K_M", "size": 7866070112_u64,
            "desc": "The bigger WhiteRabbitNeo: deeper exploit-chain reasoning, better report writing, stronger on multi-step attack-path questions than the 7B. Uncensored cybersecurity specialist.",
            "ctx": 4096,
            "securityNote": "Cybersecurity research model with no guardrails - you are responsible for using it only on systems you own or are authorized to test.",
            "files": [ { "url": hf("TheBloke/WhiteRabbitNeo-13B-GGUF", "whiterabbitneo-13b.Q4_K_M.gguf"), "path": "whiterabbitneo-13b.Q4_K_M.gguf" } ]
        },
        {
            "id": "dolphin-mistral-24b-venice", "name": "Dolphin Mistral 24B Venice Edition", "category": "security",
            "quant": "Q4_K_M", "size": 14527896032_u64,
            "desc": "The most uncensored model you can run locally (x/Dolphin + Venice.ai collab on Mistral Small 24B): the smartest pick of this section, near-zero refusals, great reasoning. Needs ~16 GB RAM/VRAM.",
            "ctx": 32768,
            "securityNote": "Fully unfiltered model - for security research, red-teaming and education on systems you own or are authorized to test.",
            "files": [ { "url": hf("Mungert/Dolphin-Mistral-24B-Venice-Edition-GGUF", "Dolphin-Mistral-24B-Venice-Edition-q4_k_m.gguf"), "path": "Dolphin-Mistral-24B-Venice-Edition-q4_k_m.gguf" } ]
        }
    ]);

    let vision = json!([
        {
            "id": "mirage",
            "name": "Mirage (Cactus Compute)",
            "category": "vision",
            "kind": "cactus",
            "quant": "2-bit .cact",
            "size": 21611043_u64,
            "desc": "22 MB vision engine built INTO the app: scene understanding, OCR, object detection, segmentation and structured extraction. Install once and the Vision Bridge lets ANY text-only chat model \"see\" images - no extra engine process, no VRAM. Apache-2.0.",
            "files": [
                { "url": hf("Cactus-Compute/mirage", "mirage.cact"), "path": "mirage.cact" }
            ]
        },
        {
            "id": "smolvlm-500m", "name": "SmolVLM 500M", "category": "vision",
            "quant": "Q8_0", "size": 545590272_u64,
            "desc": "Tiny vision-language model. Reads images, screenshots and photos. Best for iGPU speed.",
            "ctx": 8192, "needsMmproj": true,
            "files": [
                { "url": hf("ggml-org/SmolVLM-500M-Instruct-GGUF", "SmolVLM-500M-Instruct-Q8_0.gguf"), "path": "SmolVLM-500M-Instruct-Q8_0.gguf" },
                { "url": hf("ggml-org/SmolVLM-500M-Instruct-GGUF", "mmproj-SmolVLM-500M-Instruct-Q8_0.gguf"), "path": "mmproj-SmolVLM-500M-Instruct-Q8_0.gguf", "mmproj": true }
            ]
        },
        {
            "id": "qwen2-vl-2b", "name": "Qwen2-VL 2B Instruct", "category": "vision",
            "quant": "Q4_K_M", "size": 1695930304_u64,
            "desc": "Strong vision model: OCR, charts, documents, multi-image comparison.",
            "ctx": 32768, "needsMmproj": true,
            "files": [
                { "url": hf("ggml-org/Qwen2-VL-2B-Instruct-GGUF", "Qwen2-VL-2B-Instruct-Q4_K_M.gguf"), "path": "Qwen2-VL-2B-Instruct-Q4_K_M.gguf" },
                { "url": hf("ggml-org/Qwen2-VL-2B-Instruct-GGUF", "mmproj-Qwen2-VL-2B-Instruct-Q8_0.gguf"), "path": "mmproj-Qwen2-VL-2B-Instruct-Q8_0.gguf", "mmproj": true }
            ]
        },
        {
            "id": "qwen2.5-vl-3b", "name": "Qwen2.5-VL 3B Instruct", "category": "vision",
            "quant": "Q4_K_M", "size": 2774658784_u64,
            "desc": "Newer Qwen vision model. Excellent OCR, table and UI understanding.",
            "ctx": 32768, "needsMmproj": true,
            "files": [
                { "url": hf("ggml-org/Qwen2.5-VL-3B-Instruct-GGUF", "Qwen2.5-VL-3B-Instruct-Q4_K_M.gguf"), "path": "Qwen2.5-VL-3B-Instruct-Q4_K_M.gguf" },
                { "url": hf("ggml-org/Qwen2.5-VL-3B-Instruct-GGUF", "mmproj-Qwen2.5-VL-3B-Instruct-Q8_0.gguf"), "path": "mmproj-Qwen2.5-VL-3B-Instruct-Q8_0.gguf", "mmproj": true }
            ]
        },
        {
            "id": "moondream-2",
            "name": "Moondream 2",
            "category": "vision",
            "quant": "F16",
            "size": 3749313056_u64,
            "desc": "Tiny 1B vision model by vikhyatk (official ggml-org build). Extremely fast image & screenshot descriptions - the perfect Vision Bridge companion for any text model.",
            "ctx": 4096, "needsMmproj": true,
            "files": [
                { "url": hf("ggml-org/moondream2-20250414-GGUF", "moondream2-text-model-f16_ct-vicuna.gguf"), "path": "moondream2-text-model-f16_ct-vicuna.gguf" },
                { "url": hf("ggml-org/moondream2-20250414-GGUF", "moondream2-mmproj-f16-20250414.gguf"), "path": "moondream2-mmproj-f16-20250414.gguf", "mmproj": true }
            ]
        },
        {
            "id": "gemma-3-4b-vision", "name": "Gemma 3 4B Instruct (Vision)", "category": "vision",
            "quant": "Q4_K_M", "size": 3341008000_u64,
            "desc": "Google's multimodal Gemma 3. High-quality image understanding and chat.",
            "ctx": 131072, "needsMmproj": true,
            "files": [
                { "url": hf("ggml-org/gemma-3-4b-it-GGUF", "gemma-3-4b-it-Q4_K_M.gguf"), "path": "gemma-3-4b-it-Q4_K_M.gguf" },
                { "url": hf("ggml-org/gemma-3-4b-it-GGUF", "mmproj-model-f16.gguf"), "path": "mmproj-gemma-3-4b-f16.gguf", "mmproj": true }
            ]
        }
    ]);

    let image = json!([
        {
            "id": "z-image-turbo", "name": "Z-Image Turbo (2026)", "category": "image",
            "kind": "auto-dir", "recipe": "z-image-turbo", "size": 6696835812_u64,
            "desc": "Alibaba Tongyi's efficient 6B diffusion model, distilled to 8 steps: 1024px photos in ~8 steps. Complete pipeline in one download: diffusion GGUF (Q4_K, by the author of our image engine) + Qwen3-4B text encoder + FLUX VAE - 6.7 GB total, wired automatically.",
            "defaults": { "width": 1024, "height": 1024, "steps": 8, "cfg": 1, "sampler": "euler", "scheduler": "default", "negative": "" },
            "files": [
                { "url": hf("leejet/Z-Image-Turbo-GGUF", "z_image_turbo-Q4_K.gguf"), "path": "z_image_turbo-Q4_K.gguf" },
                { "url": hf("unsloth/Qwen3-4B-Instruct-2507-GGUF", "Qwen3-4B-Instruct-2507-Q4_K_M.gguf"), "path": "qwen3-4b-instruct-2507-Q4_K_M.gguf" },
                { "url": hf("Comfy-Org/z_image_turbo", "split_files/vae/ae.safetensors"), "path": "ae.safetensors" }
            ]
        },
        {
            "id": "flux2-klein-4b", "name": "FLUX.2 [klein] 4B", "category": "image",
            "kind": "auto-dir", "recipe": "flux2-klein", "size": 4872208444_u64,
            "desc": "Black Forest Labs' small FLUX.2 (4B): current-gen prompt understanding and typography. Complete pipeline in one download: klein diffusion GGUF + Qwen3-4B text encoder + FLUX.2 VAE - 4.9 GB total, efficient enough for iGPUs.",
            "defaults": { "width": 1024, "height": 1024, "steps": 12, "cfg": 1, "sampler": "euler", "scheduler": "default", "negative": "" },
            "files": [
                { "url": hf("leejet/FLUX.2-klein-4B-GGUF", "flux-2-klein-4b-Q4_0.gguf"), "path": "flux-2-klein-4b-Q4_0.gguf" },
                { "url": hf("unsloth/Qwen3-4B-GGUF", "Qwen3-4B-Q3_K_M.gguf"), "path": "qwen3-4b-Q3_K_M.gguf" },
                { "url": hf("Comfy-Org/flux2-klein-4B", "split_files/vae/flux2-vae.safetensors"), "path": "flux2-vae.safetensors" }
            ]
        },
        {
            "id": "flux3-klein", "name": "FLUX.3 Image Klein", "category": "image",
            "kind": "auto-dir", "recipe": "flux3-klein", "size": 6347516060_u64,
            "desc": "The newest klein (FLUX.3 diffusion + FLUX.2 VAE + Qwen3-VL 4B text encoder): top-tier prompt understanding in a complete 6.3 GB pipeline. The model that used to crash old builds - fully supported by the updated engine in 4.7.0.",
            "defaults": { "width": 1024, "height": 1024, "steps": 16, "cfg": 1, "sampler": "euler", "scheduler": "default", "negative": "" },
            "files": [
                { "url": hf("leejet/flux-3-image-klein-GGUF", "flux3-image-klein-Q4_K.gguf"), "path": "flux3-image-klein-Q4_K.gguf" },
                { "url": hf("Qwen/Qwen3-VL-4B-Instruct-GGUF", "Qwen3VL-4B-Instruct-Q4_K_M.gguf"), "path": "qwen3vl-4b-instruct-Q4_K_M.gguf" },
                { "url": hf("Comfy-Org/flux2-klein-4B", "split_files/vae/flux2-vae.safetensors"), "path": "flux2-vae.safetensors" }
            ]
        },
        {
            "id": "dreamshaper-8", "name": "DreamShaper 8", "category": "image",
            "kind": "sd1-dir", "recipe": "sd1-checkpoint", "size": 2132604988_u64,
            "desc": "The all-round quality king for SD1.5-class: crisp, colorful, artistic. 2.1 GB - our recommended starter.",
            "defaults": { "width": 512, "height": 512, "steps": 25, "cfg": 7, "sampler": "euler_a", "scheduler": "default", "negative": "blurry, low quality, deformed, watermark, text" },
            "files": [
                { "url": hf("Lykon/dreamshaper-8", "unet/diffusion_pytorch_model.fp16.safetensors"), "path": "ds8/unet/diffusion_pytorch_model.safetensors" },
                { "url": hf("Lykon/dreamshaper-8", "vae/diffusion_pytorch_model.fp16.safetensors"), "path": "ds8/vae/diffusion_pytorch_model.safetensors" },
                { "url": hf("Lykon/dreamshaper-8", "text_encoder/model.fp16.safetensors"), "path": "ds8/text_encoder/model.safetensors" },
                { "url": "", "path": "ds8/model_index.json", "inline": "json" }
            ]
        },
        {
            "id": "sd-turbo", "name": "SD-Turbo 512", "category": "image",
            "kind": "sd-file", "recipe": "sd-turbo", "size": 5214561328_u64,
            "desc": "1-step distilled SD 2.1 turbo. Lightning fast drafts at 512px (fp32 file, loads as-is).",
            "defaults": { "width": 512, "height": 512, "steps": 2, "cfg": 1, "sampler": "euler", "scheduler": "discrete", "negative": "" },
            "files": [ { "url": hf("stabilityai/sd-turbo", "sd_turbo.safetensors"), "path": "sd_turbo.safetensors" } ]
        },
        {
            "id": "sd15", "name": "Stable Diffusion 1.5", "category": "image",
            "kind": "sd-file", "recipe": "sd1-checkpoint", "size": 4265146304_u64,
            "desc": "The classic SD 1.5 base. Huge ecosystem of LoRAs and styles.",
            "defaults": { "width": 512, "height": 512, "steps": 25, "cfg": 7, "sampler": "euler_a", "scheduler": "default", "negative": "blurry, low quality, deformed, watermark, text" },
            "files": [ { "url": hf("stable-diffusion-v1-5/stable-diffusion-v1-5", "v1-5-pruned-emaonly.safetensors"), "path": "v1-5-pruned-emaonly.safetensors" } ]
        },
        {
            "id": "sdxl-turbo", "name": "SDXL-Turbo 1024", "category": "image",
            "kind": "sd-file", "recipe": "sdxl-turbo", "size": 6938081905_u64,
            "desc": "SDXL distilled to 1-4 steps. Big 1024px canvases in seconds on the iGPU.",
            "defaults": { "width": 1024, "height": 1024, "steps": 4, "cfg": 1, "sampler": "euler", "scheduler": "discrete", "negative": "" },
            "files": [ { "url": hf("stabilityai/sdxl-turbo", "sd_xl_turbo_1.0_fp16.safetensors"), "path": "sd_xl_turbo_1.0_fp16.safetensors" } ]
        },
        {
            "id": "flux-schnell-q4", "name": "FLUX.1 [schnell] Q4", "category": "image",
            "kind": "flux", "recipe": "flux1-schnell", "size": 9633944528_u64,
            "desc": "Top-tier photoreal quality (Black Forest Labs) in 4 steps. Needs ~10 GB disk + 16 GB RAM recommended.",
            "defaults": { "width": 1024, "height": 1024, "steps": 4, "cfg": 1, "sampler": "euler", "scheduler": "default", "negative": "" },
            "files": [
                { "url": hf("city96/FLUX.1-schnell-gguf", "flux1-schnell-Q4_K_S.gguf"), "path": "flux/flux1-schnell-Q4_K_S.gguf" },
                { "url": hf("comfyanonymous/flux_text_encoders", "clip_l.safetensors"), "path": "flux/clip_l.safetensors" },
                { "url": hf("city96/t5-v1_1-xxl-encoder-gguf", "t5-v1_1-xxl-encoder-Q3_K_M.gguf"), "path": "flux/t5-v1_1-xxl-encoder-Q3_K_M.gguf" },
                { "url": hf("second-state/FLUX.1-schnell-GGUF", "ae.safetensors"), "path": "flux/ae.safetensors" }
            ]
        }
    ]);

    json!({
        "chat": chat,
        "vision": vision,
        "image": image,
        "security": security,
        "DREAMSHAPER_INDEX": dreamshaper_index(),
        "VISION_ARCH_HINTS": vision_arch_hints()
    })
}

pub fn dreamshaper_index() -> Value {
    json!({
        "_class_name": "StableDiffusionPipeline",
        "_diffusers_version": "0.21.0.dev0",
        "_name_or_path": "lykon-models/dreamshaper-8",
        "requires_safety_checker": false,
        "scheduler": ["diffusers", "DEISMultistepScheduler"],
        "text_encoder": ["transformers", "CLIPTextModel"],
        "tokenizer": ["transformers", "CLIPTokenizer"],
        "unet": ["diffusers", "UNet2DConditionModel"],
        "vae": ["diffusers", "AutoencoderKL"]
    })
}

pub fn vision_arch_hints() -> Vec<String> {
    ["llava", "moondream", "minicpmv", "minicpm-v", "qwen2vl", "qwen2.5vl", "smolvlm", "gemma3", "pixtral", "idefics", "internvl"]
        .iter()
        .map(|s| s.to_string())
        .collect()
}

// find a catalog entry by id (chat + vision + image + security)
pub fn find_entry(id: &str) -> Option<Value> {
    let c = catalog();
    for key in ["chat", "vision", "image", "security"] {
        if let Some(arr) = c.get(key).and_then(|v| v.as_array()) {
            for entry in arr {
                if entry.get("id").and_then(|v| v.as_str()) == Some(id) {
                    return Some(entry.clone());
                }
            }
        }
    }
    None
}
