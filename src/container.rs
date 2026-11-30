use std::io::{Cursor, Read, Write};

use zip::write::SimpleFileOptions;
use zip::{ZipArchive, ZipWriter};

use crate::document::PriDocument;
use crate::error::{PriError, Result};

/// A parsed `.pri` file: the ZIP container plus the [`PriDocument`] found
/// inside it.
///
/// `.pri` files are a ZIP archive holding exactly one entry — the actual
/// PriMus score stream — whose name is historically the same as the outer
/// file (minus/plus the `.pri` extension quirks PriMus itself produces). That
/// entry name is preserved here and reused on write.
#[derive(Clone, Debug)]
pub struct PriFile {
    pub entry_name: String,
    pub document: PriDocument,
}

impl PriFile {
    /// Parse a `.pri` file already loaded into memory. Works in `wasm32`
    /// targets (no filesystem access required).
    pub fn from_bytes(data: &[u8]) -> Result<Self> {
        let mut archive = ZipArchive::new(Cursor::new(data))?;
        if archive.len() != 1 {
            return Err(PriError::UnexpectedEntryCount(archive.len()));
        }
        let mut entry = archive.by_index(0)?;
        let entry_name = entry.name()?.to_string();
        let mut inner = Vec::with_capacity(entry.size() as usize);
        entry.read_to_end(&mut inner)?;

        Ok(PriFile {
            entry_name,
            document: PriDocument::from_bytes(&inner),
        })
    }

    /// Serialize back to the bytes of a `.pri` file (a ZIP container holding
    /// the single re-serialized entry, deflate-compressed).
    ///
    /// The inner entry's bytes are byte-identical to the original when
    /// nothing was edited, but the outer ZIP bytes will generally differ from
    /// the original file (different deflate encoder, and non-ASCII entry
    /// names get re-flagged as UTF-8) while remaining a valid archive that
    /// unzips to the same content.
    pub fn to_bytes(&self) -> Result<Vec<u8>> {
        let inner = self.document.to_bytes();
        let mut writer = ZipWriter::new(Cursor::new(Vec::new()));
        let options =
            SimpleFileOptions::default().compression_method(zip::CompressionMethod::Deflated);
        writer.start_file(&self.entry_name, options)?;
        writer.write_all(&inner)?;
        let cursor = writer.finish()?;
        Ok(cursor.into_inner())
    }

    #[cfg(not(target_family = "wasm"))]
    pub fn open(path: impl AsRef<std::path::Path>) -> Result<Self> {
        let data = std::fs::read(path)?;
        Self::from_bytes(&data)
    }

    #[cfg(not(target_family = "wasm"))]
    pub fn save(&self, path: impl AsRef<std::path::Path>) -> Result<()> {
        std::fs::write(path, self.to_bytes()?)?;
        Ok(())
    }
}
