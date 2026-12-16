use anyhow::Result;
use pdfium_render::prelude::*;
use std::path::Path;

pub struct PdfTools(Pdfium);

pub struct Meta {
    pub title: Option<String>,
    pub author: Option<String>,
}

impl PdfTools {
    pub fn new() -> Result<Self> {
        let bindings = Pdfium::bind_to_library(
            Pdfium::pdfium_platform_library_name_at_path("./lib/"),
        )?;
        Ok(Self(Pdfium::new(bindings)))
    }

    pub fn open(&self, path: &Path) -> Result<PdfDocument<'_>> {
        Ok(self.0.load_pdf_from_file(path, None)?)
    }

    pub fn render_cover(&self, pdf: &Path, out: &Path) -> Result<()> {
        let doc = self.0.load_pdf_from_file(pdf, None)?;
        let page = doc.pages().get(0)?;
        let bitmap = page.render_with_config(&PdfRenderConfig::new().set_target_width(400))?;
        let img = bitmap.as_image()?;
        img.save(out)?;
        Ok(())
    }

    pub fn metadata(&self, pdf: &Path) -> Result<Meta> {
        let doc = self.0.load_pdf_from_file(pdf, None)?;
        let m = doc.metadata();
        let get = |t| {
            m.get(t)
                .map(|v| v.value().trim().to_string())
                .filter(|s| !s.is_empty())
        };
        Ok(Meta {
            title: get(PdfDocumentMetadataTagType::Title),
            author: get(PdfDocumentMetadataTagType::Author),
        })
    }
}
