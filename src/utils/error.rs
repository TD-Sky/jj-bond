use bytestring::ByteString;
use miette::{MietteError, SourceCode, SourceSpan, SpanContents};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SharedSource(pub ByteString);

impl SourceCode for SharedSource {
    fn read_span<'a>(
        &'a self,
        span: &SourceSpan,
        context_lines_before: usize,
        context_lines_after: usize,
    ) -> Result<Box<dyn SpanContents<'a> + 'a>, MietteError> {
        SourceCode::read_span(
            self.0.as_str(),
            span,
            context_lines_before,
            context_lines_after,
        )
    }
}
