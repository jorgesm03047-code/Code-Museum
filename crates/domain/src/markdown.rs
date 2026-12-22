/// Strips raw HTML tags and script-like constructs from repository README
/// content and caps its length so arbitrary repository markup cannot execute.
pub fn sanitize_readme(raw: &str, max_chars: usize) -> String {
    let mut cleaned = String::with_capacity(raw.len().min(max_chars));
    let mut in_tag = false;
    let mut char_count = 0usize;

    for ch in raw.chars() {
        if char_count >= max_chars {
            break;
        }
        match ch {
            '<' => {
                in_tag = true;
            }
            '>' if in_tag => {
                in_tag = false;
            }
            _ if !in_tag => {
                cleaned.push(ch);
                char_count += 1;
            }
            _ => {}
        }
    }

    cleaned.trim().to_string()
}

/// Renders a safe, escaped subset of Markdown (headings, lists, fenced code blocks,
/// paragraphs) into HTML without ever passing raw HTML through.
pub fn render_safe_markdown_html(raw: &str) -> String {
    let sanitized = sanitize_readme(raw, 24_000);
    let mut html = String::new();
    let mut in_code_block = false;
    let mut in_list = false;

    for line in sanitized.lines() {
        let trimmed = line.trim();
        if trimmed.starts_with("```") {
            if in_list {
                html.push_str("</ul>");
                in_list = false;
            }
            if in_code_block {
                html.push_str("</code></pre>");
                in_code_block = false;
            } else {
                html.push_str("<pre class=\"readme-code\"><code>");
                in_code_block = true;
            }
            continue;
        }

        if in_code_block {
            html.push_str(&escape_html(line));
            html.push('\n');
            continue;
        }

        if trimmed.is_empty() {
            if in_list {
                html.push_str("</ul>");
                in_list = false;
            }
            continue;
        }

        if let Some(rest) = trimmed.strip_prefix("### ") {
            close_list(&mut html, &mut in_list);
            html.push_str("<h4>");
            html.push_str(&format_inline(rest));
            html.push_str("</h4>");
        } else if let Some(rest) = trimmed.strip_prefix("## ") {
            close_list(&mut html, &mut in_list);
            html.push_str("<h3>");
            html.push_str(&format_inline(rest));
            html.push_str("</h3>");
        } else if let Some(rest) = trimmed.strip_prefix("# ") {
            close_list(&mut html, &mut in_list);
            html.push_str("<h2>");
            html.push_str(&format_inline(rest));
            html.push_str("</h2>");
        } else if let Some(rest) = trimmed
            .strip_prefix("- ")
            .or_else(|| trimmed.strip_prefix("* "))
        {
            if !in_list {
                html.push_str("<ul>");
                in_list = true;
            }
            html.push_str("<li>");
            html.push_str(&format_inline(rest));
            html.push_str("</li>");
        } else {
            close_list(&mut html, &mut in_list);
            html.push_str("<p>");
            html.push_str(&format_inline(trimmed));
            html.push_str("</p>");
        }
    }

    if in_list {
        html.push_str("</ul>");
    }
    if in_code_block {
        html.push_str("</code></pre>");
    }

    html
}

fn close_list(html: &mut String, in_list: &mut bool) {
    if *in_list {
        html.push_str("</ul>");
        *in_list = false;
    }
}

fn escape_html(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    for ch in input.chars() {
        match ch {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&#39;"),
            _ => out.push(ch),
        }
    }
    out
}

fn format_inline(input: &str) -> String {
    let escaped = escape_html(input);
    let mut out = String::with_capacity(escaped.len());
    let mut in_code = false;

    for ch in escaped.chars() {
        if ch == '`' {
            if in_code {
                out.push_str("</code>");
                in_code = false;
            } else {
                out.push_str("<code>");
                in_code = true;
            }
        } else {
            out.push(ch);
        }
    }
    if in_code {
        out.push_str("</code>");
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn strips_raw_html_tags_from_readme() {
        let raw = "# Title\n<script>alert('xss')</script>\nSafe text with `cargo test`.";
        let html = render_safe_markdown_html(raw);
        assert!(!html.contains("<script>"));
        assert!(html.contains("<h2>Title</h2>"));
        assert!(html.contains("<code>cargo test</code>"));
    }
}
