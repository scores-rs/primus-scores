//! The document header: title, header texts, fonts and paragraph styles.

use super::*;

impl PriDocument {
    /// The document's title field (`None` if it isn't found). For all
    /// header texts see [`PriDocument::header_texts`].
    pub fn title(&self) -> Option<String> {
        self.layout.title.map(|i| self.str_at(i))
    }

    /// Set the title field; does nothing if it isn't found. Text is stored
    /// as Windows-1252.
    pub fn set_title(&mut self, text: impl Into<String>) {
        if let Some(i) = self.layout.title {
            self.set_text_at(i, text);
        }
    }

    /// The font names of the `GUIS` font table, in stored order.
    pub fn font_names(&self) -> Vec<String> {
        self.layout.fonts.iter().map(|&i| self.str_at(i)).collect()
    }

    /// Number of paragraph styles in the `GUIS` table.
    pub fn style_count(&self) -> usize {
        self.layout.styles.len()
    }

    /// Style `index`'s internal id. `None` if there is no such style.
    pub fn style_id(&self, index: usize) -> Option<String> {
        self.layout.styles.get(index).map(|s| self.str_at(s.id))
    }

    /// Style `index`'s native-language display name.
    pub fn style_native_name(&self, index: usize) -> Option<String> {
        self.layout
            .styles
            .get(index)
            .map(|s| self.str_at(s.native_name))
    }

    /// Style `index`'s English display name.
    pub fn style_english_name(&self, index: usize) -> Option<String> {
        self.layout
            .styles
            .get(index)
            .map(|s| self.str_at(s.english_name))
    }

    /// The name of the font style `index` uses.
    pub fn style_font_name(&self, index: usize) -> Option<String> {
        self.layout
            .styles
            .get(index)
            .map(|s| self.str_at(s.font_name))
    }

    /// Rename style `index` (native name). `false` if there is no such
    /// style.
    pub fn set_style_native_name(&mut self, index: usize, text: impl Into<String>) -> bool {
        let Some(i) = self.layout.styles.get(index).map(|s| s.native_name) else {
            return false;
        };
        self.set_text_at(i, text);
        true
    }

    /// Rename style `index` (English name). `false` if there is no such
    /// style.
    pub fn set_style_english_name(&mut self, index: usize, text: impl Into<String>) -> bool {
        let Some(i) = self.layout.styles.get(index).map(|s| s.english_name) else {
            return false;
        };
        self.set_text_at(i, text);
        true
    }

    /// The document's (first piece's) header texts — title, subtitle,
    /// composer, lyricist, copyright (see [`crate::measures::HeaderTexts`]).
    /// `None` if they aren't found where expected.
    pub fn header_texts(&self) -> Option<crate::measures::HeaderTexts> {
        let (start, end) = self.score_vobj_range()?;
        crate::measures::vobj_header_texts(&self.raw_range(start, end))
    }

    /// Piece `piece`'s header texts (title, composer, ...; see
    /// [`PriDocument::header_texts`] for the first piece's). `None` if the
    /// piece doesn't exist or its texts aren't found.
    pub fn piece_header_texts(&self, piece: usize) -> Option<crate::measures::HeaderTexts> {
        let (start, end) = self.pieces().into_iter().nth(piece)?.vobj?;
        crate::measures::vobj_header_texts(&self.raw_range(start, end))
    }

    /// Replace the document's (first piece's) header texts; `None` leaves
    /// a slot empty, and a new text is placed where PriMus Free's
    /// "Titeltexte" dialog puts it. Errors, changing nothing, if they
    /// aren't found or a text isn't Windows-1252 or exceeds 255 bytes.
    pub fn set_header_texts(&mut self, texts: &crate::measures::HeaderTexts) -> crate::Result<()> {
        let (start, end) = self
            .score_vobj_range()
            .ok_or(crate::PriError::TagNotFound { tag: tag::VOBJ })?;
        let body = crate::measures::with_vobj_header_texts(&self.raw_range(start, end), texts)
            .ok_or_else(|| {
                crate::PriError::InvalidScore(format!("header texts not writable: {texts:?}"))
            })?;
        self.replace_score_vobj(&body)
            .ok_or(crate::PriError::TagNotFound { tag: tag::VOBJ })
    }
}
