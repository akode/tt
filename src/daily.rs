use anyhow::Result;
use askama::Template;
use markdown::mdast::{Heading, List, ListItem, Node, Paragraph, Text};
use markdown::{ParseOptions, to_mdast};
use serde::Deserialize;
use std::collections::HashSet;
use std::fs::File;
use std::ops::Add;
use std::path::PathBuf;
use yaml_front_matter::{Document, YamlFrontMatter};

use regex::Regex;

#[derive(Template)]
#[template(path = "daily.md")]
struct DailyTemplate<'a> {
    date: &'a str,
}

#[derive(Deserialize)]
struct Frontmatter {
    date: Option<String>,
}

/// Creates a daily note based on a template file.
pub fn create_daily(path: PathBuf, offset: Option<i64>) -> Result<()> {
    let today = chrono::Utc::now()
        .date_naive()
        .add(chrono::TimeDelta::days(offset.unwrap_or(0_i64)))
        .format("%Y-%m-%d")
        .to_string();
    let daily = DailyTemplate { date: &today };
    let path = path.join(PathBuf::from(format!("{today}.md", today = today)));
    let mut file = File::create_new(path).expect("Unable to create daily note file");
    daily
        .write_into(&mut file)
        .expect("Unable to write to stdout");
    Ok(())
}

/// Finds lists in daily notes markdown file and sums up the total time spent.
pub fn sum_time_slots(file_name: PathBuf) -> Result<()> {
    let path = PathBuf::from(file_name);
    let content = std::fs::read_to_string(path).expect("Unable to read daily note file");
    let document: Document<Frontmatter> = YamlFrontMatter::parse::<Frontmatter>(&content).unwrap();
    let mdast =
        to_mdast(&document.content, &ParseOptions::default()).expect("Unable to parse markdown");
    if let Some(nodes) = mdast.children() {
        for (heading, total) in process_nodes(nodes)? {
            println!("{heading}: {total}");
        }
    }
    Ok(())
}

/// Extracts the plain text from a heading node's children.
fn heading_text(children: &Vec<Node>) -> String {
    children
        .iter()
        .filter_map(|node| match node {
            Node::Text(Text { value, position: _ }) => Some(value.as_str()),
            _ => None,
        })
        .collect::<Vec<&str>>()
        .join("")
        .trim()
        .to_string()
}

#[derive(Clone)]
struct TimeEntry {
    start: chrono::NaiveTime,
    end: Option<chrono::NaiveTime>,
    line: usize,
    text: String,
}

struct PendingEntry {
    start: chrono::NaiveTime,
    line: usize,
    text: String,
}

#[derive(Default)]
struct TimeScan {
    total: f32,
    pending: Option<PendingEntry>,
}

impl TimeScan {
    fn add_entry(&mut self, entry: TimeEntry) {
        if let Some(pending) = self.pending.take() {
            self.total += time_diff_hours(pending.start, entry.start);
        }

        if let Some(end) = entry.end {
            self.total += time_diff_hours(entry.start, end);
        } else {
            self.pending = Some(PendingEntry {
                start: entry.start,
                line: entry.line,
                text: entry.text,
            });
        }
    }

    fn finish(self) -> Result<f32> {
        if let Some(pending) = self.pending {
            return Err(anyhow::anyhow!(
                "Missing end time for entry on line {}: {}",
                pending.line,
                pending.text
            ));
        }

        Ok(self.total)
    }
}

fn time_diff_hours(start: chrono::NaiveTime, end: chrono::NaiveTime) -> f32 {
    let duration = end - start;
    duration.num_minutes() as f32 / 60.0
}

fn extract_time_entry(nodes: &Vec<Node>) -> Option<TimeEntry> {
    let re = Regex::new(r"(?<start>[0-9]{1,2}:[0-5][0-9])(?: - (?<end>[0-9]{1,2}:[0-5][0-9]))?:")
        .expect("Invalid regex");

    for node in nodes {
        match node {
            Node::Text(Text { value, position }) => {
                if let Some(captures) = re.captures(value) {
                    let start_str = captures.name("start").unwrap().as_str();
                    let start = chrono::NaiveTime::parse_from_str(start_str, "%H:%M")
                        .expect("Invalid start time format");
                    let end = captures.name("end").map(|end| {
                        chrono::NaiveTime::parse_from_str(end.as_str(), "%H:%M")
                            .expect("Invalid end time format")
                    });
                    let line = position
                        .as_ref()
                        .map(|position| position.start.line)
                        .unwrap_or(0);

                    return Some(TimeEntry {
                        start,
                        end,
                        line,
                        text: value.clone(),
                    });
                }
            }
            Node::Paragraph(Paragraph {
                children,
                position: _,
            }) => {
                if let Some(entry) = extract_time_entry(children) {
                    return Some(entry);
                }
            }
            _ => {}
        }
    }

    None
}

