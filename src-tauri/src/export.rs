use docx_rs::{Docx, Paragraph, Run};
use std::{fs, fs::File, path::PathBuf};

fn clean(s: &str) -> String {
    s.replace("**", "").replace('`', "")
}

fn write_docx(path: &PathBuf, md: &str) -> Result<(), String> {
    let mut docx = Docx::new();
    for line in md.lines() {
        let t = line.trim_end();
        if t.trim().is_empty() {
            continue;
        }
        let para = if let Some(h) = t.strip_prefix("### ") {
            Paragraph::new().add_run(Run::new().add_text(clean(h)).bold().size(24))
        } else if let Some(h) = t.strip_prefix("## ") {
            Paragraph::new().add_run(Run::new().add_text(clean(h)).bold().size(28))
        } else if let Some(h) = t.strip_prefix("# ") {
            Paragraph::new().add_run(Run::new().add_text(clean(h)).bold().size(36))
        } else if let Some(b) = t.strip_prefix("- ").or_else(|| t.strip_prefix("* ")) {
            Paragraph::new().add_run(Run::new().add_text(format!("• {}", clean(b))))
        } else {
            Paragraph::new().add_run(Run::new().add_text(clean(t)))
        };
        docx = docx.add_paragraph(para);
    }
    let file = File::create(path).map_err(|e| e.to_string())?;
    docx.build().pack(file).map_err(|e| e.to_string())
}

/// Exporta según la extensión elegida: .docx o texto (.md, .txt).
#[tauri::command]
pub fn export_minutes(path: String, content: String) -> Result<(), String> {
    let p = PathBuf::from(&path);
    let ext = p.extension().and_then(|e| e.to_str()).map(|e| e.to_lowercase());
    match ext.as_deref() {
        Some("docx") => write_docx(&p, &content),
        _ => fs::write(&p, content).map_err(|e| e.to_string()),
    }
}
