//! "Ask Seyrix": AI answers rendered inside the browser.
//!
//! The backend is the Gemini API (`generateContent`, non-streaming). The
//! API key comes from the `GEMINI_API_KEY` environment variable; the model
//! defaults to `gemini-3.5-flash` and can be overridden with
//! `SEYRX_ASK_MODEL`. Everything here is blocking — callers run it on a
//! worker thread, like [`crate::google`].
//!
//! Answers come back as markdown-ish text and are converted to a small,
//! safe HTML subset by [`render_answer`] (all model text is escaped first,
//! so no raw HTML/JS from the model ever reaches the page).

use std::io::{BufRead, BufReader};
use std::sync::mpsc::Sender;
use std::time::Duration;

use serde_json::Value;

const ENDPOINT: &str = "https://generativelanguage.googleapis.com/v1beta/models";
// gemini-3.5-flash measured 2-50s on the free tier; the lite variant is
// consistently faster. Override with SEYRX_ASK_MODEL.
const DEFAULT_MODEL: &str = "gemini-3.5-flash-lite";
const MAX_OUTPUT_TOKENS: u32 = 2048;
const HTTP_TIMEOUT: Duration = Duration::from_secs(90);

const SYSTEM_PROMPT: &str = "You are Seyrix, the built-in assistant in the Seyrix web browser. \
Answer the user's question directly and concisely. Use markdown formatting when it helps \
(headings, bullet lists, **bold**, `code`, [descriptive links](https://example.com)). \
If the question needs current information you do not have, say so briefly and suggest \
running a web search instead. Skip preamble like \"Sure!\" — start with the answer.";

/// `Ok(answer_markdown)` on success, `Err(user-facing message)` on failure.
pub type AskResult = Result<String, String>;

/// Whether the Gemini API key is available in the environment.
pub fn configured() -> bool {
    std::env::var("GEMINI_API_KEY")
        .map(|key| !key.trim().is_empty())
        .unwrap_or(false)
}

fn api_key() -> Result<String, String> {
    std::env::var("GEMINI_API_KEY")
        .ok()
        .map(|key| key.trim().to_string())
        .filter(|key| !key.is_empty())
        .ok_or_else(|| {
            "Ask Seyrix isn't configured — set the GEMINI_API_KEY environment variable.".to_string()
        })
}

fn model() -> String {
    std::env::var("SEYRX_ASK_MODEL")
        .ok()
        .map(|model| model.trim().to_string())
        .filter(|model| !model.is_empty())
        .unwrap_or_else(|| DEFAULT_MODEL.to_string())
}

fn agent() -> ureq::Agent {
    ureq::Agent::config_builder()
        .timeout_global(Some(HTTP_TIMEOUT))
        .build()
        .new_agent()
}

/// Ask Seyrix a question. Blocks until the model responds (or the HTTP
/// timeout hits); run on a worker thread.
pub fn ask(query: &str) -> AskResult {
    let query = query.trim();
    if query.is_empty() {
        return Err("Ask Seyrix needs a question.".to_string());
    }
    let api_key = api_key()?;

    let body = serde_json::json!({
        "system_instruction": {"parts": [{"text": SYSTEM_PROMPT}]},
        "contents": [{"role": "user", "parts": [{"text": query}]}],
        "generationConfig": {"maxOutputTokens": MAX_OUTPUT_TOKENS},
    });
    let url = format!("{ENDPOINT}/{}:generateContent", model());
    let payload = serde_json::to_string(&body)
        .map_err(|error| format!("could not encode Ask Seyrix request: {error}"))?;

    let mut response = agent()
        .post(&url)
        .header("x-goog-api-key", &api_key)
        .header("content-type", "application/json")
        .send(payload.as_str())
        .map_err(|error| format!("Ask Seyrix request failed: {error}"))?;

    let status = response.status().as_u16();
    let text = response
        .body_mut()
        .read_to_string()
        .map_err(|error| format!("could not read Ask Seyrix response: {error}"))?;

    let value: Value = serde_json::from_str(&text)
        .map_err(|_| format!("unexpected Ask Seyrix response: {}", truncate(&text)))?;

    if let Some(message) = value["error"]["message"].as_str() {
        return Err(format!("Ask Seyrix failed: {message}"));
    }
    if !(200..300).contains(&status) {
        return Err(format!(
            "Ask Seyrix failed (HTTP {status}): {}",
            truncate(&text)
        ));
    }

    let mut answer = String::new();
    if let Some(parts) = value["candidates"][0]["content"]["parts"].as_array() {
        for part in parts {
            if let Some(text) = part["text"].as_str() {
                answer.push_str(text);
            }
        }
    }
    let answer = answer.trim().to_string();
    if answer.is_empty() {
        return Err("Ask Seyrix returned an empty answer.".to_string());
    }
    Ok(answer)
}

