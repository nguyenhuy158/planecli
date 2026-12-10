use crate::resource::*;
use clap::{Arg, ArgMatches, Command};
use std::collections::BTreeMap;
const WEB_URL: &str = "web-url";
const VIEW: &str = "view";
const LIST: &str = "list";
const ORDER_BY: &str = "order_by";
pub struct Request {
    pub name: String,
    pub action: String,
    pub web_url: bool,
    pub fields: BTreeMap<String, String>,
}
pub fn commands(mut root: Command) -> Command {
    const HELP: &str = include_str!("help.json");
    let help: BTreeMap<String, BTreeMap<String, String>> =
        serde_json::from_str(HELP).expect("invalid command help");
    for (name, actions) in RESOURCES.as_object().unwrap() {
        let descriptions = &help[name];
        let mut resource = Command::new(name.replace('_', "-"))
            .about(descriptions["about"].clone())
            .subcommand_required(true);
        for (action, spec) in actions.as_object().unwrap() {
            let mut cmd =
                Command::new(action.replace('_', "-")).about(descriptions[action].clone());
            if name == VIEW && action == LIST {
                cmd = cmd.arg(
                    Arg::new(WEB_URL)
                        .long(WEB_URL)
                        .action(clap::ArgAction::SetTrue)
                        .help("Print the Views link for your browser."),
                );
            }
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
        web_url: name == VIEW && action == LIST && args.get_flag(WEB_URL),
        name: key,
        action,
        fields,
    })
}
