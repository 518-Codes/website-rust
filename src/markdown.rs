//! Markdown for posts and comments: parsed with comrak, code highlighted with syntect, and cleaned
//! with ammonia, so nothing a member writes reaches a reader as raw HTML.

use std::borrow::Cow;
use std::collections::{HashMap, HashSet};
use std::sync::LazyLock;

use comrak::nodes::{Node, NodeValue};
use comrak::options::Plugins;
use comrak::plugins::syntect::{SyntectAdapter, SyntectAdapterBuilder};
use comrak::{Anchorizer, Arena, Options, format_html_with_plugins, parse_document};
use serde::Serialize;

/// The prefix of every highlighted token's classes, such as `hl-keyword`.
const HIGHLIGHT_PREFIX: &str = "hl-";

/// The prefix of heading ids, so a heading can't take the id of an element on the page.
const HEADING_PREFIX: &str = "h-";

/// Words a minute, for the reading time.
const READING_SPEED: usize = 230;

/// An article's HTML and the headings its table of contents lists.
#[derive(Debug)]
pub struct Article {
    pub html: String,
    pub contents: Vec<Heading>,
}

/// A `##` or `###` heading, and the id of its element.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Heading {
    pub level: u8,
    pub text: String,
    pub id: String,
}

/// Renders a post. Images must be on `image_base` (the public disk's `posts/` URL); any other image
/// becomes a link to it. A `#` heading becomes `##`, because the post's title is the page's `<h1>`.
pub fn article(markdown: &str, image_base: &str) -> Article {
    let options = options(Some(HEADING_PREFIX));
    let arena = Arena::new();
    let root = parse_document(&arena, markdown, &options);

    let mut anchors = Anchorizer::new();
    let mut contents = Vec::new();
    for node in root.descendants() {
        let mut data = node.data.borrow_mut();
        match &mut data.value {
            NodeValue::Heading(heading) => {
                heading.level = heading.level.max(2);
                let level = heading.level;
                drop(data);
                let text = node.collect_text();
                let id = format!("{HEADING_PREFIX}{}", anchors.anchorize(&text));
                if level <= 3 {
                    contents.push(Heading { level, text, id });
                }
            }
            NodeValue::Image(link) if !link.url.starts_with(image_base) || image_base.is_empty() => {
                data.value = NodeValue::Link(link.clone());
            }
            _ => {}
        }
    }

    Article {
        html: format(root, &options),
        contents,
    }
}

/// Renders a comment: no images (each becomes a link) and headings no bigger than `<h4>`.
pub fn comment(markdown: &str) -> String {
    let options = options(None);
    let arena = Arena::new();
    let root = parse_document(&arena, markdown, &options);

    for node in root.descendants() {
        let mut data = node.data.borrow_mut();
        match &mut data.value {
            NodeValue::Heading(heading) => heading.level = heading.level.clamp(4, 6),
            NodeValue::Image(link) => data.value = NodeValue::Link(link.clone()),
            _ => {}
        }
    }

    format(root, &options)
}

/// The start of the post's text, for listings and meta tags, cut at a word near `length` characters.
pub fn excerpt(markdown: &str, length: usize) -> String {
    let options = options(None);
    let arena = Arena::new();
    let root = parse_document(&arena, markdown, &options);

    let mut text = String::new();
    let paragraphs = root
        .descendants()
        .filter(|node| matches!(node.data().value, NodeValue::Paragraph));
    for paragraph in paragraphs {
        for node in paragraph.descendants() {
            match &node.data().value {
                NodeValue::Text(literal) => text.push_str(literal),
                NodeValue::Code(code) => text.push_str(&code.literal),
                NodeValue::HtmlInline(html) => text.push_str(html),
                NodeValue::LineBreak | NodeValue::SoftBreak => text.push(' '),
                _ => {}
            }
        }
        text.push(' ');
        if text.chars().count() > length {
            break;
        }
    }

    let text = text.split_whitespace().collect::<Vec<_>>().join(" ");
    if text.chars().count() <= length {
        return text;
    }
    let cut: String = text.chars().take(length).collect();
    let cut = cut.rsplit_once(' ').map_or(cut.as_str(), |(start, _)| start);
    format!("{}…", cut.trim_end_matches([',', '.', ';', ':', '-']))
}

/// Minutes to read the post at [`READING_SPEED`], at least one.
pub fn reading_minutes(markdown: &str) -> u32 {
    let words = markdown.split_whitespace().count();
    words.div_ceil(READING_SPEED).max(1) as u32
}

