use super::*;
use view::rgb;

#[derive(Clone, Copy, PartialEq)]
enum Ink {
    Plain,
    Keyword,
    Literal,
    Comment,
    Type,
}

// Keep colors alongside characters so a soft wrap can split a long literal.
fn highlight(line: &str, lang: &str) -> Vec<(char, Ink)> {
    use Ink::*;
    let mut out = Vec::new();
    let mut rest = line;
    while let Some(ch) = rest.chars().next() {
        let mut end = ch.len_utf8();
        let ink = if rest.starts_with("//")
            || (matches!(lang, "sh" | "bash" | "shell" | "toml" | "yaml") && ch == '#')
        {
            end = rest.len();
            Comment
        } else if ch == '"' || (ch == '\'' && lang != "rust") {
            let mut escape = false;
            for c in rest[end..].chars() {
                end += c.len_utf8();
                if !escape && c == ch {
                    break;
                }
                escape = !escape && c == '\\';
            }
            Literal
        } else if ch.is_alphanumeric() || ch == '_' {
            end = rest
                .find(|c: char| !c.is_alphanumeric() && c != '_')
                .unwrap_or(rest.len());
            match &rest[..end] {
                "use" | "fn" | "pub" | "let" | "mut" | "struct" | "if" | "else" | "impl"
                | "return" | "enum" | "match" | "for" | "in" | "while" | "mod" | "const" | "as"
                | "self" | "async" | "await" | "move" | "trait" => Keyword,
                "true" | "false" => Literal,
                _ if ch.is_ascii_digit() => Literal,
                _ if ch.is_uppercase() || lang == "toml" => Type,
                _ => Plain,
            }
        } else {
            Plain
        };
        out.extend(rest[..end].chars().map(|c| (c, ink)));
        rest = &rest[end..];
    }
    out
}

fn mono(value: String, size: f32, color: bbui_style::Rgba, width: f32) -> N {
    text(value, size, color)
        .with_font_face(UiFontFace::new("DejaVu Sans Mono", 400))
        .with_width(Px(width))
        .with_height(Px(22.))
}

pub(super) fn code(lang: &str, source: &str, s: &mut Site, c: &Skin, w: f32) -> N {
    let index = s.codes.len();
    s.codes.push(source.to_owned());
    let size = if w < 500. { 13. } else { 14. };
    // DejaVu Sans Mono has a 1233-unit advance on a 2048-unit em.
    let cell = size * 1233. / 2048.;
    let gutter = if source.lines().count() >= 5 && w > 550. {
        42.
    } else {
        0.
    };
    let columns = (((w - 44. - gutter) / cell) as usize).max(8);
    let [keyword, literal, ty] = if s.light {
        [0x8037a5, 0x006e50, 0x165f9b]
    } else {
        [0xcba6ff, 0x84e2bb, 0x86caff]
    }
    .map(rgb);
    let title = match lang {
        "rust" => "Rust",
        "toml" => "TOML",
        "sh" | "bash" => "Shell",
        "" => "Text",
        other => other,
    };
    let header = row([
        text(title, 14., c.muted).with_width(Fill(1.)),
        c.button(
            if s.copied == Some(index) {
                "Copied"
            } else {
                "Copy"
            },
            &format!("copy:{index}"),
            true,
        )
        .with_width(Px(80.)),
    ])
    .with_height(Px(34.));
    let mut lines = vec![
        header,
        box_of([], c.line, 0.)
            .with_height(Px(1.))
            .with_width(Fill(1.)),
    ];
    let mut body = vec![];
    for (n, line) in source.lines().enumerate() {
        let chars = highlight(&line.replace('\t', "    "), lang);
        let indent = chars.iter().take_while(|v| v.0 == ' ').count();
        let continuation = (indent + 2).min(columns / 4);
        let mut rest = chars.as_slice();
        let mut first = true;
        loop {
            let mut runs = vec![];
            if gutter > 0. {
                let number = if first {
                    format!("{:>3}", n + 1)
                } else {
                    String::new()
                };
                runs.push(mono(number, 12., c.muted, gutter));
            }
            let available = if first {
                columns
            } else {
                runs.push(mono(String::new(), size, c.fg, cell * continuation as f32));
                columns - continuation
            };
            let limit = available.min(rest.len());
            let end = if limit < rest.len() {
                (limit / 3..=limit)
                    .rev()
                    .find(|&i| {
                        let prev = rest[i - 1].0;
                        let next = rest[i].0;
                        (prev.is_whitespace() && (!first || i > indent))
                            || matches!(prev, ',' | '(' | '[' | '<')
                            || (prev == ':' && rest[i - 2].0 == ':')
                            || (next == '.' && !prev.is_ascii_digit())
                    })
                    .unwrap_or(limit)
            } else {
                limit
            };
            for run in rest[..end].chunk_by(|a, b| a.1 == b.1) {
                let color = match run[0].1 {
                    Ink::Plain => c.fg,
                    Ink::Keyword => keyword,
                    Ink::Comment => c.muted,
                    Ink::Literal => literal,
                    Ink::Type => ty,
                };
                runs.push(mono(
                    run.iter().map(|v| v.0).collect(),
                    size,
                    color,
                    cell * run.len() as f32,
                ));
            }
            body.push(N::row(runs).with_gap(0.).with_height(Px(22.)));
            rest = &rest[end..];
            if rest.is_empty() {
                break;
            }
            first = false;
        }
    }
    lines.push(N::column(body).with_gap(0.));
    box_of(lines, c.panel, 14.).with_gap(10.)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tokens_keep_spacing_and_quoted_comment_markers() {
        let line = r#"    let url = "https://β"; // note"#;
        let tokens = highlight(line, "rust");
        assert_eq!(tokens.iter().map(|v| v.0).collect::<String>(), line);
        assert!(tokens[4].1 == Ink::Keyword);
        assert!(
            tokens
                .iter()
                .any(|&(ch, ink)| ch == 'β' && ink == Ink::Literal)
        );
        assert!(tokens.last().unwrap().1 == Ink::Comment);
    }
}
