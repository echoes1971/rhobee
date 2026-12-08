use html2text::render::RichAnnotation;
use ratatui::{
    style::{Color, Modifier, Style},
    text::{Line, Span, Text},
};
use serde_json::Value;

use crate::api::Object;

pub(super) fn rendered_object_content(object: &Object) -> (Text<'static>, Option<String>) {
    let is_page = matches!(object.classname.as_str(), "DBPage" | "DBNews");
    let is_note = object.classname == "DBNote";
    let mut lines = Vec::new();
    let mut render_error = None;

    if is_page || is_note {
        lines.push(Line::from(Span::styled(
            object.name.clone(),
            Style::default()
                .fg(Color::Cyan)
                .add_modifier(Modifier::BOLD),
        )));
        lines.push(Line::default());
        append_multiline(&mut lines, &object.description);

        if is_page {
            let html = object
                .fields
                .get("html")
                .and_then(Value::as_str)
                .unwrap_or_default();
            if !html.is_empty() {
                let (html_text, error) = html_to_text(html, 100);
                lines.extend(html_text.lines);
                render_error = error;
            }
        }
    } else {
        lines.push(Line::from(format!("ID: {}", object.id)));
        lines.push(Line::from(format!("Type: {}", object.classname)));
        lines.push(Line::from(format!("Name: {}", object.name)));
        if !object.father_id.is_empty() {
            lines.push(Line::from(format!("Parent ID: {}", object.father_id)));
        }
        if !object.description.is_empty() {
            lines.push(Line::default());
            append_multiline(&mut lines, &object.description);
        }
        for (key, value) in &object.fields {
            lines.push(Line::from(format!("{key}: {}", display_value(value))));
        }
    }

    (Text::from(lines), render_error)
}

fn append_multiline(lines: &mut Vec<Line<'static>>, text: &str) {
    lines.extend(text.lines().map(|line| Line::from(line.to_string())));
}

fn display_value(value: &Value) -> String {
    match value {
        Value::String(value) => value.clone(),
        _ => value.to_string(),
    }
}

fn html_to_text(html: &str, width: usize) -> (Text<'static>, Option<String>) {
    match html2text::from_read_rich(html.as_bytes(), width) {
        Ok(lines) => {
            let lines = lines
                .into_iter()
                .map(|line| {
                    let plain = line
                        .tagged_strings()
                        .map(|segment| segment.s.as_str())
                        .collect::<String>();
                    let heading_prefix = markdown_heading_prefix_len(&plain);
                    let mut byte_offset = 0;
                    let spans = line
                        .tagged_strings()
                        .filter_map(|segment| {
                            let segment_start = byte_offset;
                            byte_offset += segment.s.len();
                            let skip = heading_prefix
                                .unwrap_or_default()
                                .saturating_sub(segment_start)
                                .min(segment.s.len());
                            if skip == segment.s.len() {
                                return None;
                            }
                            let mut style = rich_annotation_style(&segment.tag);
                            if heading_prefix.is_some() {
                                style = style.fg(Color::Cyan).add_modifier(Modifier::BOLD);
                            }
                            Some(Span::styled(segment.s[skip..].to_string(), style))
                        })
                        .collect::<Vec<_>>();
                    Line::from(spans)
                })
                .collect::<Vec<_>>();
            (Text::from(lines), None)
        }
        Err(error) => {
            let message = format!("Could not render HTML content: {error}");
            (Text::from(message.clone()), Some(message))
        }
    }
}

fn markdown_heading_prefix_len(line: &str) -> Option<usize> {
    let hashes = line.bytes().take_while(|byte| *byte == b'#').count();
    if (1..=6).contains(&hashes) && line.as_bytes().get(hashes) == Some(&b' ') {
        Some(hashes + 1)
    } else {
        None
    }
}

fn rich_annotation_style(annotations: &[RichAnnotation]) -> Style {
    let mut style = Style::default();
    for annotation in annotations {
        style = match annotation {
            RichAnnotation::Link(_) => style.fg(Color::Blue).add_modifier(Modifier::UNDERLINED),
            RichAnnotation::Image(_) => style.fg(Color::Yellow),
            RichAnnotation::Emphasis => style.add_modifier(Modifier::ITALIC),
            RichAnnotation::Strong => style.add_modifier(Modifier::BOLD),
            RichAnnotation::Strikeout => style.add_modifier(Modifier::CROSSED_OUT),
            RichAnnotation::Code | RichAnnotation::Preformat(_) => style.fg(Color::Yellow),
            RichAnnotation::Default
            | RichAnnotation::Colour(_)
            | RichAnnotation::BgColour(_)
            | _ => style,
        };
    }
    style
}

#[cfg(test)]
mod tests {
    use ratatui::style::Modifier;
    use serde_json::Value;

    use crate::api::Object;

    use super::rendered_object_content;

    #[test]
    fn page_content_renders_html_emphasis_without_markdown_markers() {
        let page = Object {
            id: "page-1".to_string(),
            name: "A title".to_string(),
            classname: "DBPage".to_string(),
            description: "First description line\nSecond description line".to_string(),
            fields: [(
                "html".to_string(),
                Value::String(
                    "<h2>Section title</h2><p><strong>Bold text</strong> and <em>emphasis</em></p>"
                        .to_string(),
                ),
            )]
            .into_iter()
            .collect(),
            ..Object::default()
        };
        let (content, error) = rendered_object_content(&page);
        let plain = content.to_string();

        assert!(error.is_none());
        assert!(plain.contains("A title"));
        assert!(plain.contains("First description line"));
        assert!(plain.contains("Second description line"));
        assert!(plain.contains("Section title"));
        assert!(plain.contains("Bold text"));
        assert!(!plain.contains("##"), "{plain:?}");
        assert!(!plain.contains("**"), "{plain:?}");
        let title_span = content
            .lines
            .iter()
            .flat_map(|line| &line.spans)
            .find(|span| span.content == "A title")
            .unwrap();
        assert!(title_span.style.add_modifier.contains(Modifier::BOLD));
        let bold_span = content
            .lines
            .iter()
            .flat_map(|line| &line.spans)
            .find(|span| span.content == "Bold text")
            .unwrap();
        assert!(bold_span.style.add_modifier.contains(Modifier::BOLD));
    }

    #[test]
    fn note_content_uses_title_and_multiline_description() {
        let note = Object {
            classname: "DBNote".to_string(),
            name: "Note title".to_string(),
            description: "First line\nSecond line".to_string(),
            ..Object::default()
        };
        let (content, error) = rendered_object_content(&note);
        let plain = content.to_string();

        assert!(error.is_none());
        assert!(plain.contains("Note title"));
        assert!(plain.contains("First line\nSecond line"));
    }
}
