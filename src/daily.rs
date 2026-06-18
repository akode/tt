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

    /// Recursively sums time entries inside list nodes.
/// Recursively processes list items to find time slots and sum their durations.
fn list_time_total(items: &Vec<Node>) -> f32 {
    items.iter().fold(0.0, |acc, node| match node {
        Node::List(List {
            children,
            position: _,
            ordered: _,
            start: _,
            spread: _,
        }) => acc + list_time_total(children),
        Node::ListItem(ListItem {
            children,
            position: _,
            spread: _,
            checked: _,
        }) => acc + list_time_total(children),
        Node::Paragraph(Paragraph {
            children,
            position: _,
        }) => acc + list_time_total(children),
        Node::Text(Text { value, position: _ }) => {
            let re =
                Regex::new(r"(?<start>[0-9]{1,2}:[0-5][0-9]) - (?<end>[0-9]{1,2}:[0-5][0-9]):")
                    .expect("Invalid regex");

            if let Some(captures) = re.captures(value) {
                let start_str = captures.name("start").unwrap().as_str();
                let end_str = captures.name("end").unwrap().as_str();

                let start_time = chrono::NaiveTime::parse_from_str(start_str, "%H:%M")
                    .expect("Invalid start time format");
                let end_time = chrono::NaiveTime::parse_from_str(end_str, "%H:%M")
                    .expect("Invalid end time format");

                let duration = end_time - start_time;
                let hours = duration.num_minutes() as f32 / 60.0;

                acc + hours
            } else {
                acc
            }
        }
        _ => acc,
    })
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
                let subtotal = list_time_total(children);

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
                vec![("Work".to_string(), 2.0), ("Home".to_string(), 0.5)]
            );
        }
    }
}
