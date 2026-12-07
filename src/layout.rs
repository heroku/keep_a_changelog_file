//! Remembers how a parsed changelog was formatted so it can be written back out without changes.
//!
//! Every block of the document (the preamble, the Unreleased section, each Release, and each
//! Release Link) is recorded as a span of the original source along with the whitespace that
//! followed it. When the changelog is written, any block whose contents have not been modified is
//! copied verbatim from the source. Modified blocks are rendered using the formatting found in the
//! source (list markers, line endings, header text) while still copying any unmodified change
//! groups within them verbatim.

use crate::changes::Changes;
use crate::parser::{
    ABOUT_FORMAT_TEXT, CHANGELOG_TITLE, NOTABLE_CHANGES_TEXT, UNRELEASED_HEADER_TEXT,
};
use crate::{ChangeGroup, Release, ReleaseVersion, Releases, Unreleased};
use std::collections::HashMap;
use std::fmt::Write;
use std::ops::Range;

#[derive(Debug, Clone)]
pub(crate) struct Layout {
    pub(crate) source: String,
    /// The changelog contents as they were parsed, used to detect modifications.
    pub(crate) original_unreleased: Unreleased,
    pub(crate) original_releases: Releases,
    pub(crate) preamble: Block,
    pub(crate) unreleased: Section,
    pub(crate) releases: HashMap<ReleaseVersion, Section>,
    /// Release links in the order they appeared in the source.
    pub(crate) links: Vec<LinkLayout>,
    /// The whitespace at the end of the document.
    pub(crate) trailer: Range<usize>,
    pub(crate) line_ending: &'static str,
    pub(crate) list_marker: String,
}

/// A span of the source along with the whitespace that followed it (`None` if this block was the
/// last one in the document).
#[derive(Debug, Clone)]
pub(crate) struct Block {
    pub(crate) span: Range<usize>,
    pub(crate) gap: Option<Range<usize>>,
}

#[derive(Debug, Clone)]
pub(crate) struct Section {
    pub(crate) block: Block,
    /// The header of the section. The gap is the whitespace before the first change group.
    pub(crate) header: Block,
    pub(crate) groups: HashMap<ChangeGroup, GroupLayout>,
}

#[derive(Debug, Clone)]
pub(crate) struct GroupLayout {
    /// The change group header and list. The gap is the whitespace before the next change group.
    pub(crate) block: Block,
    pub(crate) header: Range<usize>,
    pub(crate) items: Vec<String>,
    pub(crate) list_marker: String,
    pub(crate) item_separator: String,
}

#[derive(Debug, Clone)]
pub(crate) struct LinkLayout {
    /// `None` for the unreleased link.
    pub(crate) version: Option<ReleaseVersion>,
    pub(crate) block: Block,
}

const DEFAULT_LIST_MARKER: &str = "- ";

/// Writes out the changelog. When a layout from a parsed document is available it will be used
/// to preserve the original formatting.
pub(crate) fn render(
    unreleased: &Unreleased,
    releases: &Releases,
    layout: Option<&Layout>,
) -> String {
    if let Some(layout) = layout {
        if unreleased == &layout.original_unreleased && releases == &layout.original_releases {
            return layout.source.clone();
        }
    }

    let eol = layout.map_or("\n", |layout| layout.line_ending);
    let mut pieces = vec![];

    pieces.push(match layout {
        Some(layout) => Piece::from_block(layout, &layout.preamble),
        None => Piece::new(format!(
            "# {CHANGELOG_TITLE}\n\n{NOTABLE_CHANGES_TEXT}\n\n{ABOUT_FORMAT_TEXT}"
        )),
    });

    pieces.push(render_unreleased(unreleased, layout));

    for (_, release) in releases {
        pieces.push(render_release(release, layout));
    }

    pieces.extend(render_links(unreleased, releases, layout));

    let mut output = String::new();
    let mut pieces = pieces.into_iter().peekable();
    while let Some(piece) = pieces.next() {
        output.push_str(&piece.text);
        if let Some(next) = pieces.peek() {
            match piece.gap {
                Some(gap) => output.push_str(&gap),
                None if piece.is_link && next.is_link => output.push('\n'),
                None => output.push_str("\n\n"),
            }
        }
    }
    match layout {
        Some(layout) => output.push_str(&layout.source[layout.trailer.clone()]),
        None => output.push('\n'),
    }

    if eol == "\n" {
        output
    } else {
        normalize_line_endings(&output, eol)
    }
}

