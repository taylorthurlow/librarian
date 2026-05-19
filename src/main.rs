use console::{style, Term};
use dialoguer::MultiSelect;
use serde::Deserialize;
use std::collections::{BTreeMap, BTreeSet};
use std::env;
use std::fs;
use std::os::unix::fs as unix_fs;
use std::path::{Path, PathBuf};
use std::process;

const DEFAULT_SHARED_KNOWLEDGE_DIR: &str = "~/.dotfiles/claude/shared-knowledge";
const DEFAULT_RULES_DIR: &str = ".claude/rules";

#[derive(Debug, Deserialize, Default)]
struct Config {
    shared_knowledge_dir: Option<String>,
    rules_dir: Option<String>,
}

impl Config {
    fn shared_knowledge_dir(&self) -> PathBuf {
        let raw = self
            .shared_knowledge_dir
            .as_deref()
            .unwrap_or(DEFAULT_SHARED_KNOWLEDGE_DIR);
        expand_tilde(raw)
    }

    fn rules_dir(&self) -> PathBuf {
        let raw = self
            .rules_dir
            .as_deref()
            .unwrap_or(DEFAULT_RULES_DIR);
        PathBuf::from(raw)
    }
}

fn expand_tilde(path: &str) -> PathBuf {
    if let Some(rest) = path.strip_prefix("~/") {
        let home = env::var("HOME").expect("HOME environment variable not set");
        Path::new(&home).join(rest)
    } else {
        PathBuf::from(path)
    }
}

fn config_path() -> PathBuf {
    let config_home = env::var("XDG_CONFIG_HOME").unwrap_or_else(|_| {
        let home = env::var("HOME").expect("HOME environment variable not set");
        format!("{}/.config", home)
    });
    Path::new(&config_home).join("librarian/config.toml")
}

fn default_config_contents() -> String {
    format!(
        "shared_knowledge_dir = \"{}\"\nrules_dir = \"{}\"\n",
        DEFAULT_SHARED_KNOWLEDGE_DIR, DEFAULT_RULES_DIR
    )
}

fn load_config() -> Config {
    let path = config_path();

    if !path.exists() {
        if let Some(parent) = path.parent() {
            if let Err(e) = fs::create_dir_all(parent) {
                eprintln!("Warning: could not create {}: {}", parent.display(), e);
                return Config::default();
            }
        }
        let contents = default_config_contents();
        if let Err(e) = fs::write(&path, &contents) {
            eprintln!("Warning: could not write {}: {}", path.display(), e);
        } else {
            eprintln!("Created default config at {}", path.display());
        }
        return Config::default();
    }

    let Ok(contents) = fs::read_to_string(&path) else {
        return Config::default();
    };
    match toml::from_str(&contents) {
        Ok(config) => config,
        Err(e) => {
            eprintln!(
                "Warning: failed to parse {}: {}",
                path.display(),
                e
            );
            Config::default()
        }
    }
}

/// Discover all available topics (root-level .md files in the shared knowledge directory).
fn discover_topics(shared_dir: &Path) -> Vec<String> {
    let Ok(entries) = fs::read_dir(shared_dir) else {
        return Vec::new();
    };

    let mut topics: Vec<String> = entries
        .filter_map(|e| e.ok())
        .filter(|e| {
            e.path().is_file()
                && e.path().extension().is_some_and(|ext| ext == "md")
        })
        .filter_map(|e| {
            e.path()
                .file_stem()
                .map(|s| s.to_string_lossy().into_owned())
        })
        .collect();

    topics.sort();
    topics
}

#[derive(Debug)]
struct LinkedTopic {
    name: String,
    broken: bool,
}

/// Scan the project's rules directory for symlinks pointing into the shared knowledge directory.
fn discover_linked_topics(rules_dir: &Path, shared_dir: &Path) -> Vec<LinkedTopic> {
    let Ok(entries) = fs::read_dir(rules_dir) else {
        return Vec::new();
    };

    entries
        .filter_map(|e| e.ok())
        .filter_map(|entry| {
            let path = entry.path();
            let Ok(target) = fs::read_link(&path) else {
                return None;
            };

            let broken = !path.exists();

            // Normalize for comparison: resolve the target if relative
            let resolved = if target.is_absolute() {
                target.clone()
            } else {
                rules_dir.join(&target)
            };

            let Ok(canonical_shared) = fs::canonicalize(shared_dir) else {
                return None;
            };

            // For broken symlinks we can't canonicalize, so check the raw target instead
            let points_into_shared = if broken {
                target
                    .to_string_lossy()
                    .contains(&shared_dir.to_string_lossy().as_ref())
                    || resolved
                        .to_string_lossy()
                        .starts_with(&canonical_shared.to_string_lossy().as_ref())
            } else {
                fs::canonicalize(&resolved)
                    .ok()
                    .is_some_and(|canon| canon.starts_with(&canonical_shared))
            };

            if !points_into_shared {
                return None;
            }

            let name = path
                .file_stem()
                .map(|s| s.to_string_lossy().into_owned())?;

            Some(LinkedTopic { name, broken })
        })
        .collect()
}

