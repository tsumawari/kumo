use std::path::Path;

pub const MAX_PDF_CHARS: usize = 12_000;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ParsedPdf {
    pub file_name: String,
    pub text: String,
    pub truncated: bool,
}

impl ParsedPdf {
    pub fn from_bytes(file_name: impl Into<String>, bytes: &[u8]) -> Result<Self, String> {
        let raw = pdf_extract::extract_text_from_mem(bytes)
            .map_err(|e| format!("failed to extract text from PDF: {e}"))?;
        Ok(Self::from_raw_text(file_name, &raw))
    }

    pub fn from_path(path: &Path) -> Result<Self, String> {
        let file_name = path
            .file_name()
            .and_then(|s| s.to_str())
            .unwrap_or("document.pdf")
            .to_string();
        let bytes =
            std::fs::read(path).map_err(|e| format!("failed reading {}: {e}", path.display()))?;
        Self::from_bytes(file_name, &bytes)
    }

    pub fn from_raw_text(file_name: impl Into<String>, raw: &str) -> Self {
        let mut cleaned = String::with_capacity(raw.len().min(MAX_PDF_CHARS + 64));
        let mut blank_run = 0usize;
        for line in raw.lines() {
            let trimmed = line.trim();
            if trimmed.is_empty() {
                blank_run += 1;
                if blank_run <= 1 && !cleaned.is_empty() {
                    cleaned.push('\n');
                }
            } else {
                blank_run = 0;
                if !cleaned.is_empty() {
                    cleaned.push('\n');
                }
                cleaned.push_str(trimmed);
            }
        }
        let mut truncated = false;
        let text: String = if cleaned.chars().count() > MAX_PDF_CHARS {
            truncated = true;
            cleaned.chars().take(MAX_PDF_CHARS).collect()
        } else {
            cleaned
        };
        Self {
            file_name: file_name.into(),
            text,
            truncated,
        }
    }

    pub fn to_llm_context(&self) -> String {
        let mut out = format!(
            "The file called \"{}\" is provided here for context, use it for more information:\n\n{}",
            self.file_name, self.text
        );
        if self.truncated {
            out.push_str("\n\n[Note: PDF text was truncated to fit mobile context limits.]");
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn collapses_blank_lines_and_truncates() {
        let parsed = ParsedPdf::from_raw_text("syllabus.pdf", "  Hello  \n\n\n\nWorld  ");
        assert_eq!(parsed.text, "Hello\n\nWorld");
        assert!(!parsed.truncated);
        assert!(parsed.to_llm_context().contains("syllabus.pdf"));

        let big = "a".repeat(MAX_PDF_CHARS + 50);
        let parsed_big = ParsedPdf::from_raw_text("big.pdf", &big);
        assert!(parsed_big.truncated);
        assert_eq!(parsed_big.text.chars().count(), MAX_PDF_CHARS);
    }
}