/// Events from [`ask_stream`]: text deltas as the model generates, then a
/// single `Done` with the final result (always sent, even on failure).
pub enum AskEvent {
    Delta(String),
    Done(AskResult),
}

/// Streaming variant of [`ask`]: SSE deltas arrive on `tx` as the model
/// generates, followed by `AskEvent::Done`. Run on a worker thread.
pub fn ask_stream(query: &str, tx: Sender<AskEvent>) {
    let result = ask_stream_inner(query, &tx);
    let _ = tx.send(AskEvent::Done(result));
}

fn ask_stream_inner(query: &str, tx: &Sender<AskEvent>) -> AskResult {
    let query = query.trim();
    if query.is_empty() {
        return Err("Ask Seyrix needs a question.".to_string());
    }
    let api_key = api_key()?;

    let body = serde_json::json!({
        "system_instruction": {"parts": [{"text": SYSTEM_PROMPT}]},
        "contents": [{"role": "user", "parts": [{"text": query}]}],
        "generationConfig": {"maxOutputTokens": MAX_OUTPUT_TOKENS},
    });
    let url = format!("{ENDPOINT}/{}:streamGenerateContent?alt=sse", model());
    let payload = serde_json::to_string(&body)
        .map_err(|error| format!("could not encode Ask Seyrix request: {error}"))?;

    let mut response = agent()
        .post(&url)
        .header("x-goog-api-key", &api_key)
        .header("content-type", "application/json")
        .send(payload.as_str())
        .map_err(|error| format!("Ask Seyrix request failed: {error}"))?;

    let status = response.status().as_u16();
    if !(200..300).contains(&status) {
        let text = response.body_mut().read_to_string().unwrap_or_default();
        return Err(format!(
            "Ask Seyrix failed (HTTP {status}): {}",
            truncate(&text)
        ));
    }

    let mut full = String::new();
    let reader = BufReader::new(response.body_mut().as_reader());
    for line in reader.lines() {
        let line = line.map_err(|error| format!("Ask Seyrix stream failed: {error}"))?;
        let Some(data) = line.trim().strip_prefix("data:") else {
            continue;
        };
        let data = data.trim();
        if data.is_empty() {
            continue;
        }
        let Ok(value) = serde_json::from_str::<Value>(data) else {
            continue;
        };
        if let Some(message) = value["error"]["message"].as_str() {
            return Err(format!("Ask Seyrix failed: {message}"));
        }
        let Some(parts) = value["candidates"][0]["content"]["parts"].as_array() else {
            continue;
        };
        let mut delta = String::new();
        for part in parts {
            // Skip thought-summary parts on thinking-capable models.
            if part["thought"].as_bool() == Some(true) {
                continue;
            }
            if let Some(text) = part["text"].as_str() {
                delta.push_str(text);
            }
        }
        if !delta.is_empty() {
            full.push_str(&delta);
            let _ = tx.send(AskEvent::Delta(delta));
        }
    }

    let full = full.trim().to_string();
    if full.is_empty() {
        return Err("Ask Seyrix returned an empty answer.".to_string());
    }
    Ok(full)
}

fn truncate(text: &str) -> String {
    text.chars().take(200).collect()
}

/// Escape text for safe insertion into HTML (text nodes and attributes).
pub fn escape_html(text: &str) -> String {
    text.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
        .replace('\'', "&#39;")
}

