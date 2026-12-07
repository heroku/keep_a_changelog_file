use crate::changes::Changes;
use crate::layout::{render, Block, GroupLayout, Layout, LinkLayout, Section};
use crate::parser::{parse, Child, ReleaseLinkType, Tree, TreeKind};
use crate::releases::Releases;
use crate::{
    ChangeGroup, Diagnostic, Release, ReleaseDate, ReleaseLink, ReleaseTag, ReleaseVersion,
    Unreleased,
};
use indexmap::IndexMap;
use markdown::mdast::Node;
use std::collections::HashMap;
use std::fmt::{Display, Formatter};
use std::ops::Range;
use std::str::FromStr;
use thiserror::Error;

/// Represents a changelog written in [Keep a Changelog](https://keepachangelog.com/en/1.1.0/) format.
/// The changelog is a curated, chronologically ordered list of notable changes for each version of a project.
///
/// Parsing a changelog remembers how it was formatted so that writing it back out (with
/// [`Display`]) reproduces the original document exactly. Any modified sections are written using
/// the formatting found in the original document.
#[derive(Default, Clone)]
pub struct Changelog {
    /// The Unreleased section is always present in the changelog to communicate upcoming changes.
    pub unreleased: Unreleased,
    /// The list of releases
    pub releases: Releases,
    layout: Option<Layout>,
}

impl PartialEq for Changelog {
    fn eq(&self, other: &Self) -> bool {
        self.unreleased == other.unreleased && self.releases == other.releases
    }
}

impl Eq for Changelog {}

impl std::fmt::Debug for Changelog {
    fn fmt(&self, f: &mut Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Changelog")
            .field("unreleased", &self.unreleased)
            .field("releases", &self.releases)
            .finish_non_exhaustive()
    }
}

impl Changelog {
    /// Moves all the changes from the unreleased section of the changelog into a new release which
    /// is added to the top of the changelog. The version, date, and other fields of the new release
    /// can be customized using the `promote_options` argument. If no date is given in the `promote_options`
    /// then the date will default to the current date.
    ///
    /// The changelog is left unmodified and an error is returned if the promoted release would make
    /// the changelog invalid. This happens when the version already exists, the version or date is
    /// older than the latest release, or there are no unreleased changes and the release isn't
    /// tagged with [`ReleaseTag::NoChanges`].
    pub fn promote_unreleased(
        &mut self,
        promote_options: &PromoteOptions,
    ) -> Result<(), PromoteUnreleasedError> {
        let version = &promote_options.version;
        let date = promote_options.date.unwrap_or_else(ReleaseDate::today);

        if self.releases.contains_version(version) {
            return Err(PromoteUnreleasedError::VersionAlreadyExists(
                version.clone(),
            ));
        }
        if let Some((_, latest)) = self.releases.iter().next() {
            if version < &latest.version {
                return Err(PromoteUnreleasedError::VersionOlderThanLatestRelease {
                    version: version.clone(),
                    latest_version: latest.version.clone(),
                });
            }
            if date < latest.date {
                return Err(PromoteUnreleasedError::DateOlderThanLatestRelease {
                    date,
                    latest_version: latest.version.clone(),
                    latest_date: latest.date,
                });
            }
        }
        if self.unreleased.changes.is_empty() && promote_options.tag != Some(ReleaseTag::NoChanges)
        {
            return Err(PromoteUnreleasedError::NoChanges(version.clone()));
        }

        let new_release = Release {
            version: version.clone(),
            date,
            tag: promote_options.tag,
            link: promote_options.link.clone(),
            changes: std::mem::take(&mut self.unreleased.changes),
        };
        self.releases = Releases::from_iter(
            std::iter::once((new_release.version.clone(), new_release))
                .chain(std::mem::take(&mut self.releases)),
        );

        Ok(())
    }
}

impl FromStr for Changelog {
    type Err = Vec<Diagnostic>;

    fn from_str(value: &str) -> Result<Self, Self::Err> {
        let tree = parse(value);
        let diagnostics = tree.get_diagnostics();
        if !diagnostics.is_empty() {
            return Err(diagnostics);
        }
        Builder::new(value)
            .build(&tree)
            .ok_or_else(|| vec![Diagnostic::internal_error(&tree)])
    }
}

impl Display for Changelog {
    fn fmt(&self, f: &mut Formatter<'_>) -> std::fmt::Result {
        write!(
            f,
            "{}",
            render(&self.unreleased, &self.releases, self.layout.as_ref())
        )
    }
}

/// Converts a syntax tree that has no diagnostics into a [`Changelog`] and its [`Layout`]. Returns
/// `None` if the tree doesn't have the expected structure which would indicate a bug in the parser.
struct Builder<'a> {
    source: &'a str,
    list_marker: Option<String>,
}

impl<'a> Builder<'a> {
    fn new(source: &'a str) -> Self {
        Self {
            source,
            list_marker: None,
        }
    }

