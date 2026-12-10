mod cli;
mod core;
mod http;
mod resource;

use clap::{CommandFactory, FromArgMatches, Parser, Subcommand};
use core::{Result, Task, execute};

#[derive(Parser)]
#[command(version, about = "Use Plane from your terminal.")]
struct Cli {
    #[command(subcommand)]
    resource: Resource,
}

#[derive(Subcommand)]
enum Resource {
    #[command(subcommand, about = "Work with projects.")]
    Project(Project),
    #[command(subcommand, about = "Work with tasks and issues.")]
    WorkItem(Item),
}

#[derive(Subcommand)]
enum Project {
    #[command(about = "List projects in this workspace.")]
    List,
}

#[derive(Subcommand)]
enum Item {
    #[command(about = "List work items.")]
    List {
        #[arg(long)]
        project: Option<String>,
    },
    #[command(about = "Read one work item.")]
    Get {
        #[arg(long)]
        project: String,
        #[arg(long)]
        id: String,
    },
    #[command(about = "Add a work item.")]
    Create {
        #[arg(long)]
        project: String,
        #[arg(long)]
        name: String,
    },
    #[command(about = "Change fields on one work item.")]
    Update {
        #[arg(long)]
        project: String,
        #[arg(long)]
        id: String,
        #[arg(long)]
        fields: String,
    },
}

fn run() -> Result<()> {
    let matches = cli::commands(Cli::command()).get_matches();
    if let Some((name, sub)) = matches.subcommand()
        && let Some(result) = cli::run(name, sub)
    {
        println!("{}", serde_json::to_string_pretty(&result?)?);
        return Ok(());
    }
    let task = match Cli::from_arg_matches(&matches)?.resource {
        Resource::Project(Project::List) => Task::ListProjects,
        Resource::WorkItem(item) => match item {
            Item::List { project } => Task::ListItems { project },
            Item::Get { project, id } => Task::ReadItem { project, id },
            Item::Create { project, name } => Task::CreateItem { project, name },
            Item::Update {
                project,
                id,
                fields,
            } => Task::UpdateItem {
                project,
                id,
                fields: serde_json::from_str(&fields)?,
            },
        },
    };
    let result = execute(&http::PlaneHttp::from_env()?, task)?;
    println!("{}", serde_json::to_string_pretty(&result)?);
    Ok(())
}

fn main() -> std::process::ExitCode {
    match run() {
        Ok(()) => std::process::ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("{error}");
            std::process::ExitCode::FAILURE
        }
    }
}