/// Convert a markdown-ish model answer into the small HTML subset the ask
/// page styles. Everything is escaped first, so model output can never
/// inject markup or script.
pub fn render_answer(markdown: &str) -> String {
    let mut out = String::new();
    let mut paragraph: Vec<String> = Vec::new();
    let mut list: Option<(char, Vec<String>)> = None;
    let mut in_code = false;
    let mut code_buf = String::new();

    for raw in markdown.lines() {
        let trimmed = raw.trim();
        if in_code {
            if trimmed.starts_with("```") {
                in_code = false;
                out.push_str(&code_buf);
                out.push_str("</code></pre>\n");
            } else {
                code_buf.push_str(&escape_html(raw));
                code_buf.push('\n');
            }
            continue;
        }
        if trimmed.starts_with("```") {
            flush_paragraph(&mut out, &mut paragraph);
            flush_list(&mut out, &mut list);
            in_code = true;
            code_buf.clear();
            out.push_str("<pre><code>");
            continue;
        }
        if trimmed.is_empty() {
            flush_paragraph(&mut out, &mut paragraph);
            flush_list(&mut out, &mut list);
            continue;
        }

        let hashes = trimmed.chars().take_while(|ch| *ch == '#').count();
        if (1..=4).contains(&hashes) && trimmed[hashes..].starts_with(' ') {
            flush_paragraph(&mut out, &mut paragraph);
            flush_list(&mut out, &mut list);
            let level = hashes.min(3) + 1;
            out.push_str(&format!(
                "<h{level}>{}</h{level}>\n",
                inline(trimmed[hashes..].trim_start())
            ));
            continue;
        }
        if trimmed.len() > 2
            && trimmed
                .chars()
                .all(|ch| ch == '-' || ch == '*' || ch == ' ')
        {
            flush_paragraph(&mut out, &mut paragraph);
            flush_list(&mut out, &mut list);
            out.push_str("<hr>\n");
            continue;
        }
        if let Some(quote) = trimmed.strip_prefix("> ") {
            flush_paragraph(&mut out, &mut paragraph);
            flush_list(&mut out, &mut list);
            out.push_str(&format!(
                "<blockquote><p>{}</p></blockquote>\n",
                inline(quote)
            ));
            continue;
        }
        if let Some(item) = trimmed
            .strip_prefix("- ")
            .or_else(|| trimmed.strip_prefix("* "))
        {
            flush_paragraph(&mut out, &mut paragraph);
            match &mut list {
                Some(('u', items)) => items.push(inline(item)),
                _ => {
                    flush_list(&mut out, &mut list);
                    list = Some(('u', vec![inline(item)]));
                }
            }
            continue;
        }
        let digits = trimmed.chars().take_while(|ch| ch.is_ascii_digit()).count();
        if digits > 0 && trimmed[digits..].starts_with(". ") {
            let item = &trimmed[digits + 2..];
            flush_paragraph(&mut out, &mut paragraph);
            match &mut list {
                Some(('o', items)) => items.push(inline(item)),
                _ => {
                    flush_list(&mut out, &mut list);
                    list = Some(('o', vec![inline(item)]));
                }
            }
            continue;
        }

        flush_list(&mut out, &mut list);
        paragraph.push(inline(trimmed));
    }

    if in_code {
        // code_buf lines were escaped as they were collected.
        out.push_str(&code_buf);
        out.push_str("</code></pre>\n");
    }
    flush_paragraph(&mut out, &mut paragraph);
    flush_list(&mut out, &mut list);
    out
}

fn flush_paragraph(out: &mut String, paragraph: &mut Vec<String>) {
    if !paragraph.is_empty() {
        out.push_str("<p>");
        out.push_str(&paragraph.join(" "));
        out.push_str("</p>\n");
        paragraph.clear();
    }
}

fn flush_list(out: &mut String, list: &mut Option<(char, Vec<String>)>) {
    if let Some((kind, items)) = list.take() {
        let tag = if kind == 'o' { "ol" } else { "ul" };
        out.push_str(&format!("<{tag}>\n"));
        for item in items {
            out.push_str(&format!("<li>{item}</li>\n"));
        }
        out.push_str(&format!("</{tag}>\n"));
    }
}