    fn build(mut self, tree: &Tree) -> Option<Changelog> {
        let mut preamble_end = 0;
        let mut unreleased = None;
        let mut releases = IndexMap::new();
        let mut release_sections = HashMap::new();
        let mut unreleased_link = None;
        let mut release_links = HashMap::new();
        let mut links = vec![];

        for child in tree.tree_children() {
            match &child.kind {
                TreeKind::Title | TreeKind::NotableChanges | TreeKind::AboutFormat => {
                    preamble_end = preamble_end.max(span(self.source, child)?.end);
                }
                TreeKind::Unreleased => {
                    let (section, changes) = self.section(child)?;
                    unreleased = Some((section, changes));
                }
                TreeKind::Release => {
                    let header =
                        find_tree(child, |kind| matches!(kind, TreeKind::ReleaseHeader(..)))?;
                    let TreeKind::ReleaseHeader(version, date, tag) = &header.kind else {
                        return None;
                    };
                    let (section, changes) = self.section(child)?;
                    release_sections.insert(version.clone(), section);
                    releases.insert(version.clone(), (version.clone(), *date, *tag, changes));
                }
                TreeKind::ReleaseLink(link_type) => {
                    let version = match link_type {
                        ReleaseLinkType::Unreleased(link) => {
                            unreleased_link = Some(link.clone());
                            None
                        }
                        ReleaseLinkType::Versioned(version, link) => {
                            release_links.insert(version.clone(), link.clone());
                            Some(version.clone())
                        }
                    };
                    links.push(LinkLayout {
                        version,
                        block: block(span(self.source, child)?),
                    });
                }
                _ => return None,
            }
        }

        let (mut unreleased_section, unreleased_changes) = unreleased?;
        let unreleased = Unreleased {
            link: unreleased_link,
            changes: unreleased_changes,
        };
        let releases = Releases::from_iter(releases.into_iter().map(
            |(version, (_, date, tag, changes))| {
                let link = release_links.get(&version).cloned();
                (
                    version.clone(),
                    Release {
                        version,
                        date,
                        tag,
                        link,
                        changes,
                    },
                )
            },
        ));

        let mut preamble = block(0..preamble_end);
        let document_end = fill_gaps(
            [&mut preamble, &mut unreleased_section.block]
                .into_iter()
                .chain(
                    release_sections
                        .values_mut()
                        .map(|section| &mut section.block),
                )
                .chain(links.iter_mut().map(|link| &mut link.block))
                .collect(),
        );

        let layout = Layout {
            source: self.source.to_string(),
            original_unreleased: unreleased.clone(),
            original_releases: releases.clone(),
            preamble,
            unreleased: unreleased_section,
            releases: release_sections,
            links,
            trailer: document_end..self.source.len(),
            line_ending: if self.source.contains("\r\n") {
                "\r\n"
            } else {
                "\n"
            },
            list_marker: self.list_marker.unwrap_or_else(|| "- ".to_string()),
        };

        Some(Changelog {
            unreleased,
            releases,
            layout: Some(layout),
        })
    }

    /// Reads the header and change groups of an Unreleased or Release section.
    fn section(&mut self, tree: &Tree) -> Option<(Section, Changes)> {
        let header = find_tree(tree, |kind| {
            matches!(
                kind,
                TreeKind::UnreleasedHeader | TreeKind::ReleaseHeader(..)
            )
        })?;
        let mut header = block(span(self.source, header)?);
        let mut changes = vec![];
        let mut groups = HashMap::new();
        let mut previous_gap_start = header.span.end;
        let mut previous_group: Option<ChangeGroup> = None;

        for group_tree in tree.tree_children() {
            if group_tree.kind != TreeKind::ChangeGroup {
                continue;
            }
            let group_header = find_tree(group_tree, |kind| {
                matches!(kind, TreeKind::ChangeGroupHeader(_))
            })?;
            let TreeKind::ChangeGroupHeader(change_group) = group_header.kind else {
                return None;
            };
            let list_tree = find_tree(group_tree, |kind| *kind == TreeKind::ChangeGroupList)?;
            let list = list_tree.children.iter().find_map(|child| match child {
                Child::Markdown(node @ Node::List(_)) => Some(node),
                _ => None,
            })?;

            let group_span = span(self.source, group_tree)?;
            let gap = previous_gap_start..group_span.start;
            match previous_group {
                None => header.gap = Some(gap),
                Some(previous) => groups
                    .get_mut(&previous)
                    .map(|group: &mut GroupLayout| group.block.gap = Some(gap))?,
            }
            previous_gap_start = group_span.end;
            previous_group = Some(change_group);

            let (items, list_marker, item_separator) = self.list_items(list)?;
            changes.push((change_group, items.clone()));
            groups.insert(
                change_group,
                GroupLayout {
                    block: block(group_span),
                    header: span(self.source, group_header)?,
                    items,
                    list_marker,
                    item_separator,
                },
            );
        }

        Some((
            Section {
                block: block(span(self.source, tree)?),
                header,
                groups,
            },
            Changes::from_iter(changes),
        ))
    }