/// Find topics that have a conflicting (non-managed) file in the rules directory.
/// A conflict is a file at `rules_dir/<topic>.md` that is either a regular file
/// or a symlink pointing somewhere other than the shared knowledge directory.
fn find_conflicting_topics(
    topics: &[String],
    rules_dir: &Path,
    linked_topics: &BTreeMap<&str, bool>,
) -> BTreeSet<String> {
    topics
        .iter()
        .filter(|topic| {
            if linked_topics.contains_key(topic.as_str()) {
                return false;
            }
            let path = rules_dir.join(format!("{}.md", topic));
            path.exists() || path.symlink_metadata().is_ok()
        })
        .cloned()
        .collect()
}

fn print_help() {
    println!("librarian - manage shared knowledge symlinks for Claude Code");
    println!();
    println!("Symlinks shared knowledge topics into the current project's rules directory.");
    println!();
    println!("Usage: librarian");
    println!();
    println!("Options:");
    println!("  -h, --help  Show this help message");
    println!();
    println!("Configuration:");
    println!("  {}", config_path().display());
    println!();
    println!("  shared_knowledge_dir = \"{}\"  # source of topic .md files", DEFAULT_SHARED_KNOWLEDGE_DIR);
    println!("  rules_dir            = \"{}\"          # relative to project root", DEFAULT_RULES_DIR);
}

fn main() {
    let args: Vec<String> = env::args().skip(1).collect();
    if args.iter().any(|a| a == "-h" || a == "--help") {
        print_help();
        return;
    }

    let config = load_config();

    let shared_dir = config.shared_knowledge_dir();
    if !shared_dir.is_dir() {
        eprintln!(
            "Shared knowledge directory not found: {}",
            shared_dir.display()
        );
        process::exit(1);
    }

    let cwd = env::current_dir().expect("could not determine current directory");
    let rules_dir = cwd.join(config.rules_dir());

    let topics = discover_topics(&shared_dir);
    if topics.is_empty() {
        eprintln!(
            "No topics found in {}",
            shared_dir.display()
        );
        process::exit(1);
    }

    let linked = discover_linked_topics(&rules_dir, &shared_dir);
    let linked_map: BTreeMap<&str, bool> = linked
        .iter()
        .map(|lt| (lt.name.as_str(), lt.broken))
        .collect();

    let conflicting = find_conflicting_topics(&topics, &rules_dir, &linked_map);

    if !conflicting.is_empty() {
        println!(
            "{}",
            style("Skipped (file already exists in .claude/rules/):").dim()
        );
        for topic in &conflicting {
            println!("  {}", style(format!("  {} [file exists]", topic)).dim());
        }
        println!();
    }

    // Only include non-conflicting topics in the interactive list
    let selectable_topics: Vec<&String> = topics
        .iter()
        .filter(|t| !conflicting.contains(t.as_str()))
        .collect();

    if selectable_topics.is_empty() {
        println!("No selectable topics available.");
        return;
    }

    let labels: Vec<String> = selectable_topics
        .iter()
        .map(|topic| {
            if linked_map.get(topic.as_str()) == Some(&true) {
                format!("{} {}", topic, style("[broken symlink]").red())
            } else {
                topic.to_string()
            }
        })
        .collect();

    let defaults: Vec<bool> = selectable_topics
        .iter()
        .map(|topic| linked_map.contains_key(topic.as_str()))
        .collect();

    // Restore the terminal cursor if the process is interrupted during the prompt
    ctrlc::set_handler(move || {
        let _ = Term::stdout().show_cursor();
        process::exit(130);
    })
    .expect("failed to set Ctrl+C handler");

    let selections = MultiSelect::new()
        .with_prompt("Select shared knowledge topics for this project")
        .items(&labels)
        .defaults(&defaults)
        .interact_opt();

    let _ = Term::stdout().show_cursor();

    let selected_indices = match selections {
        Ok(Some(indices)) => indices,
        Ok(None) | Err(_) => {
            println!("Cancelled.");
            return;
        }
    };

    let selected_topics: Vec<&str> = selected_indices
        .iter()
        .map(|&i| selectable_topics[i].as_str())
        .collect();

    // Determine what to add and remove
    let to_add: Vec<&str> = selected_topics
        .iter()
        .filter(|t| !linked_map.contains_key(**t))
        .copied()
        .collect();

    let to_remove: Vec<&str> = selectable_topics
        .iter()
        .filter(|t| linked_map.contains_key(t.as_str()) && !selected_topics.contains(&t.as_str()))
        .map(|t| t.as_str())
        .collect();

    if to_add.is_empty() && to_remove.is_empty() {
        println!("No changes needed.");
        return;
    }

    // Ensure .claude/rules/ exists
    if !to_add.is_empty() {
        if let Err(e) = fs::create_dir_all(&rules_dir) {
            eprintln!("Failed to create {}: {}", rules_dir.display(), e);
            process::exit(1);
        }
    }

    for topic in &to_remove {
        let link_path = rules_dir.join(format!("{}.md", topic));
        match fs::remove_file(&link_path) {
            Ok(()) => println!("  {} {}", style("Removed").red(), topic),
            Err(e) => eprintln!("  Failed to remove {}: {}", link_path.display(), e),
        }
    }

    for topic in &to_add {
        let source = shared_dir.join(format!("{}.md", topic));
        let link_path = rules_dir.join(format!("{}.md", topic));
        match unix_fs::symlink(&source, &link_path) {
            Ok(()) => println!("  {} {}", style("Added").green(), topic),
            Err(e) => eprintln!("  Failed to link {}: {}", link_path.display(), e),
        }
    }
}
