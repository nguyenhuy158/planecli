mod attachment;
mod catalog;
mod cli;
mod collection;
mod comment;
mod config;
mod core;
mod customer;
mod customer_property;
mod dashboard;
mod diagnostics;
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
mod web;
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
    #[command(subcommand, about = "Inspect your local Plane settings.")]
    Config(ConfigCommand),
    #[command(about = "Sign in with an API token or a separate web session.")]
    Login {
        #[arg(long, help = "Workspace slug from your Plane URL")]
        workspace: Option<String>,
        #[arg(long, help = "Plane API URL for a self-hosted server")]
        base_url: Option<String>,
        #[arg(
            long,
            help = "Read PLANE_API_KEY from the environment and skip keyring storage"
        )]
        use_env_key: bool,
        #[arg(long, conflicts_with_all = ["use_env_key", "workspace", "base_url"], help = "Sign in to the configured web app for saved views")]
        web: bool,
    },
    #[command(about = "Show the user for your Plane API key.")]
    Whoami,
    #[command(about = "Check your setup and read access to the workspace.")]
    Doctor,
    #[command(subcommand, about = "Work with tasks and issues.")]
    WorkItem(Item),
}

#[derive(Subcommand)]
enum ConfigCommand {
    #[command(about = "Print the error log path.")]
    LogPath,
    #[command(about = "Print the config file path.")]
    Path,
    #[command(
        visible_alias = "show",
        about = "Show the active workspace and server."
    )]
    View,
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

fn run(matches: &clap::ArgMatches) -> Result<()> {
    if let Some((name, sub)) = matches.subcommand()
        && let Some(request) = cli::parse(name, sub)
    {
        let cli::Request {
            name,
            action,
            fields,
            web_url,
        } = request;
        if web_url {
            let config = config::Config::load()?;
            let url = http::views_url(&config, fields.get(resource::PROJECT).map(String::as_str))?;
            println!("{url}");
            return Ok(());
        }
        let result = if name == resource::REFERENCE {
            resource::reference(&fields)?
        } else if name == resource::WORKSPACE && action == resource::RETRIEVE {
            resource::workspace_info(config::Config::load()?.workspace)
        } else {
            resource::execute(&config::Config::load()?.client()?, &name, &action, fields)?
        };
        println!("{}", serde_json::to_string_pretty(&result)?);
        return Ok(());
    }
    let command = Cli::from_arg_matches(matches)?.resource;
    let result = match command {
        Resource::Config(ConfigCommand::LogPath) => {
            println!("{}", diagnostics::path()?.display());
            return Ok(());
        }
        Resource::Config(ConfigCommand::Path) => {
            println!("{}", config::path()?.display());
            return Ok(());
        }
        Resource::Config(ConfigCommand::View) => {
            let config = config::Config::load()?;
            http::PlaneHttp::base_url(&config.base_url)?;
            serde_json::to_value(config)?
        }
        Resource::Login {
            workspace,
            base_url,
            use_env_key,
            web,
        } => {
            return if web {
                web::login()
            } else {
                config::login(workspace, base_url, use_env_key)
            };
        }
        Resource::Whoami => member::run(
            &config::Config::load()?.client()?,
            member::ME,
            Default::default(),
        )?,
        Resource::Doctor => project::check_workspace(&config::Config::load()?.client()?)?,
        Resource::WorkItem(item) => execute(
            &config::Config::load()?.client()?,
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
    let matches = cli::commands(Cli::command()).get_matches();
    match run(&matches) {
        Ok(()) => std::process::ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("{error}");
            if diagnostics::record(&matches, error.as_ref()).is_err() {
                eprintln!("Could not write the planecli error log.");
            }
            std::process::ExitCode::FAILURE
        }
    }
}