    /// Extracts the text of each list item exactly as it was written (excluding the list marker)
    /// along with the list marker and separator used between items.
    fn list_items(&mut self, list: &Node) -> Option<(Vec<String>, String, String)> {
        let mut items = vec![];
        let mut ranges = vec![];
        for item in list.children()? {
            let item_position = item.position()?;
            let content_start = item
                .children()
                .and_then(|children| children.first())
                .and_then(Node::position)
                .map_or(item_position.end.offset, |position| position.start.offset);
            let content = self
                .source
                .get(content_start..item_position.end.offset)?
                .trim_end();
            ranges.push((
                item_position.start.offset,
                content_start,
                content_start + content.len(),
            ));
            items.push(content.to_string());
        }

        let (first_start, first_content_start, first_end) = *ranges.first()?;
        let list_marker = self
            .source
            .get(first_start..first_content_start)?
            .to_string();
        let item_separator = match ranges.get(1) {
            Some((second_start, _, _)) => self.source.get(first_end..*second_start)?.to_string(),
            None => "\n".to_string(),
        };

        if self.list_marker.is_none() && !list_marker.trim().is_empty() {
            self.list_marker = Some(list_marker.clone());
        }

        Some((items, list_marker, item_separator))
    }
}

fn block(span: Range<usize>) -> Block {
    Block { span, gap: None }
}

/// The span of source covered by the tree, excluding any trailing whitespace.
fn span(source: &str, tree: &Tree) -> Option<Range<usize>> {
    let position = tree.position();
    let text = source.get(position.start.offset..position.end.offset)?;
    Some(position.start.offset..position.start.offset + text.trim_end().len())
}

/// Fills in the whitespace that follows each top-level block and returns the end of the last block.
fn fill_gaps(mut blocks: Vec<&mut Block>) -> usize {
    blocks.sort_by_key(|block| block.span.start);
    for i in 1..blocks.len() {
        let gap = blocks[i - 1].span.end..blocks[i].span.start;
        blocks[i - 1].gap = Some(gap);
    }
    blocks.last().map_or(0, |block| block.span.end)
}

fn find_tree(tree: &Tree, filter: fn(&TreeKind) -> bool) -> Option<&Tree> {
    tree.tree_children().find(|child| filter(&child.kind))
}

/// Errors that prevent the unreleased changes from being promoted to a new release.
#[derive(Debug, Error)]
pub enum PromoteUnreleasedError {
    /// The version being promoted already exists in the changelog.
    #[error("Could not promote unreleased to release version {0} because that version already exists in the changelog")]
    VersionAlreadyExists(ReleaseVersion),
    /// The version being promoted is older than the latest release in the changelog.
    #[error("Could not promote unreleased to release version {version} because it is older than the latest release {latest_version}")]
    VersionOlderThanLatestRelease {
        /// The version being promoted.
        version: ReleaseVersion,
        /// The version of the latest release in the changelog.
        latest_version: ReleaseVersion,
    },
    /// The date of the release being promoted is older than the latest release in the changelog.
    #[error("Could not promote unreleased with release date {date} because it is older than the date of the latest release {latest_version} ({latest_date})")]
    DateOlderThanLatestRelease {
        /// The date of the release being promoted.
        date: ReleaseDate,
        /// The version of the latest release in the changelog.
        latest_version: ReleaseVersion,
        /// The date of the latest release in the changelog.
        latest_date: ReleaseDate,
    },
    /// There are no unreleased changes and the release wasn't tagged with [`ReleaseTag::NoChanges`].
    #[error("Could not promote unreleased to release version {0} because there are no unreleased changes (use the [NO CHANGES] tag to create a release without changes)")]
    NoChanges(ReleaseVersion),
}

/// Options for customizing the details of a promoted release.
#[derive(Debug)]
pub struct PromoteOptions {
    version: ReleaseVersion,
    date: Option<ReleaseDate>,
    tag: Option<ReleaseTag>,
    link: Option<ReleaseLink>,
}

impl PromoteOptions {
    /// Construct a new [`PromoteOptions`] instance.
    #[must_use]
    pub fn new(version: ReleaseVersion) -> Self {
        Self {
            version,
            date: None,
            tag: None,
            link: None,
        }
    }

    /// Set the date to use when promoting the release.
    #[must_use]
    pub fn with_date(mut self, date: ReleaseDate) -> Self {
        self.date = Some(date);
        self
    }

    /// Set the release tag to use when promoting the release.
    #[must_use]
    pub fn with_tag(mut self, tag: ReleaseTag) -> Self {
        self.tag = Some(tag);
        self
    }

    /// Set the link to use when promoting the release.
    #[must_use]
    pub fn with_link(mut self, link: ReleaseLink) -> Self {
        self.link = Some(link);
        self
    }
}
