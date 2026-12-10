use crate::resource::*;
use clap::{Arg, ArgMatches, Command};
use std::collections::BTreeMap;
const ORDER_BY: &str = "order_by";
pub struct Request {
    pub name: String,
    pub action: String,
    pub fields: BTreeMap<String, String>,
}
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
                            .required(group == REQUIRED)
                            .allow_negative_numbers(true)
                            .allow_hyphen_values(field == ORDER_BY),
                    );
                }
            }
            resource = resource.subcommand(cmd);
        }
        root = root.subcommand(resource);
    }
    root
}

pub fn parse(name: &str, matches: &ArgMatches) -> Option<Request> {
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
    Some(Request {
        name: key,
        action,
        fields,
    })
}
