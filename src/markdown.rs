use gtk4::prelude::*;
use gtk4::{TextBuffer, TextTag};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StyledSpan {
    pub text: String,
    pub bold: bool,
    pub italic: bool,
}

/// Convert a sequence of styled spans to Markdown, splitting around newlines so
/// emphasis markers remain valid per line.
pub fn spans_to_markdown(spans: &[StyledSpan]) -> String {
    let mut out = String::new();
    let mut cur_bold = false;
    let mut cur_italic = false;

    let close_markers = |out: &mut String, bold: &mut bool, italic: &mut bool| {
        if *bold && *italic {
            out.push_str("***");
        } else if *bold {
            out.push_str("**");
        } else if *italic {
            out.push('*');
        }
        *bold = false;
        *italic = false;
    };

    let open_markers = |out: &mut String, bold: bool, italic: bool| {
        if bold && italic {
            out.push_str("***");
        } else if bold {
            out.push_str("**");
        } else if italic {
            out.push('*');
        }
    };

    for span in spans {
        for ch in span.text.chars() {
            if ch == '\n' {
                close_markers(&mut out, &mut cur_bold, &mut cur_italic);
                out.push('\n');
                continue;
            }
            if span.bold != cur_bold || span.italic != cur_italic {
                close_markers(&mut out, &mut cur_bold, &mut cur_italic);
                open_markers(&mut out, span.bold, span.italic);
                cur_bold = span.bold;
                cur_italic = span.italic;
            }
            out.push(ch);
        }
    }

    close_markers(&mut out, &mut cur_bold, &mut cur_italic);
    out
}

/// Parse simple inline Markdown (`***...***`, `**...**`, `*...*`) into styled spans.
pub fn parse_markdown_to_spans(input: &str) -> Vec<StyledSpan> {
    let chars: Vec<char> = input.chars().collect();
    let len = chars.len();
    let mut i = 0;
    let mut bold = false;
    let mut italic = false;
    let mut spans: Vec<StyledSpan> = Vec::new();
    let mut current = String::new();

    let flush = |spans: &mut Vec<StyledSpan>, current: &mut String, b: bool, it: bool| {
        if !current.is_empty() {
            spans.push(StyledSpan {
                text: std::mem::take(current),
                bold: b,
                italic: it,
            });
        }
    };

    while i < len {
        if chars[i] == '\n' {
            flush(&mut spans, &mut current, bold, italic);
            bold = false;
            italic = false;
            spans.push(StyledSpan {
                text: "\n".to_string(),
                bold: false,
                italic: false,
            });
            i += 1;
            continue;
        }

        if chars[i] == '*' {
            // Count consecutive '*'
            let mut count = 0;
            while i + count < len && chars[i + count] == '*' {
                count += 1;
            }
            if count == 3 {
                flush(&mut spans, &mut current, bold, italic);
                if bold && italic {
                    bold = false;
                    italic = false;
                } else {
                    bold = true;
                    italic = true;
                }
                i += 3;
                continue;
            } else if count == 2 {
                flush(&mut spans, &mut current, bold, italic);
                bold = !bold;
                i += 2;
                continue;
            } else if count == 1 {
                flush(&mut spans, &mut current, bold, italic);
                italic = !italic;
                i += 1;
                continue;
            }
        }

        current.push(chars[i]);
        i += 1;
    }

    flush(&mut spans, &mut current, bold, italic);
    spans
}

pub fn buffer_to_plain_text(buffer: &TextBuffer) -> String {
    let start = buffer.start_iter();
    let end = buffer.end_iter();
    buffer.text(&start, &end, true).to_string()
}

pub fn buffer_to_markdown(buffer: &TextBuffer, bold_tag: &TextTag, italic_tag: &TextTag) -> String {
    let mut spans: Vec<StyledSpan> = Vec::new();
    let mut iter = buffer.start_iter();
    let end = buffer.end_iter();

    let mut current_text = String::new();
    let mut current_bold = false;
    let mut current_italic = false;
    let mut has_started = false;

    while iter < end {
        let ch = iter.char();
        let is_bold = iter.has_tag(bold_tag);
        let is_italic = iter.has_tag(italic_tag);

        if !has_started {
            current_bold = is_bold;
            current_italic = is_italic;
            has_started = true;
        } else if is_bold != current_bold || is_italic != current_italic {
            spans.push(StyledSpan {
                text: std::mem::take(&mut current_text),
                bold: current_bold,
                italic: current_italic,
            });
            current_bold = is_bold;
            current_italic = is_italic;
        }

        current_text.push(ch);
        if !iter.forward_char() {
            break;
        }
    }

    if !current_text.is_empty() {
        spans.push(StyledSpan {
            text: current_text,
            bold: current_bold,
            italic: current_italic,
        });
    }

    spans_to_markdown(&spans)
}

pub fn load_markdown_into_buffer(
    buffer: &TextBuffer,
    content: &str,
    bold_tag: &TextTag,
    italic_tag: &TextTag,
) {
    buffer.set_text("");
    let spans = parse_markdown_to_spans(content);
    let mut iter = buffer.end_iter();

    for span in spans {
        let start_offset = iter.offset();
        buffer.insert(&mut iter, &span.text);
        let start_iter = buffer.iter_at_offset(start_offset);
        if span.bold {
            buffer.apply_tag(bold_tag, &start_iter, &iter);
        }
        if span.italic {
            buffer.apply_tag(italic_tag, &start_iter, &iter);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn roundtrip_bold_italic() {
        let md = "Hola **mundo** y *cursiva* y ***ambos***\nNueva **línea**";
        let spans = parse_markdown_to_spans(md);
        let out = spans_to_markdown(&spans);
        assert_eq!(out, md);
    }

    #[test]
    fn plain_text_unchanged() {
        let md = "Solo texto normal\nSegunda línea";
        let spans = parse_markdown_to_spans(md);
        assert_eq!(spans_to_markdown(&spans), md);
    }
}