fn options(heading_prefix: Option<&str>) -> Options<'static> {
    let mut options = Options::default();
    options.extension.strikethrough = true;
    options.extension.table = true;
    options.extension.autolink = true;
    options.extension.tasklist = true;
    options.extension.header_id_prefix = heading_prefix.map(str::to_owned);
    options.extension.header_id_prefix_in_href = true;
    options.render.escape = true;
    options
}

fn format<'a>(root: Node<'a>, options: &Options) -> String {
    static HIGHLIGHTER: LazyLock<SyntectAdapter> = LazyLock::new(|| {
        SyntectAdapterBuilder::new()
            .css_with_class_prefix(HIGHLIGHT_PREFIX)
            .build()
    });

    for node in root.descendants() {
        if let NodeValue::CodeBlock(block) = &mut node.data.borrow_mut().value {
            highlight_as_known_syntax(&mut block.info);
        }
    }

    let mut plugins = Plugins::default();
    plugins.render.codefence_syntax_highlighter = Some(&*HIGHLIGHTER);

    let mut html = String::new();
    format_html_with_plugins(root, options, &mut html, &plugins).expect("writing to a String can't fail");

    SANITIZER.clean(&html).to_string()
}

/// syntect's bundled syntaxes have JavaScript but not TypeScript or JSX, which are close enough
/// to color as JavaScript.
fn highlight_as_known_syntax(info: &mut String) {
    let language = info.split_whitespace().next().unwrap_or_default();
    if ["ts", "tsx", "typescript", "jsx", "mjs", "cjs"].contains(&language.to_lowercase().as_str()) {
        *info = info.replacen(language, "javascript", 1);
    }
}

/// What may reach a reader: the elements comrak writes for the Markdown we enable, with only the
/// attributes and classes we write ourselves.
static SANITIZER: LazyLock<ammonia::Builder<'static>> = LazyLock::new(|| {
    let tags = [
        "p",
        "br",
        "hr",
        "h2",
        "h3",
        "h4",
        "h5",
        "h6",
        "strong",
        "em",
        "del",
        "code",
        "pre",
        "span",
        "blockquote",
        "ul",
        "ol",
        "li",
        "input",
        "a",
        "img",
        "table",
        "thead",
        "tbody",
        "tr",
        "th",
        "td",
    ];
    let attributes = HashMap::from([
        ("a", HashSet::from(["href", "title", "class", "aria-label"])),
        ("img", HashSet::from(["src", "alt", "title"])),
        ("h2", HashSet::from(["id"])),
        ("h3", HashSet::from(["id"])),
        ("h4", HashSet::from(["id"])),
        ("h5", HashSet::from(["id"])),
        ("h6", HashSet::from(["id"])),
        ("pre", HashSet::from(["class"])),
        ("code", HashSet::from(["class"])),
        ("span", HashSet::from(["class"])),
        ("ol", HashSet::from(["start"])),
        ("input", HashSet::from(["type", "checked", "disabled"])),
        ("th", HashSet::from(["align"])),
        ("td", HashSet::from(["align"])),
    ]);

    let mut builder = ammonia::Builder::empty();
    builder
        .tags(HashSet::from(tags))
        .tag_attributes(attributes)
        .url_schemes(HashSet::from(["http", "https", "mailto"]))
        .link_rel(Some("nofollow ugc noopener noreferrer"))
        .set_tag_attribute_value("input", "disabled", "")
        .set_tag_attribute_value("img", "loading", "lazy")
        .strip_comments(true)
        .attribute_filter(filter_attribute);
    builder
});

fn filter_attribute<'u>(element: &str, attribute: &str, value: &'u str) -> Option<Cow<'u, str>> {
    match (element, attribute) {
        (_, "class") => {
            let allowed = |class: &&str| match element {
                "span" => class.starts_with(HIGHLIGHT_PREFIX),
                "pre" => *class == "syntax-highlighting",
                "code" => class.strip_prefix("language-").is_some_and(is_language),
                "a" => *class == "anchor",
                _ => false,
            };
            let classes: Vec<&str> = value.split_whitespace().filter(allowed).collect();
            (!classes.is_empty()).then(|| classes.join(" ").into())
        }
        (_, "id") => value.starts_with(HEADING_PREFIX).then_some(value.into()),
        ("input", "type") => (value == "checkbox").then_some(value.into()),
        ("img", "src") => {
            let uploaded = value.starts_with("https://") || value.starts_with("http://") || value.starts_with('/');
            (uploaded && !value.starts_with("//")).then_some(value.into())
        }
        _ => Some(value.into()),
    }
}

fn is_language(name: &str) -> bool {
    !name.is_empty()
        && name
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '+' | '#' | '.'))
}
