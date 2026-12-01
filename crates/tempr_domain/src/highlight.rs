//! Highlight vocabulary shared by the editor (which classifies syntax) and
//! themes (which colour each class).

/// Highlight classes — the vocabulary of `queries/highlights.scm`.
///
/// Lives in the domain so a theme (`tempr_plugin::theme`) can size its colour
/// table by `COUNT` without depending on the editor (D41); `tempr_editor`
/// re-exports it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum HighlightKind {
    Keyword,
    KeywordOperator,
    String,
    Number,
    Boolean,
    Comment,
    FunctionCall,
    Type,
    Variable,
    Field,
    Parameter,
    Operator,
    Punctuation,
    /// A capture the query defines but Tempr does not style specially.
    Other,
}

impl HighlightKind {
    /// Number of kinds: the length of a per-theme colour table.
    pub const COUNT: usize = 14;

    /// Every kind, in `index` order.
    pub const ALL: [Self; Self::COUNT] = [
        Self::Keyword,
        Self::KeywordOperator,
        Self::String,
        Self::Number,
        Self::Boolean,
        Self::Comment,
        Self::FunctionCall,
        Self::Type,
        Self::Variable,
        Self::Field,
        Self::Parameter,
        Self::Operator,
        Self::Punctuation,
        Self::Other,
    ];

    /// Position in a colour table. Exhaustive: a new variant fails to compile
    /// here until it has a slot, and the test below fails until `COUNT` and
    /// `ALL` follow.
    pub const fn index(self) -> usize {
        match self {
            Self::Keyword => 0,
            Self::KeywordOperator => 1,
            Self::String => 2,
            Self::Number => 3,
            Self::Boolean => 4,
            Self::Comment => 5,
            Self::FunctionCall => 6,
            Self::Type => 7,
            Self::Variable => 8,
            Self::Field => 9,
            Self::Parameter => 10,
            Self::Operator => 11,
            Self::Punctuation => 12,
            Self::Other => 13,
        }
    }

    /// Map a capture name from `highlights.scm` to a kind.
    pub fn from_capture(name: &str) -> Self {
        match name {
            "keyword" | "conditional" | "attribute" | "storageclass" => Self::Keyword,
            "keyword.operator" => Self::KeywordOperator,
            "string" => Self::String,
            "number" | "float" => Self::Number,
            "boolean" => Self::Boolean,
            "comment" => Self::Comment,
            "function.call" => Self::FunctionCall,
            "type" | "type.builtin" | "type.qualifier" => Self::Type,
            "variable" => Self::Variable,
            "field" => Self::Field,
            "parameter" => Self::Parameter,
            "operator" => Self::Operator,
            "punctuation.delimiter" | "punctuation.bracket" => Self::Punctuation,
            _ => Self::Other,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::HighlightKind;

    #[test]
    fn all_lists_every_kind_once_in_index_order() {
        assert_eq!(HighlightKind::ALL.len(), HighlightKind::COUNT);
        for (i, kind) in HighlightKind::ALL.iter().enumerate() {
            assert_eq!(kind.index(), i, "{kind:?} is out of order in ALL");
        }
    }

    #[test]
    fn captures_map_to_the_expected_kinds() {
        assert_eq!(
            HighlightKind::from_capture("keyword"),
            HighlightKind::Keyword
        );
        assert_eq!(HighlightKind::from_capture("float"), HighlightKind::Number);
        assert_eq!(HighlightKind::from_capture("nope"), HighlightKind::Other);
    }
}
