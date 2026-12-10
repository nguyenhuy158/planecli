mod attachment;
mod catalog;
mod cli;
mod collection;
mod comment;
mod core;
mod customer;
mod customer_property;
mod dashboard;
mod file_http;
mod group;
mod http;
mod initiative;
mod member;
mod page;
mod planning;
mod project;
mod property;
mod relation;
mod release;
mod resource;
mod saved;
mod subscriber;
mod workitem;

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
    #[command(about = "Show the user for your Plane API key.")]
    Whoami,
    #[command(about = "Check your setup and read access to the workspace.")]
    Doctor,
    #[command(subcommand, about = "Work with tasks and issues.")]
    WorkItem(Item),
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
        && let Some(request) = cli::parse(name, sub)
    {
        let cli::Request {
            name,
            action,
            fields,
        } = request;
        let result = if name == resource::REFERENCE {
            resource::reference(&fields)?
        } else if name == resource::WORKSPACE && action == resource::RETRIEVE {
            resource::workspace_info(std::env::var(http::WORKSPACE).unwrap_or_default())
        } else {
            resource::execute(&http::PlaneHttp::from_env()?, &name, &action, fields)?
        };
        println!("{}", serde_json::to_string_pretty(&result)?);
        return Ok(());
    }
    let command = Cli::from_arg_matches(&matches)?.resource;
    let plane = http::PlaneHttp::from_env()?;
    let result = match command {
        Resource::Whoami => member::run(&plane, member::ME, Default::default())?,
        Resource::Doctor => project::check_workspace(&plane)?,
        Resource::WorkItem(item) => execute(
            &plane,
            match item {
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
        )?,
    };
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
