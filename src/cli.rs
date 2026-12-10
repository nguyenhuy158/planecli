use crate::core::Result;
use crate::resource::*;
use clap::{Arg, ArgMatches, Command};
use serde_json::Value;
pub fn commands(mut root: Command) -> Command {
    for (name, actions) in RESOURCES.as_object().unwrap() {
        let mut resource = Command::new(name.replace('_', "-")).subcommand_required(true);
        for (action, spec) in actions.as_object().unwrap() {
            let mut cmd = Command::new(action.replace('_', "-"));
            for group in [REQUIRED, OPTIONAL] {
                for field in names(spec, group) {
                    cmd = cmd.arg(
                        Arg::new(field.to_owned())
                            .long(field.replace('_', "-"))
                            .required(group == REQUIRED),
                    );
                }
            }
            resource = resource.subcommand(cmd);
        }
        root = root.subcommand(resource);
    }
    root
}

pub fn run(name: &str, matches: &ArgMatches) -> Option<Result<Value>> {
    let key = name.replace('-', "_");
    let name = key.as_str();
    let actions = RESOURCES.get(name)?;
    let (action, args) = matches.subcommand()?;
    let action = action.replace('-', "_");
    let spec = &actions[&action];
    let fields = names(spec, REQUIRED)
        .chain(names(spec, OPTIONAL))
        .filter_map(|key| {
            args.get_one::<String>(key)
                .map(|value| (key.to_owned(), value.clone()))
        })
        .collect();
    if name == REFERENCE {
        return Some(reference(&fields));
    }
    if name == WORKSPACE && action == RETRIEVE {
        return Some(Ok(workspace_info(
            std::env::var(crate::http::WORKSPACE).unwrap_or_default(),
        )));
    }
    Some(
        crate::http::PlaneHttp::from_env().and_then(|plane| execute(&plane, name, &action, fields)),
    )
}
