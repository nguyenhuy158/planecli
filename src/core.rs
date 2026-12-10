use serde_json::Value;

pub type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;

pub enum Task {
    ListProjects,
    ListItems {
        project: Option<String>,
    },
    ReadItem {
        project: String,
        id: String,
    },
    CreateItem {
        project: String,
        name: String,
    },
    UpdateItem {
        project: String,
        id: String,
        fields: Value,
    },
}

pub trait Plane {
    fn run(&self, task: Task) -> Result<Value>;
}

pub fn execute(plane: &impl Plane, task: Task) -> Result<Value> {
    match &task {
        Task::CreateItem { name, .. } if name.trim().is_empty() => {
            return Err("Enter a name.".into());
        }
        Task::UpdateItem { fields, .. }
            if !fields.as_object().is_some_and(|map| !map.is_empty()) =>
        {
            return Err("Use a JSON object with at least one field.".into());
        }
        _ => {}
    }
    plane.run(task)
}