fn first_text_with_line(nodes: &Vec<Node>, fallback_line: usize) -> (String, usize) {
    for node in nodes {
        match node {
            Node::Text(Text { value, position }) => {
                let line = position
                    .as_ref()
                    .map(|position| position.start.line)
                    .unwrap_or(fallback_line);
                return (value.clone(), line);
            }
            Node::Paragraph(Paragraph {
                children,
                position: _,
            })
            | Node::ListItem(ListItem {
                children,
                position: _,
                spread: _,
                checked: _,
            })
            | Node::Heading(Heading {
                children,
                position: _,
                depth: _,
            })
            | Node::List(List {
                children,
                position: _,
                ordered: _,
                start: _,
                spread: _,
            }) => {
                let (text, line) = first_text_with_line(children, fallback_line);
                if !text.is_empty() {
                    return (text, line);
                }
            }
            _ => {}
        }
    }

    ("<empty entry>".to_string(), fallback_line)
}

fn scan_list_items(items: &Vec<Node>, scan: &mut TimeScan) -> Result<()> {
    for node in items {
        match node {
            Node::ListItem(ListItem {
                children,
                position,
                spread: _,
                checked: _,
            }) => {
                if let Some(entry) = extract_time_entry(children) {
                    scan.add_entry(entry);
                } else if scan.pending.is_some() {
                    let pending = scan.pending.as_ref().expect("Pending entry must exist");
                    let fallback_line = position
                        .as_ref()
                        .map(|position| position.start.line)
                        .unwrap_or(0);
                    let (text, line) = first_text_with_line(children, fallback_line);
                    return Err(anyhow::anyhow!(
                        "Missing end time for entry on line {}: {}. Next entry on line {} has no time: {}",
                        pending.line,
                        pending.text,
                        line,
                        text
                    ));
                }

                for child in children {
                    if let Node::List(List {
                        children,
                        position: _,
                        ordered: _,
                        start: _,
                        spread: _,
                    }) = child
                    {
                        scan_list_items(children, scan)?;
                    }
                }
            }
            Node::List(List {
                children,
                position: _,
                ordered: _,
                start: _,
                spread: _,
            }) => scan_list_items(children, scan)?,
            _ => {}
        }
    }

    Ok(())
}

/// Recursively processes list items to find time slots and sum their durations.
fn list_time_total(items: &Vec<Node>) -> Result<f32> {
    let mut scan = TimeScan::default();
    scan_list_items(items, &mut scan)?;
    scan.finish()
}

/// Collects time totals per H2 heading in file order.
fn process_nodes(items: &Vec<Node>) -> Result<Vec<(String, f32)>> {
    let mut totals = Vec::new();
    let mut seen_headings = HashSet::new();
    let mut current_heading: Option<String> = None;

    for node in items {
        match node {
            Node::Heading(Heading {
                children,
                position: _,
                depth,
            }) if *depth == 2 => {
                let heading = heading_text(children);
                if !seen_headings.insert(heading.clone()) {
                    return Err(anyhow::anyhow!("Fix duplicate heading: {}", heading));
                }
                totals.push((heading.clone(), 0.0));
                current_heading = Some(heading);
            }
            Node::List(List {
                children,
                position: _,
                ordered: _,
                start: _,
                spread: _,
            }) => {
                let section = current_heading
                    .clone()
                    .unwrap_or_else(|| "Ungrouped".to_string());
                let subtotal = list_time_total(children)?;

                if subtotal > 0.0 {
                    if let Some((_, total)) = totals
                        .iter_mut()
                        .rev()
                        .find(|(heading, _)| *heading == section)
                    {
                        *total += subtotal;
                    } else {
                        totals.push((section, subtotal));
                    }
                }
            }
            _ => {}
        }
    }

    Ok(totals)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn process_nodes_sums_all_times_across_headings_current_behavior() {
        let path = PathBuf::from("test-daily.md");
        let content = std::fs::read_to_string(path).expect("Unable to read daily note file");
        let document: Document<Frontmatter> =
            YamlFrontMatter::parse::<Frontmatter>(&content).unwrap();
        let mdast = to_mdast(&document.content, &ParseOptions::default())
            .expect("Unable to parse markdown");
        if let Some(nodes) = mdast.children() {
            let count = process_nodes(nodes).unwrap();
            assert_eq!(
                count,
                vec![("Work".to_string(), 2.5), ("Home".to_string(), 0.5)]
            );
        }
    }

    #[test]
    fn process_nodes_errors_when_open_entry_is_not_followed_by_timed_entry() {
        let content = r#"---
date: 2026-06-06
---

## Work

- 14:00: Quick discussion
- NotATime
"#;

        let document: Document<Frontmatter> =
            YamlFrontMatter::parse::<Frontmatter>(content).unwrap();
        let mdast = to_mdast(&document.content, &ParseOptions::default())
            .expect("Unable to parse markdown");

        if let Some(nodes) = mdast.children() {
            let err = process_nodes(nodes).unwrap_err().to_string();
            assert!(err.contains("Missing end time for entry on line"));
            assert!(err.contains("14:00: Quick discussion"));
            assert!(err.contains("NotATime"));
        }
    }
}
