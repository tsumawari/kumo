//! PDF-to-text parser for injecting imported chat PDFs directly into Kumo's context.

use std::path::Path;

/// Keeps extracted PDF context comfortably within Basalt's 16k token window.
const MAX_PDF_CHARS: usize = 12_000;

#[derive(Clone, Debug)]
pub struct ParsedPdf {
    pub filename: String,
    pub text: String,
    pub truncated: bool,
}

impl ParsedPdf {
    /// Extracts and normalizes text from a PDF file on disk.
    pub fn from_path(path: &Path) -> Result<Self, String> {
        let filename = path
            .file_name()
            .and_then(|s| s.to_str())
            .unwrap_or("document.pdf")
            .to_string();

        let raw = pdf_extract::extract_text(path)
            .map_err(|e| format!("failed to parse PDF \"{filename}\": {e}"))?;

        Ok(Self::from_raw_text(filename, &raw))
    }

    /// Normalizes extracted text and enforces `MAX_PDF_CHARS`.
    pub fn from_raw_text(filename: impl Into<String>, raw: &str) -> Self {
        let normalized = normalize_whitespace(raw);
        let mut truncated = false;
        let text = if normalized.chars().count() > MAX_PDF_CHARS {
            truncated = true;
            normalized.chars().take(MAX_PDF_CHARS).collect()
        } else {
            normalized
        };

        Self {
            filename: filename.into(),
            text,
            truncated,
        }
    }

    /// Formats the parsed PDF content for silent injection into the LLM context.
    pub fn to_llm_context(&self) -> String {
        let suffix = if self.truncated {
            "\n\n[Note: file content was truncated to fit context limits.]"
        } else {
            ""
        };
        format!(
            "The file called \"{}\" is provided here for context, use it for more information:\n\n{}{}",
            self.filename, self.text, suffix
        )
    }
}

fn normalize_whitespace(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    let mut blank_lines = 0usize;
    for line in input.lines() {
        let trimmed = line.trim();
        if trimmed.is_empty() {
            blank_lines += 1;
            if blank_lines <= 1 && !out.is_empty() {
                out.push('\n');
            }
        } else {
            blank_lines = 0;
            if !out.is_empty() {
                out.push('\n');
            }
            out.push_str(trimmed);
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn formats_context_and_normalizes_whitespace() {
        let pdf = ParsedPdf::from_raw_text(
            "syllabus.pdf",
            "  CS 101   \n\n\n\nAssignment 1 due Jan 10, 2027 at 23:59  \n",
        );
        assert!(!pdf.truncated);
        assert_eq!(
            pdf.text,
            "CS 101\n\nAssignment 1 due Jan 10, 2027 at 23:59"
        );
        let ctx = pdf.to_llm_context();
        assert!(ctx.starts_with(
            "The file called \"syllabus.pdf\" is provided here for context, use it for more information:"
        ));
        assert!(ctx.contains("Assignment 1 due Jan 10, 2027 at 23:59"));
    }

    #[test]
    fn truncates_oversized_pdf_text() {
        let big = "a".repeat(MAX_PDF_CHARS + 500);
        let pdf = ParsedPdf::from_raw_text("huge.pdf", &big);
        assert!(pdf.truncated);
        assert_eq!(pdf.text.chars().count(), MAX_PDF_CHARS);
        assert!(pdf.to_llm_context().contains("truncated"));
    }
}
