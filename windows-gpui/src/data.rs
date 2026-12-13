//! Everything the window shows, loaded from the store in one go and swapped in whole after
//! each change (the data is one person's projects, so a full reload stays instant).

use std::collections::HashMap;

use openboard_core::{CoreError, Lane, Module, Pin, Project, ProjectStore, TaskItem, TaskLabel, TaskStatus};

#[derive(Default)]
pub struct Data {
    pub projects: Vec<Project>,
    pub archived_projects: Vec<Project>,
    pub lanes: HashMap<String, Vec<Lane>>,
    pub tasks: HashMap<String, Vec<TaskItem>>,
    pub labels: HashMap<String, Vec<TaskLabel>>,
    pub modules: HashMap<String, Vec<Module>>,
    pub pins: HashMap<String, Vec<Pin>>,
    pub archived: HashMap<String, Vec<TaskItem>>,
    /// Each project's linked Git working tree, when it has one.
    pub repositories: HashMap<String, String>,
}

static EMPTY_LANES: Vec<Lane> = Vec::new();
static EMPTY_TASKS: Vec<TaskItem> = Vec::new();
static EMPTY_LABELS: Vec<TaskLabel> = Vec::new();
static EMPTY_MODULES: Vec<Module> = Vec::new();
static EMPTY_PINS: Vec<Pin> = Vec::new();

impl Data {
    pub fn load(store: &ProjectStore) -> Result<Self, CoreError> {
        let all = store.projects(true)?;
        let (archived_projects, projects): (Vec<Project>, Vec<Project>) = all.into_iter().partition(|p| p.archived);
        let mut data = Data { projects, archived_projects, ..Default::default() };
        for p in &data.projects {
            data.lanes.insert(p.id.clone(), store.lanes(p.id.clone())?);
            data.tasks.insert(p.id.clone(), store.tasks(p.id.clone())?);
            data.labels.insert(p.id.clone(), store.labels(p.id.clone())?);
            data.modules.insert(p.id.clone(), store.modules(p.id.clone())?);
            data.pins.insert(p.id.clone(), store.pins(p.id.clone())?);
            data.archived.insert(p.id.clone(), store.archived_tasks(p.id.clone())?);
            if let Some(path) = store.project_repository(p.id.clone())? {
                data.repositories.insert(p.id.clone(), path);
            }
        }
        Ok(data)
    }

    pub fn project(&self, id: &str) -> Option<&Project> {
        self.projects.iter().find(|p| p.id == id)
    }

    pub fn lanes(&self, project: &str) -> &Vec<Lane> {
        self.lanes.get(project).unwrap_or(&EMPTY_LANES)
    }

    pub fn tasks(&self, project: &str) -> &Vec<TaskItem> {
        self.tasks.get(project).unwrap_or(&EMPTY_TASKS)
    }

    pub fn labels(&self, project: &str) -> &Vec<TaskLabel> {
        self.labels.get(project).unwrap_or(&EMPTY_LABELS)
    }

    pub fn modules(&self, project: &str) -> &Vec<Module> {
        self.modules.get(project).unwrap_or(&EMPTY_MODULES)
    }

    pub fn pins(&self, project: &str) -> &Vec<Pin> {
        self.pins.get(project).unwrap_or(&EMPTY_PINS)
    }

    pub fn archived(&self, project: &str) -> &Vec<TaskItem> {
        self.archived.get(project).unwrap_or(&EMPTY_TASKS)
    }

    /// A task in any project, archived ones included.
    pub fn task(&self, id: &str) -> Option<&TaskItem> {
        self.tasks.values().chain(self.archived.values()).flatten().find(|t| t.id == id)
    }

    pub fn key(&self, task: &TaskItem) -> String {
        let key = self.project(&task.project_id).map(|p| p.key.as_str()).unwrap_or("?");
        format!("{key}-{}", task.number)
    }

    pub fn label(&self, project: &str, id: &str) -> Option<&TaskLabel> {
        self.labels(project).iter().find(|l| l.id == id)
    }

    pub fn module(&self, project: &str, id: &str) -> Option<&Module> {
        self.modules(project).iter().find(|m| m.id == id)
    }

    pub fn lane(&self, project: &str, id: &str) -> Option<&Lane> {
        self.lanes(project).iter().find(|l| l.id == id)
    }

    pub fn all_tasks(&self) -> impl Iterator<Item = &TaskItem> {
        self.projects.iter().flat_map(|p| self.tasks(&p.id).iter())
    }

    /// (done, total) over the project's work items, Backlog left out like the Mac app's progress.
    pub fn progress(tasks: &[TaskItem]) -> (usize, usize) {
        let total = tasks.len();
        let done = tasks.iter().filter(|t| t.status == TaskStatus::Done).count();
        (done, total)
    }
}