/// Inline markdown on already-plain text: `code`, **bold**, [label](url).
/// The input is escaped first, so the result is always safe HTML.
fn inline(text: &str) -> String {
    let s = escape_html(text);
    let mut out = String::with_capacity(s.len() + 16);
    let mut i = 0;
    while i < s.len() {
        if s[i..].starts_with('`') {
            if let Some(end) = s[i + 1..].find('`') {
                out.push_str("<code>");
                out.push_str(&s[i + 1..i + 1 + end]);
                out.push_str("</code>");
                i += end + 2;
                continue;
            }
        }
        if s[i..].starts_with("**") {
            if let Some(end) = s[i + 2..].find("**") {
                out.push_str("<strong>");
                out.push_str(&s[i + 2..i + 2 + end]);
                out.push_str("</strong>");
                i += end + 4;
                continue;
            }
        }
        if s.as_bytes()[i] == b'[' {
            if let Some(close_bracket) = s[i + 1..].find("](") {
                let label_end = i + 1 + close_bracket;
                if let Some(close_paren) = s[label_end + 2..].find(')') {
                    let url = &s[label_end + 2..label_end + 2 + close_paren];
                    if is_safe_url(url) {
                        out.push_str(&format!(
                            "<a href=\"{url}\" target=\"_blank\" rel=\"noopener noreferrer\">{}</a>",
                            &s[i + 1..label_end]
                        ));
                        i = label_end + 2 + close_paren + 1;
                        continue;
                    }
                }
            }
        }
        let ch = s[i..].chars().next().unwrap_or('\u{fffd}');
        out.push(ch);
        i += ch.len_utf8();
    }
    out
}

fn is_safe_url(url: &str) -> bool {
    url.starts_with("https://") || url.starts_with("http://") || url.starts_with("mailto:")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn escape_html_neutralizes_markup() {
        assert_eq!(
            escape_html("<script>alert(\"x\")</script> & 'y'"),
            "&lt;script&gt;alert(&quot;x&quot;)&lt;/script&gt; &amp; &#39;y&#39;"
        );
    }

    #[test]
    fn paragraphs_and_inline_formatting() {
        let html = render_answer(
            "Hello **bold** and `code`.\n\nSecond para with [a link](https://example.com).",
        );
        assert!(html.contains("<p>Hello <strong>bold</strong> and <code>code</code>.</p>"));
        assert!(html.contains("<p>Second para with <a href=\"https://example.com\""));
        assert!(html.contains("rel=\"noopener noreferrer\">a link</a>"));
    }

    #[test]
    fn lists_and_headings() {
        let html = render_answer("# Title\n\n- one\n- two\n\n1. first\n2. second");
        assert!(html.contains("<h2>Title</h2>"));
        assert!(html.contains("<ul>\n<li>one</li>\n<li>two</li>\n</ul>"));
        assert!(html.contains("<ol>\n<li>first</li>\n<li>second</li>\n</ol>"));
    }

    #[test]
    fn code_block_is_escaped() {
        let html = render_answer("```html\n<script>alert(1)</script>\n```");
        assert!(html.contains("<pre><code>&lt;script&gt;alert(1)&lt;/script&gt;"));
        assert!(!html.contains("<script>"));
    }

    #[test]
    fn model_html_is_never_injected() {
        let html = render_answer("<img src=x onerror=alert(1)> **not bold**");
        assert!(!html.contains("<img"));
        assert!(html.contains("&lt;img src=x onerror=alert(1)&gt;"));
        // The literal ** pair still formats since it was real markdown.
        assert!(html.contains("<strong>not bold</strong>"));
    }

    #[test]
    fn unsafe_links_render_as_text() {
        let html = render_answer("[click](javascript:alert(1))");
        assert!(!html.contains("href=\"javascript:"));
        assert!(html.contains("[click](javascript:alert(1))"));
    }

    #[test]
    fn unclosed_code_fence_still_renders() {
        let html = render_answer("before\n```\ncode line");
        assert!(html.contains("<pre><code>code line\n</code></pre>"));
        assert!(html.contains("<p>before</p>"));
    }
}
