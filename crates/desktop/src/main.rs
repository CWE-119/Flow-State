#![cfg_attr(
    all(target_os = "windows", not(debug_assertions)),
    windows_subsystem = "windows"
)]
mod annotations;
mod app;
mod appearance;
mod assistant;
mod audio;
mod cad;
mod canvas;
mod canvas_render;
mod catalog;
mod cells;
mod checker;
mod circuit;
mod circuit_canvas;
mod coach;
mod connections;
mod continuity;
mod dashboard;
mod dock;
mod document;
mod exam;
mod explorer;
mod export;
mod features;
mod forms;
mod formula;
mod glossary;
mod graph;
mod graphics;
mod handwriting;
mod help;
mod intelligence;
mod latex;
mod learning;
mod linter;
mod local_ai;
mod math;
mod note_style;
mod notes;
mod paper;
mod planner;
mod plots;
mod quiz;
mod reader;
mod related;
mod schemdraw;
#[cfg(test)]
mod screenshots;
mod settings;
mod shortcuts;
#[cfg(test)]
mod speed;
mod study_availability;
mod study_sources;
mod study_week;
mod syntax;
mod tabs;
mod tasks;
mod theme;
mod updates;
mod views;
mod vim;
mod wavedrom;
mod widgets;
use anyhow::{Context, Result};
use clap::{Parser, Subcommand};
use std::path::{Path, PathBuf};
#[derive(Parser)]
#[command(
    name = "flowstate",
    version,
    about = "Local-first Rust workspace for notes, focus, diagrams, and AI assistance"
)]
struct Args {
    /// Native workspace database. Defaults to a separate native user-data directory.
    #[arg(long)]
    db: Option<PathBuf>,
    #[command(subcommand)]
    command: Option<Action>,
}
#[derive(Subcommand)]
enum Action {
    /// Copy an Electron or native workspace into a NEW database; source is untouched.
    Migrate {
        source: PathBuf,
        destination: PathBuf,
    },
    /// Check the native database and print record counts.
    Check,
    /// Run the built-in linter across all notes in the native database.
    Lint,
    /// Export selected notes in a portable JSON bundle.
    Share {
        #[arg(long, required = true, value_delimiter = ',')]
        notes: Vec<i64>,
        output: PathBuf,
    },
    /// Import a portable sharing bundle without overwriting existing notes.
    Import { input: PathBuf },
    /// Create and verify a SQLite backup at a NEW destination.
    Backup { output: PathBuf },
    /// Execute an explicitly selected sandboxed text-transform plugin.
    Plugin {
        manifest: PathBuf,
        input: PathBuf,
        output: PathBuf,
    },
    /// Run a complete isolated storage/command/plugin smoke test.
    Smoke,
}
/// The native workspace. FlowState was called FocusFlow; an existing workspace in the
/// old data directory keeps opening until one exists under the new name.
fn default_path() -> Result<PathBuf> {
    let workspace = |organization: &str, application: &str| {
        directories::ProjectDirs::from("org", organization, application)
            .map(|dirs| dirs.data_local_dir().join("workspace.db"))
    };
    let current = workspace("FlowState", "FlowState Native")
        .context("Could not locate user data directory; pass --db")?;
    if !current.exists()
        && let Some(legacy) = workspace("FocusFlow", "FocusFlow Native")
        && legacy.exists()
    {
        return Ok(legacy);
    }
    Ok(current)
}

fn write_crash_report(path: &Path, details: std::fmt::Arguments<'_>) {
    let now = chrono::Utc::now();
    let report = path.with_extension(format!("crash-{}.log", now.format("%Y%m%dT%H%M%S%.3fZ")));
    let contents = format!(
        "Flow State {} · {now}\n\n{details}\n",
        env!("CARGO_PKG_VERSION")
    );
    if flowstate_storage::write_new_file(&report, contents.as_bytes()).is_ok() {
        eprintln!("Flow State crash report written to {}", report.display());
    }
}

