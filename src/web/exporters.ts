/**
 * Exportación de minutas desde el navegador.
 *
 * - **MD**: descarga directa del texto.
 * - **PDF**: se genera en el cliente con jsPDF (mismo texto, sin pasar por
 *   ningún servidor). Usa las fuentes estándar Helvetica, que cubren los
 *   acentos y la ñ del español; los emoji quedan fuera de lugar.
 * - **DOCX**: se genera con la librería `docx` (Word), también en cliente.
 *
 * Las librerías se cargan bajo demanda: quien solo guarda un MD no se
 * descarga ni el PDF ni el Word.
 */
import type { TextRun as DocxTextRun } from "docx";

function fileName(path: string): string {
  return path.split(/[\\/]/).pop() || "minuta";
}

function download(name: string, blob: Blob): void {
  const url = URL.createObjectURL(blob);
  const a = document.createElement("a");
  a.href = url;
  a.download = name;
  a.click();
  URL.revokeObjectURL(url);
}

/** Punto de entrada: elige el formato por la extensión del path. */
export async function exportMinutes(path: string, content: string): Promise<null> {
  const name = fileName(path);
  if (/\.md$/i.test(path)) {
    download(name, new Blob([content], { type: "text/markdown;charset=utf-8" }));
    return null;
  }
  if (/\.pdf$/i.test(path)) {
    await exportPdf(name, content);
    return null;
  }
  if (/\.docx$/i.test(path)) {
    await exportDocx(name, content);
    return null;
  }
  throw new Error(`demo_only_export: ${name.split(".").pop() ?? ""}`);
}

// ---------------------------------------------------------------------------
// PDF (jsPDF)
// ---------------------------------------------------------------------------

type PdfLine = { text: string; size: number; bold: boolean; bullet: boolean; rule: boolean };

/** Traduce el Markdown de la minuta a líneas con estilo para el PDF. */
function pdfLayout(markdown: string): PdfLine[] {
  const strip = (t: string) =>
    t
      .replace(/\*\*([^*]+)\*\*/g, "$1")
      .replace(/_([^_]+)_/g, "$1")
      .replace(/`([^`]+)`/g, "$1");

  const out: PdfLine[] = [];
  for (const raw of markdown.split("\n")) {
    const line = raw.trimEnd();
    if (!line.trim()) {
      out.push({ text: "", size: 11, bold: false, bullet: false, rule: false });
      continue;
    }
    if (/^---+\s*$/.test(line)) {
      out.push({ text: "", size: 11, bold: false, bullet: false, rule: true });
      continue;
    }
    const heading = /^(#{1,6})\s+(.*)$/.exec(line);
    if (heading) {
      const level = heading[1].length;
      out.push({
        text: strip(heading[2]),
        size: level === 1 ? 17 : level === 2 ? 14 : 12,
        bold: true,
        bullet: false,
        rule: false,
      });
      continue;
    }
    const bullet = /^\s*[-*]\s+(.*)$/.exec(line);
    if (bullet) {
      out.push({ text: `• ${strip(bullet[1])}`, size: 11, bold: false, bullet: true, rule: false });
      continue;
    }
    out.push({ text: strip(line.replace(/^>\s?/, "")), size: 11, bold: false, bullet: false, rule: false });
  }
  return out;
}

async function exportPdf(name: string, markdown: string): Promise<void> {
  const mod = (await import("jspdf")) as Record<string, any>;
  const jsPDF = mod.jsPDF ?? mod.default;
  const doc = new jsPDF({ unit: "mm", format: "a4" });

  const margin = 18;
  const right = 210 - margin;
  const bottom = 281;
  const lineH = (size: number) => size * 0.51 + 1.4;
  let y = margin;

  const newPageIfFull = (needed: number) => {
    if (y + needed > bottom) {
      doc.addPage();
      y = margin;
    }
  };

  for (const line of pdfLayout(markdown)) {
    if (line.rule) {
      newPageIfFull(6);
      y += 2;
      doc.setDrawColor(170);
      doc.line(margin, y, right, y);
      y += 4;
      continue;
    }
    if (!line.text) {
      y += 3;
      continue;
    }
    const h = lineH(line.size);
    newPageIfFull(h);
    doc.setFont("helvetica", line.bold ? "bold" : "normal");
    doc.setFontSize(line.size);
    const wrapped: string[] = doc.splitTextToSize(line.text, right - margin - (line.bullet ? 4 : 0));
    for (const piece of wrapped) {
      newPageIfFull(h);
      doc.text(piece, margin + (line.bullet ? 4 : 0), y);
      y += h;
    }
    y += line.size >= 14 ? 2 : 1.2;
  }

  doc.save(name);
}

// ---------------------------------------------------------------------------
// DOCX (librería `docx`)
// ---------------------------------------------------------------------------

async function exportDocx(name: string, markdown: string): Promise<void> {
  const mod = (await import("docx")) as Record<string, any>;
  const { Document, Packer, Paragraph, TextRun, HeadingLevel, AlignmentType } = mod;

  const runs = (text: string): DocxTextRun[] => {
    const out: DocxTextRun[] = [];
    const re = /(\*\*[^*]+\*\*|_[^_]+_)/g;
    let last = 0;
    let m: RegExpExecArray | null;
    while ((m = re.exec(text)) !== null) {
      if (m.index > last) out.push(new TextRun({ text: text.slice(last, m.index) }));
      const token = m[0];
      if (token.startsWith("**")) out.push(new TextRun({ text: token.slice(2, -2), bold: true }));
      else out.push(new TextRun({ text: token.slice(1, -1), italics: true }));
      last = m.index + token.length;
    }
    if (last < text.length) out.push(new TextRun({ text: text.slice(last) }));
    return out.length > 0 ? out : [new TextRun({ text })];
  };

  const children: any[] = [];
  for (const raw of markdown.split("\n")) {
    const line = raw.trimEnd();
    if (!line.trim()) continue;
    if (/^---+\s*$/.test(line)) continue;
    const heading = /^(#{1,6})\s+(.*)$/.exec(line);
    if (heading) {
      const level = heading[1].length;
      const style =
        level === 1
          ? HeadingLevel.HEADING_1
          : level === 2
            ? HeadingLevel.HEADING_2
            : HeadingLevel.HEADING_3;
      children.push(new Paragraph({ heading: style, children: runs(heading[2]) }));
      continue;
    }
    const bullet = /^\s*[-*]\s+(.*)$/.exec(line);
    if (bullet) {
      children.push(new Paragraph({ bullet: { level: 0 }, children: runs(bullet[1]) }));
      continue;
    }
    children.push(
      new Paragraph({
        children: runs(line.replace(/^>\s?/, "")),
        alignment: AlignmentType.LEFT,
        spacing: { after: 120 },
      }),
    );
  }

  const doc = new Document({ sections: [{ children }] });
  const blob = await Packer.toBlob(doc);
  download(name, blob);
}
