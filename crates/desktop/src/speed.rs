//! Times the work behind everyday actions in a large workspace.
//!
//! ```sh
//! cargo test --release -p flowstate-desktop --locked measure_speed -- --ignored --nocapture
//! ```
use crate::app::{App, Page};
use eframe::egui;
use egui_kittest::Harness;
use flowstate_application::Command;
use flowstate_domain::{Note, Task};
use std::time::{Duration, Instant};

const NOTES: usize = 2000;
const FOLDERS: usize = 60;

fn body(index: usize, paragraphs: usize) -> String {
    let mut text = format!("---\ntags: topic-{}\n---\n\n# Note {index}\n\n", index % 40);
    for part in 0..paragraphs {
        text.push_str(&format!(
            "## Section {part}\n\nThe current through a resistor follows from the voltage, see \
             [[Note {}]] and #topic-{}. A second sentence with **bold words**, `code` and the \
             inline formula $U = R \\cdot I$ makes the paragraph long enough to wrap.\n\n\
             $$P_{{{part}}} = \\frac{{U^2}}{{R}}$$\n\n- first point\n- [ ] second point\n\n",
            (index * 7 + part) % NOTES,
            part % 40,
        ));
    }
    text
}

fn seed(directory: &std::path::Path) -> std::path::PathBuf {
    let path = directory.join("speed.db");
    let vault = directory.join("vault");
    for index in 0..NOTES {
        let folder = vault.join(format!("Folder {}", index % FOLDERS));
        std::fs::create_dir_all(&folder).unwrap();
        let paragraphs = if index == 0 { 260 } else { 12 };
        std::fs::write(
            folder.join(format!("Note {index}.md")),
            body(index, paragraphs),
        )
        .unwrap();
    }
    let mut store = flowstate_storage::Store::open(&path).unwrap();
    let folders: Vec<_> = std::fs::read_dir(&vault)
        .unwrap()
        .map(|entry| entry.unwrap().path())
        .collect();
    // Each folder is its own import, so a batch stays within the import limit.
    for folder in folders {
        store.import_markdown(&[folder]).unwrap();
    }
    for index in 0..50 {
        store
            .save_task(&Task {
                title: format!("Task {index}"),
                ..Default::default()
            })
            .unwrap();
    }
    path
}

struct Timing {
    rows: Vec<(String, Duration)>,
}
impl Timing {
    /// The median of `runs` timings, so that one slow run doesn't decide the result.
    fn take(&mut self, name: &str, runs: usize, mut action: impl FnMut()) {
        let mut times: Vec<Duration> = (0..runs)
            .map(|_| {
                let start = Instant::now();
                action();
                start.elapsed()
            })
            .collect();
        times.sort_unstable();
        self.rows.push((name.into(), times[times.len() / 2]));
    }
}

fn settle(harness: &mut Harness<'_, App>, done: impl Fn(&App) -> bool) {
    let start = Instant::now();
    while !done(harness.state()) {
        assert!(start.elapsed() < Duration::from_secs(20), "no answer");
        frame(harness);
        std::thread::sleep(Duration::from_micros(200));
    }
}

/// Steps without the app's own frame limiter, which would hide how long a frame takes.
fn frame(harness: &mut Harness<'_, App>) {
    harness.state_mut().last_frame = Instant::now() - Duration::from_secs(1);
    harness.step();
}

#[test]
#[ignore = "prints timings for a workspace with 2000 notes; run in release mode"]
fn measure_speed() {
    let directory = tempfile::tempdir().unwrap();
    let path = seed(directory.path());
    let mut timing = Timing { rows: Vec::new() };
    let start = Instant::now();
    let mut harness = Harness::builder()
        .with_size(egui::vec2(1360., 900.))
        .build_eframe(|cc| App::new(cc, path.clone()));
    settle(&mut harness, |app| app.ready);
    timing
        .rows
        .push(("start until ready".into(), start.elapsed()));
    for (name, page) in [
        ("Home", Page::Home),
        ("Notes", Page::Notes),
        ("Graph", Page::Graph),
        ("Tasks", Page::Tasks),
    ] {
        harness.state_mut().page = page;
        timing.take(&format!("{name}: first frame"), 1, || frame(&mut harness));
        frame(&mut harness);
        timing.take(&format!("{name}: frame"), 15, || frame(&mut harness));
    }
    if std::env::var_os("FLOWSTATE_PROFILE_START").is_some() {
        return;
    }
    let find = |app: &App, title: &str| -> i64 {
        let notes = &app.workspace.notes;
        notes.iter().find(|note| note.title == title).unwrap().id
    };
    let long = find(harness.state(), "Note 0");
    let mut next = 1;
    timing.take("open a 5 KB note", 9, || {
        let id = find(harness.state(), &format!("Note {next}"));
        next += 1;
        harness.state_mut().open_note(id);
        frame(&mut harness);
    });
    timing.take("open a 100 KB note", 1, || {
        harness.state_mut().open_note(long);
        frame(&mut harness);
    });
    for _ in 0..5 {
        frame(&mut harness);
    }
    let long_runs = if std::env::var_os("FLOWSTATE_PROFILE").is_some() {
        400
    } else {
        15
    };
    timing.take("100 KB note: preview frame", long_runs, || {
        frame(&mut harness)
    });
    harness.state_mut().reader.editing = true;
    for _ in 0..5 {
        frame(&mut harness);
    }
    timing.take("100 KB note: edit frame", 15, || frame(&mut harness));
    timing.take("100 KB note: one keystroke", 15, || {
        let app = harness.state_mut();
        app.editor.content.push('x');
        app.changed();
        frame(&mut harness);
    });
    harness.state_mut().save();
    settle(&mut harness, |app| !app.saving);
    timing.take("save a 100 KB note", 9, || {
        let app = harness.state_mut();
        app.editor.content.push('y');
        app.changed();
        app.save();
        settle(&mut harness, |app| !app.saving);
    });
    harness.state_mut().page = Page::Tasks;
    frame(&mut harness);
    timing.take("tick a task until shown", 9, || {
        let app = harness.state();
        let (id, completed) = (app.workspace.tasks[0].id, app.workspace.tasks[0].completed);
        app.send(Command::SetTaskCompleted {
            id,
            completed: !completed,
        });
        settle(&mut harness, |app| {
            let task = app.workspace.tasks.iter().find(|task| task.id == id);
            task.is_none_or(|task| task.completed != completed)
        });
        frame(&mut harness);
    });
    timing.take("search", 9, || {
        let app = harness.state_mut();
        app.results = None;
        app.search = "resistor".into();
        app.send(Command::Search("resistor".into()));
        settle(&mut harness, |app| app.results.is_some());
    });
    let before = std::fs::metadata(&path).unwrap().len();
    {
        // An hour of typing with an autosave every few seconds.
        let mut store = flowstate_storage::Store::open(&path).unwrap();
        let mut note: Note = store.note(long).unwrap();
        for index in 0..200 {
            note.content.push_str(&format!("{index} "));
            note = store.save_note(&note).unwrap();
        }
        store.check().unwrap();
    }
    drop(harness);
    let after = std::fs::metadata(&path).unwrap().len();
    println!("\n{:<34}{:>12}", "action", "ms");
    for (name, time) in &timing.rows {
        println!("{name:<34}{:>12.2}", time.as_secs_f64() * 1000.);
    }
    println!(
        "{:<34}{:>12.2}",
        "200 autosaves add (MB)",
        after.saturating_sub(before) as f64 / 1e6
    );
}
