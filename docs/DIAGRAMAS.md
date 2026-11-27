# Diagramas de MinutasAI

Los diagramas están en Mermaid. Se ven en GitHub, GitLab, Obsidian, VS Code (con extensión de Mermaid) y en mermaid.live.

## Arquitectura

```mermaid
flowchart TB
    subgraph App["App de escritorio Tauri 2"]
        direction TB
        subgraph FE["Frontend: React + Vite + TypeScript"]
            UI["UI: Grabar · Transcribir · Minuta · Ajustes"]
        end
        subgraph BE["Backend Rust (núcleo de Tauri)"]
            direction LR
            CAP["Captura<br/>cpal loopback"]
            CONV["Conversión<br/>ffmpeg sidecar"]
            ASR["Transcripción<br/>whisper-rs local"]
            LLM["Cliente LLM<br/>API compatible con OpenAI"]
            ROL["Skills de rol<br/>archivos .md"]
            EXP["Exportar<br/>MD · DOCX"]
            STO["Almacén<br/>archivos + settings.json + keyring"]
        end
        UI -- "invoke / eventos" --> BE
    end
    ASR -. "descarga de modelos" .-> HF["Hugging Face<br/>modelos ggml"]
    LLM --> PROV["LLM gratuito<br/>Groq · Gemini · OpenRouter · Ollama"]
    ASR -. "opcional (backlog)" .-> CLOUD["Whisper en la nube<br/>Groq · Hugging Face · OpenAI"]
```

## Flujo de datos: de la captura a la minuta

```mermaid
flowchart TD
    A["Fuente de audio"] --> A1["Grabar audio del sistema<br/>(loopback a WAV)"]
    A --> A2["Importar audio o video"]
    A1 --> B["ffmpeg: WAV 16 kHz mono"]
    A2 --> B
    B --> C["Whisper local<br/>(modelo ggml)"]
    C --> D["Transcripción<br/>.txt + .srt + segmentos"]
    D --> E["Elegir o editar rol<br/>(skill .md)"]
    E --> F{"¿Texto largo?"}
    F -- "No" --> H["LLM gratuito<br/>prompt del rol + transcripción"]
    F -- "Sí" --> G["Dividir en fragmentos<br/>y resumir cada uno"]
    G --> H2["LLM: consolidar notas<br/>con el prompt del rol"]
    H --> I["Minuta"]
    H2 --> I
    I --> J["Editar y exportar<br/>MD · DOCX · imprimir a PDF"]
```