/// Converts any bare `\n` into the document's line ending without touching existing `\r\n`.
fn normalize_line_endings(text: &str, eol: &str) -> String {
    text.replace("\r\n", "\n").replace('\n', eol)
}

struct Piece {
    text: String,
    gap: Option<String>,
    is_link: bool,
}

impl Piece {
    fn new(text: String) -> Self {
        Self {
            text,
            gap: None,
            is_link: false,
        }
    }

    fn from_block(layout: &Layout, block: &Block) -> Self {
        Self {
            text: layout.source[block.span.clone()].to_string(),
            gap: block.gap.clone().map(|gap| layout.source[gap].to_string()),
            is_link: false,
        }
    }
}

fn render_unreleased(unreleased: &Unreleased, layout: Option<&Layout>) -> Piece {
    let Some(layout) = layout else {
        return Piece::new(render_section(
            format!("## [{UNRELEASED_HEADER_TEXT}]"),
            &unreleased.changes,
            None,
            &[],
            DEFAULT_LIST_MARKER,
        ));
    };

    let section = &layout.unreleased;
    if unreleased.changes == layout.original_unreleased.changes {
        return Piece::from_block(layout, &section.block);
    }

    Piece {
        text: render_section(
            layout.source[section.header.span.clone()].to_string(),
            &unreleased.changes,
            Some((layout, section)),
            &[],
            &layout.list_marker,
        ),
        gap: section
            .block
            .gap
            .clone()
            .map(|gap| layout.source[gap].to_string()),
        is_link: false,
    }
}

fn render_release(release: &Release, layout: Option<&Layout>) -> Piece {
    let canonical_header = || {
        let mut header = format!("## [{}] - {}", release.version, release.date);
        if let Some(tag) = &release.tag {
            let _ = write!(header, " [{tag}]");
        }
        header
    };

    let Some(layout) = layout else {
        return Piece::new(render_section(
            canonical_header(),
            &release.changes,
            None,
            &[],
            DEFAULT_LIST_MARKER,
        ));
    };

    let original = layout.original_releases.get_version(&release.version);
    let section = layout.releases.get(&release.version);

    match (original, section) {
        (Some(original), Some(section)) => {
            let header_unchanged = original.date == release.date && original.tag == release.tag;
            if header_unchanged && original.changes == release.changes {
                return Piece::from_block(layout, &section.block);
            }
            Piece {
                text: render_section(
                    if header_unchanged {
                        layout.source[section.header.span.clone()].to_string()
                    } else {
                        canonical_header()
                    },
                    &release.changes,
                    Some((layout, section)),
                    &[],
                    &layout.list_marker,
                ),
                gap: section
                    .block
                    .gap
                    .clone()
                    .map(|gap| layout.source[gap].to_string()),
                is_link: false,
            }
        }
        // A new release (e.g., one that was promoted from unreleased). Its change groups can be
        // copied from the original unreleased section if they haven't been modified.
        _ => Piece::new(render_section(
            canonical_header(),
            &release.changes,
            None,
            &[(layout, &layout.unreleased)],
            &layout.list_marker,
        )),
    }
}

