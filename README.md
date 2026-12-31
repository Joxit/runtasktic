# runtasktic

[![Rust](https://github.com/Joxit/runtasktic/workflows/Rust/badge.svg)](https://github.com/Joxit/runtasktic/actions?query=workflow%3ARust)
[![Crates.io version shield](https://img.shields.io/crates/v/runtasktic.svg)](https://crates.io/crates/runtasktic)
[![Crates.io license shield](https://img.shields.io/crates/l/runtasktic.svg)](https://crates.io/crates/runtasktic)

Runtasktic is a _fantastic_ command-line task management tool for execution of regular long sequential or parallel tasks.

There are often tasks that we repeat several times in predefined orders. Some of these tasks can take time and we would like to be notified when it ends. This is why this project exists.

Describe your tasks in a YAML file, execute all of them with runtasktic in foreground or background. Configure the notification system, and be notified at the end of each task or when they are all finished.

## When should I need runtasktic ?

- when you have a redundant long running task list
- when you need a notification after a long task completion
- when you need an alternative to nohup
- when you need an alternative to crontab

## How to install runtasktic ?

You can install runtasktic via command line or by downloading the prebuild version on github. :warning: the project uses libc, the prebuilt version will work only on OS using the same libc version as GitHub Action at the build time.

```bash
mkdir ~/bin
curl -sSL https://github.com/Joxit/runtasktic/releases/download/$(curl -sSL https://api.github.com/repos/Joxit/runtasktic/releases/latest | jq -r '.tag_name')/runtasktic-linux-x86_64 > ~/bin/runtasktic
chmod +x ~/bin/runtasktic
```

If you are a rust user, you can use cargo to install runtasktic.

```bash
cargo install runtasktic
```

If you already installed runtasktic, you can updated it with commandline

```bash
runtasktic update
```

## CLI

```
Command-line task management tool for execution of regular long sequential or parallel tasks.

Usage: runtasktic <COMMAND>

Commands:
  run         Run all tasks from your configuration in background or foreground
  exec        Execute a single command with notification in background or foreground
  config      Parse, resolve and render configuration file
  generate    Generate config file from custom inputs
  dot         Export the configuration to a graph (needs graphviz/dot)
  completion  Generate completion script for your shell
  update      Self update of the binary
  help        Print this message or the help of the given subcommand(s)

Options:
  -h, --help     Print help
  -V, --version  Print version
```

### Run: all tasks of a configuration file

```
Run all tasks from your configuration in background or foreground.

Set the notification, messages, output files, concurency, working directory and many more options in your configuration.

Usage: runtasktic run [OPTIONS] [CONFIG]...

Arguments:
  [CONFIG]...
          Configurations path (YAML)

Options:
  -s, --start <STARTS>
          Override the starting task to focus on specific jobs we want to process. When using many configuration files, start states must be in the first configuration file. Can be many task ids with comma separated values

      --start-file <STARTS_FILE>
          File with ids overriding the starting task to focus on specific jobs we want to process. When using many configuration files, start states must be in the first configuration file. The file must be one id per line

      --done <DONE>
          Set to done listed tasks if the job had already been started before. Can be many task ids with comma separated values

      --done-file <DONE_FILE>
          File with ids overriding the done tasks if the job had already been started before. The file must be one id per line

  -b, --background
          Run the task in background

      --cron <CRON>
          Schedule your tasks using cron expression

      --notification <NOTIFICATION>
          Notification rule to apply `all`, `none`, `<notification provider>`, `<when>` or `<notification provider>:<when>`. Can be repeated or join with comma `,`

      --eta
          Show progress with the estimated number of seconds before finishing

      --stdout <STDOUT>
          Override configuration's value for stdout. Use `none` or `/dev/null` to disable output and use `-` for inherit

      --stderr <STDERR>
          Override configuration's value for stderr. Use `none` or `/dev/null` to disable output and use `-` for inherit

  -v, --verbose
          Display debug messages on STDERR

  -h, --help
          Print help (see a summary with '-h')
```

### Exec: Simple command, just like nohup with notification

```
Execute a single command with notification in background or foreground.

Inherit the notification from a configuration file and set your default one in your home: `~/.runtasktic.yml` or `~/.runtasktic.yaml`.

Usage: runtasktic exec [OPTIONS] [COMMAND]...

Arguments:
  [COMMAND]...
          Command to execute

Options:
  -c, --config <CONFIG>
          Configuration path (YAML). Will use config file located `~/.runtasktic.yml` or `~/.runtasktic.yaml` by default. If you want no config file execution, use `--config -`

  -t, --task <TASK>
          Run a single task from the configuration file

  -b, --background
          Exec the command in background

      --cron <CRON>
          Schedule your tasks using cron expression

      --name <NAME>
          Set a custom name for your task, default value will be the executable name

      --notification <NOTIFICATION>
          Notification rule to apply `all`, `none`, `<notification provider>`, `<when>` or `<notification provider>:<when>`. Can be repeated or join with comma `,`

      --stdout <STDOUT>
          Override configuration's value for stdout. Use `none` or `/dev/null` to disable output and use `-` for inherit

      --stderr <STDERR>
          Override configuration's value for stderr. Use `none` or `/dev/null` to disable output and use `-` for inherit

  -v, --verbose
          Display debug messages on STDERR

  -h, --help
          Print help (see a summary with '-h')
```

### Config: Check your configuration

```
Parse, resolve and render configuration file

Usage: runtasktic config [OPTIONS] [CONFIGS]...

Arguments:
  [CONFIGS]...  Configuration path (YAML). Will use config file located `~/.runtasktic.yml` or `~/.runtasktic.yaml` by default

Options:
  -t, --task <TASK>      Print a list of tasks from configuration files
      --tasks            Print all tasks from configuration files
      --environments     Print also environments from configuration files
  -f, --format <FORMAT>  Print all tasks from configuration files [default: yaml] [possible values: yaml, json, json-pretty]
  -v, --verbose          Display debug messages on STDERR
  -h, --help             Print help
```


### Generate: Create a runtasktic configuration file like xargs or parallel

```
Generate config file from custom inputs.

Takes an input file (stdin) and will process all lines to generate a runtasktic configuration.

Usage: runtasktic generate [OPTIONS] [COMMAND]...

Arguments:
  [COMMAND]...
          Command to add in your configuration file. You can use simple substitution using {} to use the full input line or {1}, {2} to match parts (separated by space)

Options:
      --base <BASE>
          Base for the configuration, defaulted to global configuration

  -c, --concurrency <CONCURRENCY>
          Concurrency to set in configuration file
          
          [default: 1]

      --on-failure <ON_FAILURE>
          On failure to set in configuration file
          
          [default: continue]
          [possible values: continue, exit]

      --id <ID>
          How to create task ids, defaulted to task index You can use sed-like substitution to generate the task id, captured group will use `$` instead of `\`, e.g. `s/(.*)/$1/`. You can choose your own separator, for example use | instead of / when you want to math URLs, e.g. `s|http://.*/(.*)|$1|` Sed options `i` and `g` are also available You can use simple substitution using {} to use the full input line or {1}, {2} to match parts (separated by space)

  -o, --output <OUTPUT>
          Where to store the new configuration, default on stdout

      --working-dir <WORKING_DIR>
          Set working directory to a new folder

      --stdout <STDOUT>
          set stdout. Use `none` or `/dev/null` to disable output and use `-` for inherit

      --stderr <STDERR>
          set stderr. Use `none` or `/dev/null` to disable output and use `-` for inherit

  -h, --help
          Print help (see a summary with '-h')
```

### Dot: Create a graph using graphviz of your configuration file

```
Export the configuration to a graph (needs graphviz/dot)

Usage: runtasktic dot <CONFIG> <IMAGE>

Arguments:
  <CONFIG>  Path of the configuration file to visualize
  <IMAGE>   Path for the image. `dot` command is required

Options:
  -h, --help  Print help
```

Example taken from [tests/resources/concurrency.yml](https://github.com/Joxit/runtasktic/blob/main/tests/resources/concurrency.yml) of graph generated by dot.

![Dot Sample](./dot-sample.png)

### Completion: Generate completion script for your shell

```
Generate completion script for your shell

Usage: runtasktic completion <COMMAND>

Commands:
  bash    Generates a .bash completion file for the Bourne Again SHell (BASH). Save the output in `/etc/bash_completion.d/runtasktic` or `~/.local/share/bash-completion/completions/runtasktic` or set `. <($HOME/.cargo/bin/runtasktic completion bash)` in your ~/.bash_aliases
  fish    Generates a .fish completion file for the Friendly Interactive SHell (fish)
  zsh     Generates a completion file for the Z SHell (ZSH)
  elvish  Generates a completion file for Elvish
  help    Print this message or the help of the given subcommand(s)

Options:
  -h, --help  Print help
```

### Update: Update the binary

```
Self update of the binary

Usage: runtasktic update [OPTIONS]

Options:
      --github  Update binary using prebuild github binary. Unsafe operation since runtasktic needs a specific version of libc
  -h, --help    Print help
```

## Configuration

```yaml
tasks:
  a: # The id of the task
    commands: # Commands to execute, they must exist with a 0 exit code
      - echo Begin {task.id}
      - sleep 0.5
      - echo End {task.id}
    on_failure: exit # `continue` or `exit` when the tasks ends with a non 0 exit code
    environment: # Environment variable to override in commands with {env.*}, is overridden by host environments
      ENV_1: 'from task_env_1'
    env_file: 'tests/resources/env_task_file' # Environment file to override in commands with {env.*}, is overridden by `environment`
  b:
    commands:
      - echo Begin {task.id}
      - sleep 0.25
      - echo End {task.id}
    depends_on: [a] # This task will be executed after a.
    working_dir: /custom/task/directory
notification:
  messages:
    task_end: Task {task.id} ended with status code {task.status_code} # Triggered at the end of a single task and while using exec. See also `Notifications: Available template` section
    all_task_end: All tasks ended. Got {resume.success} success and {resume.failures} failure. # Triggered when all tasks are finished using `run`. See also `Notifications: Available template` section
    task_failed: Tasks ended prematurely. Got {resume.success} success and {resume.failures} failure. Contains one critical failure. # Triggered when `on_failure: exit` is used in `run`. See also `Notifications: Available template` section.
  when: always # `always`, `task-end`, `end`, `fail` or `never` when should I send notification
  slack: # send notification to slack
    url: https://hooks.slack.com/services/XXXXX/XXXXX/XXXXX # The slack server url
    channel: '#channel' # channel to send message
    emoji: ':rocket:' # emoji to use (optional)
    username: runtasktic # the username to use, default is runtasktic.
    when: always # `always`, `task-end`, `end`, `fail` or `never` when should I send notification
  discord: # send notification to discord
    url: https://discord.com/api/webhooks/XXXXX/XXXXX # The discord server url
    username: runtasktic # the username to use, default is runtasktic.
    when: always # `always`, `task-end`, `end`, `fail` or `never` when should I send notification
  print:
    output: stderr # print notification on `stdout`, `stedrr`, `none` or `/custom/path`
    when: always # `always`, `task-end`, `end`, `fail` or `never` when should I send notification
  email:
    from:
      name: Sender Name # Sender's name, default is empty
      address: sender@example.com # Sender's email
    to:
      - name: Receiver Name # Receiver's name, default is empty
        address: receiver@example.com # Receiver's email
    subject: 'Runtasktik: task ended' # Default email's subject
    smtp:
      hostname: smtp.example.com # SMTP hostname
      port: 587 # SMTP port, default 587
      username: sender@example.com # SMTP username, default is Sender's email
      secret: secret-password # SMTP password
      tls: true # Use TLS connexion, default is true
    when: always # `always`, `task-end`, `end`, `fail` or `never` when should I send notification

concurrency: 2 # how many task can run simultaneously
working_dir: /custom/directory # Where is the workind directory, default is where your are using runtasktic
stdout: none # `none`, `/custom/path` where should I save standard logs
stderr: /var/log/runtasktic.err # `none`, `/custom/path` where should I save error logs
on_failure: continue # `continue` or `exit` default behaviour when a task fail, default is `continue`
environment: # Environment variable to override in tasks and configuration with {env.*}, is overridden by task `env_file` environments
  ENV_1: 'from env_1'
  ENV_2: 'from env_2'
  ENV_3: 'from env_3'
env_file: 'tests/resources/env_file' # Environment variable to override in tasks and configuration with {env.*}, is overridden `environment`
```

### Override configuration

You can override some of your configuration with environment variables. These variables start with `RUNTASKTIK_*`, all dots are replaced by underscores and everything is uppercase.
Available ones are:

- `RUNTASKTIK_NOTIFICATION_SLACK_URL`
- `RUNTASKTIK_NOTIFICATION_SLACK_CHANNEL`
- `RUNTASKTIK_NOTIFICATION_SLACK_USERNAME`
- `RUNTASKTIK_NOTIFICATION_EMAIL_SMTP_HOSTNAME`
- `RUNTASKTIK_NOTIFICATION_EMAIL_SMTP_USERNAME`
- `RUNTASKTIK_NOTIFICATION_EMAIL_SMTP_SECRET`
- `RUNTASKTIK_NOTIFICATION_DISCORD_URL`
- `RUNTASKTIK_NOTIFICATION_DISCORD_USERNAME`

You can also set a custom environment variable with `{env.*}`.

### Available template: Notification & Commands

Here is the list of available templates you can use in your messages sended by the notification system and executed commands.

- `{task.id}`: Id of the task, fallback to `--name` of th short command. Supported by `task_end` and `commands`.
- `{task.status_code}`: Returned status code by the task. Supported by `task_end`.
- `{task.short_cmd}`: Short command of the task, should be the binary/exec. Supported by `task_end`.
- `{task.full_cmd}`: The full command line of the task. Supported by `task_end`.
- `{task.elapsed.ms}`: Total time elapsed in milliseconds since the task started (e.g. `70200ms`). Supported by `task_end`.
- `{task.elapsed.seconds}`: Total time elapsed in seconds since the task started (e.g. `70.2s`). Supported by `task_end`.
- `{task.elapsed.short}`: Total time elapsed since the task started in pretty short format version (e.g. `1m 10.2s`). Supported by `task_end`.
- `{task.elapsed.long}`: Total time elapsed since the task started in pretty long format version (e.g. `1 minute 10.2 seconds`). Supported by `task_end`.
- `{resume.success}`: Number of tasks with success status code. Supported by `all_task_end`, `task_failed`.
- `{resume.failures}`: Number of tasks with failure status code. Supported by `all_task_end`, `task_failed`.
- `{hostname}`: Returns the host name. Supported globally (including `commands`).
- `{env.*}`: Returns arbitrary host environment variables. Supported globally (including `commands`, `notification.slack`, `notification.discord`, `notification.email`, `notification.print`).
- `{date.utc.now}`: Get current UTC date time with format in ISO 8601 (e.g. `2017-08-30T11:37:00.000Z`). Supported globally (including `commands`).
- `{date.utc.today}`: Get current UTC date with format in ISO 8601 (e.g. `2017-08-30`). Supported globally (including `commands`).
- `{date.utc.time}`: Get current UTC time with format in ISO 8601 (e.g. `11:37:00.000Z`). Supported globally (including `commands`).
- `{date.local.now}`: Get current local date time with format in ISO 8601 without offset (e.g. `2017-08-30T11:37:00.000`). Supported globally (including `commands`).
- `{date.local.today}`: Get current local date with format in ISO 8601 (e.g. `2017-08-30`). Supported globally (including `commands`).
- `{date.local.time}`: Get current local time with format in ISO 8601 without offset (e.g. `11:37:00.000`). Supported globally (including `commands`).
- `{config.path}`: Relative path of the configuration file (e.g. `tests/resources/environment.yml`). Supported globally (including `commands`).
- `{config.dirname}`: Directory name of the configuration file (e.g. `resources`). Supported globally (including `commands`).
- `{config.filename}`: Filename of the configuration file (e.g. `environment.yml`). Supported globally (including `commands`).
- `{config.realpath}`: Full path of the configuration file (e.g. `/opt/runtasktic/tests/resources/environment.yml`). Supported globally (including `commands`).
- `{config.dirpath}`: Full path of the configuration directory (e.g. `/opt/runtasktic/tests/resources/environment.yml`). Supported globally (including `commands`).

### Configuration examples

[Simple sample](https://github.com/Joxit/task-scheduler/blob/master/tests/resources/sample.yml)

[Play with concurrency](https://github.com/Joxit/task-scheduler/blob/master/tests/resources/concurrency.yml)

[Play with notification](https://github.com/Joxit/task-scheduler/blob/master/tests/resources/notification.yml)

[Play with on_failure](https://github.com/Joxit/task-scheduler/blob/master/tests/resources/on_failure.yml)

[Play with environment](https://github.com/Joxit/task-scheduler/blob/master/tests/resources/environment.yml)
