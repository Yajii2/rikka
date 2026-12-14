+++
name = "RequestSecret"
deferred = true

[params]
secrets = "Every secret the task needs now, in order."
name = "The environment variable to hold it, such as `GITHUB_TOKEN`."
description = "What it is for and where the person finds or creates it, in one or two sentences."
+++

Asks the person for secrets (API keys, tokens, passwords) in masked fields whose contents you never see. Each one entered becomes an environment variable of that name in every `{{bash_tool}}` command and job of this conversation, subagents' included, until the conversation ends. Output that contains one shows `[secret NAME]` instead.

- Use it whenever a task needs a credential. Never ask for one in prose or with `{{ask_tool}}`, and never ask the person to paste one into the chat.
- Hand a secret on by reference, such as `"$GITHUB_TOKEN"` in an argument or `printenv NAME | tool --password-stdin`; never print, decode or transform it.
- `printenv` shows which names are already set. Ask again only when a command reports the value missing or wrong.
