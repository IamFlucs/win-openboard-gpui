//! Test runs only: `OPENBOARD_SEED=demo` fills an empty store with the projects the Mac app's
//! screenshots show (`Sources/OpenBoard/Testing/SeedData.swift` upstream), so both apps can be
//! pictured side by side on the same data.

use std::collections::HashMap;

use jiff::ToSpan;
use openboard_core::{CoreError, PinKind, Priority, Project, ProjectStore, TaskKind, TaskStatus, ThemeMode};

use crate::util;

#[derive(Default)]
struct Seed {
    title: &'static str,
    priority: Option<Priority>,
    due: Option<i64>,
    notes: &'static str,
    labels: &'static [&'static str],
    kind: Option<TaskKind>,
    module: Option<&'static str>,
}

fn seed(title: &'static str) -> Seed {
    Seed { title, ..Default::default() }
}

pub fn fill_demo(store: &ProjectStore) -> Result<(), CoreError> {
    if !store.projects(true)?.is_empty() {
        return Ok(());
    }

    // ----- Personal Website -----
    let website = store.create_project("Personal Website".into())?;
    let website = store.update_project(Project {
        key: "WEB".into(),
        icon: "globe".into(),
        theme_colors: vec!["#6E5BF0".into(), "#C45BD8".into()],
        theme_grain: 25,
        ..website
    })?;
    let review = store.create_lane(website.id.clone(), "Review".into(), TaskStatus::Doing)?;
    // Review sits after In Progress, before Done.
    store.move_lane(review.id.clone(), 2)?;
    let mut labels = HashMap::new();
    for (name, color) in [("Design", "pink"), ("Bug", "red"), ("Content", "teal")] {
        labels.insert(name, store.create_label(website.id.clone(), name.into(), color.into())?.id);
    }
    let mut modules = HashMap::new();
    for (name, description) in [
        ("Launch", "Everything the site needs before it goes public."),
        ("Portfolio", "Case studies and project pages."),
        ("Blog", "Posts, RSS, and the newsletter."),
    ] {
        modules.insert(name, store.create_module(website.id.clone(), name.into(), description.into())?.id);
    }
    let about = "Short bio, photo, and **links** to past work.\n\n- [x] Draft the bio\n- [ ] Pick a photo\n- Link the _portfolio_ and set `og:image`\n\n```yaml\nname: Release\non:\n  push:\n    tags: [\"v*\"]  # every version tag\n```";
    fill(store, &website, &labels, &modules, vec![
        (TaskStatus::Backlog, vec![
            Seed { labels: &["Design"], kind: Some(TaskKind::Feature), module: Some("Blog"), ..seed("Dark mode for the blog") },
            Seed { priority: Some(Priority::Low), kind: Some(TaskKind::Feature), module: Some("Blog"), ..seed("Newsletter sign-up form") },
            Seed { due: Some(12), labels: &["Content"], module: Some("Blog"), ..seed("Write a post about the move to Rust") },
        ]),
        (TaskStatus::Todo, vec![
            Seed { priority: Some(Priority::Urgent), due: Some(-2), labels: &["Bug"], kind: Some(TaskKind::Bug), module: Some("Launch"), ..seed("Fix the HTTPS redirect loop") },
            Seed { priority: Some(Priority::Medium), due: Some(5), labels: &["Content"], module: Some("Portfolio"), ..seed("Draft three case studies for the portfolio") },
            Seed { priority: Some(Priority::Low), kind: Some(TaskKind::Improvement), module: Some("Launch"), ..seed("Compress hero images") },
        ]),
        (TaskStatus::Doing, vec![
            Seed { priority: Some(Priority::High), due: Some(0), notes: about, labels: &["Content"], module: Some("Launch"), ..seed("Write the About page") },
        ]),
        (TaskStatus::Done, vec![
            Seed { labels: &["Design"], module: Some("Launch"), ..seed("Pick a font pairing") },
            Seed { labels: &["Design", "Content"], kind: Some(TaskKind::Feature), module: Some("Launch"), ..seed("Sketch the homepage layout") },
        ]),
    ])?;
    let contact = store.create_task(review.id.clone(), "Contact page copy".into(), false)?;
    store.set_task_labels(contact.id.clone(), vec![labels["Content"].clone()])?;
    store.pin_item(PinKind::Task, contact.id)?;
    store.pin_item(PinKind::Module, modules["Launch"].clone())?;

    // ----- Reading List -----
    let reading = store.create_project("Reading List".into())?;
    let reading = store.update_project(Project {
        key: "READ".into(),
        icon: "book".into(),
        theme_colors: vec!["#3D8BF2".into(), "#5FD3C6".into()],
        ..reading
    })?;
    let none = HashMap::new();
    fill(store, &reading, &none, &none, vec![
        (TaskStatus::Backlog, vec![seed("“Thinking in Systems”"), seed("“The Mom Test”")]),
        (TaskStatus::Todo, vec![Seed { priority: Some(Priority::Medium), due: Some(1), ..seed("Notes on “Deep Work”") }]),
        (TaskStatus::Doing, vec![seed("Finish “Shape Up”")]),
        (TaskStatus::Done, vec![seed("“The Pragmatic Programmer”")]),
    ])?;

    // ----- Apartment Move -----
    let home = store.create_project("Apartment Move".into())?;
    let home = store.update_project(Project {
        key: "HOME".into(),
        icon: "house".into(),
        theme_colors: vec!["#F2A65A".into(), "#E8736B".into()],
        theme_mode: ThemeMode::Dark,
        ..home
    })?;
    fill(store, &home, &none, &none, vec![
        (TaskStatus::Backlog, vec![seed("Return the old keys")]),
        (TaskStatus::Todo, vec![
            Seed { priority: Some(Priority::High), due: Some(3), ..seed("Book the movers") },
            Seed { due: Some(14), ..seed("Change mailing address") },
        ]),
    ])?;
    Ok(())
}

fn fill(
    store: &ProjectStore,
    project: &Project,
    labels: &HashMap<&str, String>,
    modules: &HashMap<&str, String>,
    seeds: Vec<(TaskStatus, Vec<Seed>)>,
) -> Result<(), CoreError> {
    let lanes = store.lanes(project.id.clone())?;
    for (status, list) in seeds {
        let Some(lane) = lanes.iter().find(|l| l.status == status) else { continue };
        for s in list {
            let task = store.create_task(lane.id.clone(), s.title.into(), false)?;
            let task = store.update_task(openboard_core::TaskItem {
                priority: s.priority.unwrap_or(Priority::NoPriority),
                due_date: s.due.map(|d| util::date_string(util::today().saturating_add(d.days()))),
                notes: s.notes.into(),
                kind: s.kind.unwrap_or(TaskKind::Task),
                module_id: s.module.and_then(|m| modules.get(m).cloned()),
                ..task
            })?;
            let ids: Vec<String> = s.labels.iter().filter_map(|l| labels.get(l).cloned()).collect();
            if !ids.is_empty() {
                store.set_task_labels(task.id, ids)?;
            }
        }
    }
    Ok(())
}