fn main() -> Result<()> {
    #[cfg(all(target_os = "windows", not(debug_assertions)))]
    if std::env::args_os().len() > 1 {
        unsafe extern "system" {
            fn AttachConsole(dw_process_id: u32) -> i32;
        }
        // Attach to the caller's terminal for CLI subcommands (`smoke`, `lint`, `check`),
        // while keeping double-click GUI launches free of a flashing console window.
        unsafe {
            let _ = AttachConsole(u32::MAX);
        }
    }
    let args = Args::parse();
    if let Some(Action::Migrate {
        source,
        destination,
    }) = &args.command
    {
        println!(
            "{}",
            serde_json::to_string_pretty(&flowstate_storage::migrate_copy(source, destination)?)?
        );
        return Ok(());
    }
    if let Some(Action::Plugin {
        manifest,
        input,
        output,
    }) = &args.command
    {
        anyhow::ensure!(
            std::fs::metadata(input)?.len() <= flowstate_domain::MAX_TEXT as u64,
            "Input too large"
        );
        let plugin = flowstate_plugins::Plugin::load(manifest)?;
        flowstate_storage::write_new_file(
            output,
            plugin
                .transform(&std::fs::read_to_string(input)?)?
                .as_bytes(),
        )?;
        return Ok(());
    }
    if matches!(args.command, Some(Action::Smoke)) {
        return smoke();
    }
    let path = args.db.unwrap_or(default_path()?);
    match args.command {
        Some(Action::Check) => {
            anyhow::ensure!(
                path.is_file(),
                "Workspace does not exist: {}",
                path.display()
            );
            let store = flowstate_storage::Store::open(&path)?;
            store.check()?;
            let w = store.workspace()?;
            println!(
                "Integrity OK: {} notes, {} tasks, {} cards, {} drawings",
                w.notes.len(),
                w.tasks.len(),
                w.cards.len(),
                w.drawings.len()
            );
        }
        Some(Action::Lint) => {
            anyhow::ensure!(
                path.is_file(),
                "Workspace does not exist: {}",
                path.display()
            );
            let store = flowstate_storage::Store::open(&path)?;
            let w = store.workspace()?;
            let engine = flowstate_domain::linter::LintEngine::with_builtin_rules();
            let diags = linter::lint_workspace(&engine, &w, None);
            let mut errors = 0usize;
            let mut warnings = 0usize;
            let mut suggestions = 0usize;
            for d in &diags {
                match d.severity {
                    flowstate_domain::linter::Severity::Error => errors += 1,
                    flowstate_domain::linter::Severity::Warning => warnings += 1,
                    flowstate_domain::linter::Severity::Suggestion => suggestions += 1,
                }
                println!(
                    "[{}] {} ({}) {}:{}:{} - {}",
                    d.severity.label().to_uppercase(),
                    d.code,
                    d.category.label(),
                    d.note_title,
                    d.line,
                    d.column,
                    d.message
                );
            }
            println!(
                "Lint complete: {} notes checked, {} errors, {} warnings, {} suggestions",
                w.notes.len(),
                errors,
                warnings,
                suggestions
            );
            if errors > 0 {
                anyhow::bail!("{errors} lint error(s) found");
            }
        }
        Some(Action::Share { notes, output }) => {
            let mut s = flowstate_application::Service::open(&path)?;
            s.execute(flowstate_application::Command::ExportBundle {
                ids: notes,
                path: output,
            })?;
        }
        Some(Action::Import { input }) => {
            let mut s = flowstate_application::Service::open(&path)?;
            s.execute(flowstate_application::Command::ImportBundle(input))?;
        }
        Some(Action::Backup { output }) => {
            flowstate_storage::Store::open(&path)?.backup(&output)?
        }
        None => {
            updates::remember_executable();
            let panic_path = path.clone();
            let default_hook = std::panic::take_hook();
            std::panic::set_hook(Box::new(move |panic| {
                default_hook(panic);
                write_crash_report(
                    &panic_path,
                    format_args!("{panic}\n\n{}", std::backtrace::Backtrace::force_capture()),
                );
            }));
            let icon =
                eframe::icon_data::from_png_bytes(include_bytes!("../assets/flow-state.png"))
                    .expect("Flow State icon should decode");
            let options = eframe::NativeOptions {
                viewport: eframe::egui::ViewportBuilder::default()
                    .with_title("Flow State · Native Workspace")
                    .with_icon(icon)
                    // Matches flowstate.desktop, so launchers and docks show the app's icon.
                    .with_app_id("flowstate")
                    .with_inner_size([1360., 900.])
                    .with_min_inner_size([520., 600.]),
                // With vsync, a frame drawn while the window is on a hidden workspace waits
                // for the compositor forever (Wayland sends no frame callbacks to hidden
                // windows), so the app stops answering and the desktop reports it as not
                // responding. The app paces its own frames instead (see `App::pace`).
                vsync: false,
                ..Default::default()
            };
            let result = eframe::run_native(
                "Flow State",
                options,
                Box::new(|cc| Ok(Box::new(app::App::new(cc, path.clone())))),
            );
            if let Err(error) = result {
                write_crash_report(&path, format_args!("{error:?}"));
                return Err(anyhow::anyhow!("Desktop failed: {error}"));
            }
            updates::restart_if_requested();
        }
        _ => unreachable!(),
    }
    Ok(())
}
fn smoke() -> Result<()> {
    let dir = std::env::temp_dir().join(format!("flowstate-smoke-{}", uuid::Uuid::new_v4()));
    std::fs::create_dir(&dir)?;
    let result = (|| -> Result<()> {
        let path = dir.join("workspace.db");
        let mut service = flowstate_application::Service::open(&path)?;
        let events = service.execute(flowstate_application::Command::SaveNote(
            flowstate_domain::Note {
                title: "Smoke note".into(),
                content: flowstate_domain::diagrams::TEMPLATES[0].1.into(),
                ..Default::default()
            },
        ))?;
        let id = events
            .iter()
            .find_map(|e| {
                if let flowstate_application::Event::NoteSaved(n) = e {
                    Some(n.id)
                } else {
                    None
                }
            })
            .context("No saved note")?;
        service.execute(flowstate_application::Command::ExportBundle {
            ids: vec![id],
            path: dir.join("share.json"),
        })?;
        service.execute(flowstate_application::Command::Backup(
            dir.join("backup.db"),
        ))?;
        drop(service);
        let store = flowstate_storage::Store::open(&path)?;
        store.check()?;
        anyhow::ensure!(
            store.note(id)?.content == flowstate_domain::diagrams::TEMPLATES[0].1,
            "Diagram changed in round trip"
        );
        println!("PASS: create, persist, share, verified backup, reopen, lossless ASCII diagram");
        Ok(())
    })();
    let _ = std::fs::remove_dir_all(&dir);
    result
}