/// Renders a section header and its change groups. Change groups are copied from the `section`
/// layout when possible, falling back to any of the `other_sections` (in order).
fn render_section(
    header: String,
    changes: &Changes,
    section: Option<(&Layout, &Section)>,
    other_sections: &[(&Layout, &Section)],
    list_marker: &str,
) -> String {
    let mut output = header;
    let mut previous_gap = section.and_then(|(layout, section)| {
        section
            .header
            .gap
            .clone()
            .map(|gap| layout.source[gap].to_string())
    });

    for (change_group, items) in changes {
        if items.is_empty() {
            continue;
        }

        output.push_str(previous_gap.as_deref().unwrap_or("\n\n"));

        let group_layout = section
            .iter()
            .chain(other_sections)
            .find_map(|(layout, section)| {
                section
                    .groups
                    .get(change_group)
                    .map(|group| (*layout, group))
            });

        match group_layout {
            Some((layout, group)) if items.starts_with(&group.items) => {
                output.push_str(&layout.source[group.block.span.clone()]);
                for item in &items[group.items.len()..] {
                    output.push_str(&group.item_separator);
                    output.push_str(&group.list_marker);
                    output.push_str(item);
                }
                previous_gap = group
                    .block
                    .gap
                    .clone()
                    .map(|gap| layout.source[gap].to_string());
            }
            Some((layout, group)) => {
                output.push_str(&layout.source[group.header.clone()]);
                output.push_str("\n\n");
                output.push_str(&render_items(
                    items,
                    &group.list_marker,
                    &group.item_separator,
                ));
                previous_gap = group
                    .block
                    .gap
                    .clone()
                    .map(|gap| layout.source[gap].to_string());
            }
            None => {
                let _ = write!(output, "### {change_group}\n\n");
                output.push_str(&render_items(items, list_marker, "\n"));
                previous_gap = None;
            }
        }
    }

    output
}

fn render_items(items: &[String], list_marker: &str, item_separator: &str) -> String {
    items
        .iter()
        .map(|item| format!("{list_marker}{item}"))
        .collect::<Vec<_>>()
        .join(item_separator)
}

fn render_links(
    unreleased: &Unreleased,
    releases: &Releases,
    layout: Option<&Layout>,
) -> Vec<Piece> {
    let link_piece = |text: String, gap: Option<String>| Piece {
        text,
        gap,
        is_link: true,
    };
    let unreleased_link = |link| {
        link_piece(
            format!("[{}]: {link}", UNRELEASED_HEADER_TEXT.to_lowercase()),
            None,
        )
    };
    let release_link = |version, link| link_piece(format!("[{version}]: {link}"), None);

    let Some(layout) = layout else {
        return unreleased
            .link
            .iter()
            .map(unreleased_link)
            .chain(releases.iter().filter_map(|(version, release)| {
                release
                    .link
                    .as_ref()
                    .map(|link| release_link(version, link))
            }))
            .collect();
    };

    let mut pieces = vec![];
    let mut unreleased_index = None;

    // keep the existing links in their original order
    for link_layout in &layout.links {
        let (current, original) = match &link_layout.version {
            None => (
                unreleased.link.as_ref(),
                layout.original_unreleased.link.as_ref(),
            ),
            Some(version) => (
                releases
                    .get_version(version)
                    .and_then(|release| release.link.as_ref()),
                layout
                    .original_releases
                    .get_version(version)
                    .and_then(|release| release.link.as_ref()),
            ),
        };
        let Some(current) = current else {
            continue;
        };
        if link_layout.version.is_none() {
            unreleased_index = Some(pieces.len());
        }
        if Some(current) == original {
            let mut piece = Piece::from_block(layout, &link_layout.block);
            piece.is_link = true;
            pieces.push(piece);
        } else {
            match &link_layout.version {
                None => pieces.push(unreleased_link(current)),
                Some(version) => pieces.push(release_link(version, current)),
            }
        }
    }

    // new links go after the unreleased link (or at the start) so they precede older releases and
    // are separated by the same whitespace as their neighbors
    let mut insert_at = unreleased_index.map_or(0, |index| index + 1);
    let insert = |pieces: &mut Vec<Piece>, index: usize, mut piece: Piece| {
        piece.gap = pieces
            .get(index.saturating_sub(1))
            .and_then(|neighbor| neighbor.gap.clone());
        pieces.insert(index, piece);
    };
    if unreleased_index.is_none() && layout.original_unreleased.link.is_none() {
        if let Some(link) = &unreleased.link {
            insert(&mut pieces, 0, unreleased_link(link));
            insert_at = 1;
        }
    }
    let existing_versions = layout
        .links
        .iter()
        .filter_map(|link_layout| link_layout.version.as_ref())
        .collect::<Vec<_>>();
    for (version, release) in releases {
        if existing_versions.contains(&version) {
            continue;
        }
        if let Some(link) = &release.link {
            insert(&mut pieces, insert_at, release_link(version, link));
            insert_at += 1;
        }
    }

    pieces
}
