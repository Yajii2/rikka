use std::collections::BTreeSet;

use rikka_agent::{Function, Reply};
use rikka_llm::{Schema, Tool, Value};
use rikka_prompt::{Facts, Prompt};
use serde::Deserialize;

use crate::asking::{Request, Response, SecretAsk};
use crate::error::{Error, Result};
use crate::questions::Questions;
use crate::secret::SecretName;
use crate::secrets::Secrets;

#[derive(Debug, Deserialize)]
struct Args {
    secrets: Vec<Wanted>,
}

#[derive(Debug, Deserialize)]
struct Wanted {
    name: String,
    description: String,
}

pub(crate) fn declare(
    questions: &Questions,
    secrets: &Secrets,
    prompt: &Prompt,
    facts: &Facts,
) -> Result<Function> {
    let described = |name: &str| prompt.param(name, facts);
    let tool = Tool::new(prompt.name())
        .description(prompt.body(facts)?)
        .param(
            "secrets",
            Schema::array(
                Schema::object()
                    .param("name", Schema::string().describe(described("name")?))
                    .param(
                        "description",
                        Schema::string().describe(described("description")?),
                    ),
            )
            .describe(described("secrets")?),
        )
        .build()
        .map_err(|error| Error::Undeclarable {
            name: prompt.name().to_owned(),
            reason: error.to_string(),
        })?;

    let questions = questions.clone();
    let secrets = secrets.clone();
    Ok(Function::new(tool, move |input: Value| {
        let questions = questions.clone();
        let secrets = secrets.clone();
        async move { run(&questions, &secrets, input).await }
    }))
}

async fn run(
    questions: &Questions,
    secrets: &Secrets,
    input: Value,
) -> std::result::Result<Reply, String> {
    let args: Args =
        serde_json::from_value(input).map_err(|error| format!("invalid arguments: {error}"))?;
    let asks = asks(args.secrets)?;

    let mut waiting = questions.put(Request::Secrets(asks.clone()));
    let given = match waiting.answer().await {
        None => return Err("the request was withdrawn before it was answered".to_owned()),
        Some(Response::Secrets(given)) => given,
        Some(_) => Vec::new(),
    };

    let mut entered = BTreeSet::new();
    for (name, secret) in given {
        let asked = asks.iter().any(|ask| *ask.name() == name);
        if asked && !secret.is_empty() {
            entered.insert(name.clone());
            secrets.keep(name, secret);
        }
    }
    let declined: Vec<&str> = asks
        .iter()
        .map(SecretAsk::name)
        .filter(|name| !entered.contains(*name))
        .map(SecretName::as_str)
        .collect();

    if entered.is_empty() {
        return Ok(Reply::new("The person entered none of them.").failed());
    }
    let entered: Vec<&str> = entered.iter().map(SecretName::as_str).collect();
    let mut told = format!(
        "The person entered {}. Each is set as an environment variable of that name in every \
         command and job of this conversation.",
        entered.join(", ")
    );
    if !declined.is_empty() {
        told.push_str(&format!(" They left out {}.", declined.join(", ")));
    }
    Ok(Reply::new(told))
}

fn asks(wanted: Vec<Wanted>) -> std::result::Result<Vec<SecretAsk>, String> {
    if wanted.is_empty() {
        return Err("no secrets named".to_owned());
    }
    let mut named = BTreeSet::new();
    wanted
        .into_iter()
        .map(|wanted| {
            let name = SecretName::parse(wanted.name.trim())
                .map_err(|fault| format!("the name \"{}\" {fault}", wanted.name))?;
            if !named.insert(name.clone()) {
                return Err(format!("\"{name}\" is named twice"));
            }
            if wanted.description.trim().is_empty() {
                return Err(format!("\"{name}\" has no description"));
            }
            Ok(SecretAsk::new(name, wanted.description.trim()))
        })
        .collect()
}
