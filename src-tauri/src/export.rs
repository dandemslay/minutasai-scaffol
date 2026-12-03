use docx_rs::{Docx, Paragraph, Run};
use genpdfi::{
    elements::{Paragraph as PdfParagraph, UnorderedList},
    fonts::{FontData, FontFamily},
    style::Style,
    subsetting::subset_font_with_mapping,
    Document, Element, SimplePageDecorator,
};
use std::{
    fs,
    fs::File,
    path::{Path, PathBuf},
    sync::Arc,
};

use crate::errors::{self, FONT_NOT_FOUND};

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

/// Familias TTF presentes en toda instalación de Windows 10/11
/// (regular, bold, italic, bold italic). Se embeben en el PDF.
const FONT_FAMILIES: [[&str; 4]; 2] = [
    ["segoeui.ttf", "segoeuib.ttf", "segoeuii.ttf", "segoeuiz.ttf"],
    ["arial.ttf", "arialbd.ttf", "ariali.ttf", "arialbi.ttf"],
];

/// Carga una familia TTF de Windows embebiendo en el PDF solo los glifos
/// usados en `text` (sin subconjunto cada fuente pesa ~800 KB y el PDF
/// superaría los 3 MB). Si el subconjunto falla, embebe la fuente completa.
fn load_font_family(text: &str) -> Result<FontFamily<FontData>, String> {
    let windir = std::env::var("WINDIR").unwrap_or_else(|_| "C:\\Windows".to_string());
    let dir = Path::new(&windir).join("Fonts");
    for files in FONT_FAMILIES {
        let load = |f: &str| -> Option<FontData> {
            let bytes = fs::read(dir.join(f)).ok()?;
            match subset_font_with_mapping(&bytes, text) {
                Ok(subset) => FontData::new_with_subset(
                    Arc::new(bytes),
                    Arc::new(subset.data),
                    subset.glyph_id_map,
                )
                .ok(),
                Err(_) => FontData::new(bytes, None).ok(),
            }
        };
        if let (Some(regular), Some(bold), Some(italic), Some(bold_italic)) =
            (load(files[0]), load(files[1]), load(files[2]), load(files[3]))
        {
            return Ok(FontFamily {
                regular,
                bold,
                italic,
                bold_italic,
            });
        }
    }
    Err(errors::err(
        FONT_NOT_FOUND,
        "No se encontró una fuente (Segoe UI o Arial) en C:\\Windows\\Fonts",
    ))
}

/// Genera el PDF directamente con la app (sin pasar por Imprimir → PDF).
fn write_pdf(path: &PathBuf, md: &str) -> Result<(), String> {
    // Todos los caracteres que aparecerán: el texto, la viñeta de las listas
    // y dígitos por si el decorador de página añade numeración.
    let used: String = format!("{md}–•0123456789");
    let mut doc = Document::new(load_font_family(&used)?);
    doc.set_title("Minuta");
    let mut decorator = SimplePageDecorator::new();
    decorator.set_margins(15);
    doc.set_page_decorator(decorator);

    let mut list: Option<UnorderedList> = None;
    for line in md.lines() {
        let t = line.trim_end();
        if t.trim().is_empty() {
            continue;
        }
        // Los puntos seguidos se agrupan en una sola lista con viñetas.
        if let Some(b) = t.strip_prefix("- ").or_else(|| t.strip_prefix("* ")) {
            let item = PdfParagraph::new(clean(b));
            match list {
                Some(ref mut l) => l.push(item),
                None => list = Some(UnorderedList::new().element(item)),
            }
            continue;
        }
        if let Some(l) = list.take() {
            doc.push(l);
        }
        if let Some(h) = t.strip_prefix("### ") {
            doc.push(PdfParagraph::new(clean(h)).styled(Style::new().bold().with_font_size(14)));
        } else if let Some(h) = t.strip_prefix("## ") {
            doc.push(PdfParagraph::new(clean(h)).styled(Style::new().bold().with_font_size(18)));
        } else if let Some(h) = t.strip_prefix("# ") {
            doc.push(PdfParagraph::new(clean(h)).styled(Style::new().bold().with_font_size(22)));
        } else {
            doc.push(PdfParagraph::new(clean(t)));
        }
    }
    if let Some(l) = list.take() {
        doc.push(l);
    }
    doc.render_to_file(path).map_err(|e| e.to_string())
}

/// Exporta según la extensión elegida: .docx, .pdf o texto (.md, .txt).
#[tauri::command]
pub fn export_minutes(path: String, content: String) -> Result<(), String> {
    let p = PathBuf::from(&path);
    let ext = p.extension().and_then(|e| e.to_str()).map(|e| e.to_lowercase());
    match ext.as_deref() {
        Some("docx") => write_docx(&p, &content),
        Some("pdf") => write_pdf(&p, &content),
        _ => fs::write(&p, content).map_err(|e| e.to_string()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn write_pdf_genera_un_archivo_pdf() {
        let dir = std::env::temp_dir().join("minutasai-export-test");
        fs::create_dir_all(&dir).unwrap();
        let path = dir.join("minuta.pdf");
        let md = "# Título de la minuta\n\n## Sección uno\n\n- punto uno\n- punto dos\ntexto con acentos: áéíóúñ y signos ¿¡?\n\n### Subsección\n\nPárrafo normal con **negrita** y `código`.\n";
        write_pdf(&path, md).expect("write_pdf debe generar el PDF");
        let bytes = fs::read(&path).unwrap();
        assert!(bytes.starts_with(b"%PDF"), "debe empezar con %PDF");
        assert!(bytes.len() < 500_000, "el subconjunto debe mantenerlo pequeño");
        if std::env::var("KEEP_PDF").is_err() {
            let _ = fs::remove_file(&path);
        }
    }
}
