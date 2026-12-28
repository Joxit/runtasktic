use self::de::*;
use self::se::*;
pub use self::task::Task;
use crate::process::ExitStatus;
use anyhow::{Context, Result};
use std::ffi::OsStr;
use std::path::{Path, PathBuf};
use std::{collections::HashMap, fs};

mod de;
mod se;
mod task;
mod templates;

#[skip_serializing_none]
#[derive(Debug, PartialEq, Clone, Default, serde::Deserialize, serde::Serialize)]
#[serde(rename_all = "snake_case")]
pub struct Config {
  #[serde(
    default,
    deserialize_with = "deserialize_task",
    skip_serializing_if = "HashMap::is_empty"
  )]
  pub tasks: HashMap<String, Task>,
  #[serde(default = "default_concurrency")]
  pub concurrency: i64,
  pub notification: Option<Notification>,
  pub working_dir: Option<String>,
  pub stdout: Option<String>,
  pub stderr: Option<String>,
  #[serde(default)]
  pub on_failure: OnFailure,
  #[serde(
    default,
    skip_serializing_if = "is_env_empty",
    serialize_with = "serialize_env"
  )]
  pub environment: HashMap<String, String>,
  pub env_file: Option<String>,
}

#[skip_serializing_none]
#[derive(Debug, PartialEq, Clone, serde::Deserialize, serde::Serialize)]
#[serde(rename_all = "snake_case")]
pub struct Notification {
  pub slack: Option<Slack>,
  pub discord: Option<Discord>,
  pub print: Option<Print>,
  #[serde(rename = "email")]
  pub mail: Option<Mail>,
  #[serde(default)]
  pub when: WhenNotify,
  #[serde(default)]
  pub messages: Messages,
}

#[skip_serializing_none]
#[derive(Debug, PartialEq, Clone, serde::Deserialize, serde::Serialize)]
#[serde(rename_all = "snake_case")]
pub struct Slack {
  #[serde(
    default = "default_notification_slack_url",
    deserialize_with = "notification_slack_url"
  )]
  pub url: String,
  #[serde(
    default = "default_notification_slack_channel",
    deserialize_with = "notification_slack_channel"
  )]
  pub channel: String,
  pub emoji: Option<String>,
  #[serde(
    default = "default_notification_slack_username",
    deserialize_with = "notification_slack_username"
  )]
  pub username: Option<String>,
  pub when: Option<WhenNotify>,
}

#[skip_serializing_none]
#[derive(Debug, PartialEq, Clone, serde::Deserialize, serde::Serialize)]
#[serde(rename_all = "snake_case")]
pub struct Discord {
  #[serde(
    default = "default_notification_discord_url",
    deserialize_with = "notification_discord_url"
  )]
  pub url: String,
  #[serde(
    default = "default_notification_discord_username",
    deserialize_with = "notification_discord_username"
  )]
  pub username: Option<String>,
  pub when: Option<WhenNotify>,
}

#[skip_serializing_none]
#[derive(Debug, PartialEq, Clone, serde::Deserialize, serde::Serialize)]
#[serde(rename_all = "snake_case")]
pub struct Print {
  pub output: String,
  pub when: Option<WhenNotify>,
}

#[skip_serializing_none]
#[derive(Debug, PartialEq, Clone, serde::Deserialize, serde::Serialize)]
#[serde(rename_all = "snake_case")]
pub struct Mail {
  pub from: MailAddress,
  pub to: MailAddress,
  #[serde(default = "default_email_subject")]
  pub subject: String,
  pub smtp: MailSMTP,
  pub when: Option<WhenNotify>,
}

#[skip_serializing_none]
#[derive(Debug, PartialEq, Clone, serde::Deserialize, serde::Serialize)]
#[serde(rename_all = "snake_case", untagged)]
pub enum MailAddress {
  A(String),
  NA {
    name: Option<String>,
    address: String,
  },
  V(Vec<MailAddress>),
}

#[skip_serializing_none]
#[derive(Debug, PartialEq, Clone, serde::Deserialize, serde::Serialize)]
#[serde(rename_all = "snake_case")]
pub struct MailSMTP {
  #[serde(
    default = "default_notification_email_smtp_hostname",
    deserialize_with = "notification_email_smtp_hostname"
  )]
  pub hostname: String,
  #[serde(default = "default_email_port")]
  pub port: u16,
  #[serde(
    default = "default_notification_email_smtp_username",
    deserialize_with = "notification_email_smtp_username"
  )]
  pub username: Option<String>,
  #[serde(
    default = "default_notification_email_smtp_secret",
    deserialize_with = "notification_email_smtp_secret"
  )]
  pub secret: String,
  #[serde(default = "default_true")]
  pub tls: bool,
}

#[derive(Debug, PartialEq, Clone, serde::Deserialize, serde::Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum WhenNotify {
  Always,
  TaskEnd,
  End,
  Never,
  Fail,
}

#[derive(Debug, PartialEq, Clone, Copy, serde::Deserialize, serde::Serialize, clap::ValueEnum)]
#[serde(rename_all = "kebab-case")]
pub enum OnFailure {
  Continue,
  Exit,
}

#[derive(Debug, PartialEq, Clone, serde::Deserialize, serde::Serialize)]
#[serde(rename_all = "snake_case")]
pub struct Messages {
  pub task_end: String,
  pub all_tasks_end: String,
  pub task_failed: String,
}

impl Config {
  pub fn from_path_raw<P: AsRef<Path>>(path: P) -> Result<Self> {
    let yaml = fs::read_to_string(&path)
      .with_context(|| anyhow!("Can't read the config file {}", &path.as_ref().display()))?;

    Ok(serde_yaml::from_str(&yaml)?)
  }

  pub fn from_path<P: AsRef<Path>>(path: P) -> Result<Self> {
    let mut config: Config = Self::from_path_raw(&path)?;

    config.add_config_env(path);
    let file_content = if let Some(file) = &config.env_file {
      fs::read_to_string(file)?
    } else {
      fs::read_to_string(".env").unwrap_or_default()
    };
    for (k, v) in templates::parse_env_file(&file_content)?.iter() {
      if !config.environment.contains_key(k) {
        config.environment.insert(k.to_string(), v.to_string());
      }
    }
    for task in config.tasks.values_mut() {
      let env = if let Some(file) = &task.env_file {
        templates::parse_env_file(&fs::read_to_string(file)?)?
      } else {
        Default::default()
      };
      for (k, v) in env.iter() {
        if !task.environment.contains_key(k) {
          task.environment.insert(k.to_string(), v.to_string());
        }
      }
      for (k, v) in config.environment.iter() {
        if !task.environment.contains_key(k) {
          task.environment.insert(k.to_string(), v.to_string());
        }
      }
    }
    if let Some(notification) = &mut config.notification {
      notification.update_environments(&config.environment);
    }

    config.set_stdout(&config.stdout.clone());
    config.set_stderr(&config.stderr.clone());

    if let Some(working_dir) = config.working_dir {
      let working_dir = templates::replace(working_dir, &config.environment);
      if !PathBuf::from(&working_dir).exists() {
        #[cfg(not(test))]
        fs::create_dir_all(&working_dir)
          .with_context(|| format!("Can't create working directory {working_dir}"))?;
      }
      config.working_dir = Some(working_dir);
    }
    Ok(config)
  }

  pub fn tasks(&self) -> &HashMap<String, Task> {
    &self.tasks
  }

  pub fn tasks_values_mut(&'_ mut self) -> std::collections::hash_map::ValuesMut<'_, String, Task> {
    self.tasks.values_mut()
  }

  pub fn working_dir(&self, task: &Task) -> Option<String> {
    if let Some(working_dir) = &task.working_dir {
      Some(working_dir.clone())
    } else {
      self.working_dir.clone()
    }
  }

  pub fn set_stdout(&mut self, stdout: &Option<String>) {
    if let Some(stdout) = stdout {
      if stdout == &format!("-") {
        self.stdout = None;
      } else {
        self.stdout = Some(templates::replace(stdout, &self.environment));
      }
    }
  }

  pub fn set_stderr(&mut self, stderr: &Option<String>) {
    if let Some(stderr) = stderr {
      if stderr == &format!("-") {
        self.stderr = None;
      } else {
        self.stderr = Some(templates::replace(stderr, &self.environment));
      }
    }
  }

  fn add_config_env<P: AsRef<Path>>(&mut self, p: P) {
    let config_path = p.as_ref();
    if !config_path.is_file() {
      return;
    }
    let root = PathBuf::from("/");
    let path = format!("{}", config_path.display());
    let filename = os_str_to_string(&config_path.file_name());
    let realpath = config_path.canonicalize().unwrap_or_default();
    let parent = realpath.parent().unwrap_or(root.as_path());
    let dirname = os_str_to_string(&parent.file_name());
    self.environment.insert("{config.path}".to_string(), path);
    self
      .environment
      .insert("{config.basename}".to_string(), basename(&filename));
    self
      .environment
      .insert("{config.filename}".to_string(), filename);
    self
      .environment
      .insert("{config.dirname}".to_string(), dirname);
    self.environment.insert(
      "{config.realpath}".to_string(),
      format!("{}", realpath.display()),
    );
    self.environment.insert(
      "{config.dirpath}".to_string(),
      format!("{}", parent.display()),
    );
  }
}

impl Notification {
  pub async fn notify_task_end(&self, task: &Task, exit: ExitStatus) {
    let success = Some(exit.success);
    if !self.when.should_notify(&WhenNotify::TaskEnd, success) {
      return;
    }

    let short_cmd = task.short_command();
    let id = task.label();
    let msg = self::templates::replace(&self.messages.task_end, &task.environment);
    let msg = msg.replace("{task.id}", &id);
    let msg = msg.replace("{task.full_cmd}", &task.full_command());
    let msg = msg.replace("{task.short_cmd}", &short_cmd);
    let msg = msg.replace("{task.status_code}", &format!("{}", exit.status));
    let msg = msg.replace(
      "{task.elapsed.seconds}",
      &format!("{}", exit.elapsed_seconds()),
    );
    let msg = msg.replace("{task.elapsed.short}", &format!("{}", exit.elapsed_short()));
    let msg = msg.replace("{task.elapsed.long}", &format!("{}", exit.elapsed_long()));
    let msg = msg.replace(
      "{task.elapsed.ms}",
      &format!("{}", exit.elapsed_milliseconds()),
    );

    if let Some(print) = self.print.notify(&WhenNotify::TaskEnd, success) {
      if let Err(e) = crate::notification::notification_print(&print, msg.as_str()) {
        eprintln!("Can't use print notification: {}", e);
      }
    }

    if let Some(slack) = self.slack.notify(&WhenNotify::TaskEnd, success) {
      if let Err(e) = crate::notification::post_slack(&slack, msg.as_str()) {
        eprintln!("Can't use slack notification: {}", e);
      }
    }

    if let Some(discord) = self.discord.notify(&WhenNotify::TaskEnd, success) {
      if let Err(e) = crate::notification::post_discord(&discord, msg.as_str()) {
        eprintln!("Can't use discord notification: {}", e);
      }
    }

    if let Some(email) = self.mail.notify(&WhenNotify::TaskEnd, success) {
      if let Err(e) = crate::notification::notification_email(&email, msg.as_str()).await {
        eprintln!("Can't use email notification: {}", e);
      }
    };
  }

  pub async fn notify_all_tasks_end(
    &self,
    success: i32,
    failures: i32,
    failed: bool,
    environment: &HashMap<String, String>,
  ) {
    let is_success = Some(failures == 0);
    if !self.when.should_notify(&WhenNotify::End, is_success) {
      return;
    }
    let msg = if !failed {
      &self.messages.all_tasks_end
    } else {
      &self.messages.task_failed
    };
    let msg = self::templates::replace(msg, &environment);
    let msg = msg.replace("{resume.success}", &format!("{}", success));
    let msg = msg.replace("{resume.failures}", &format!("{}", failures));

    if let Some(print) = self.print.notify(&WhenNotify::End, is_success) {
      if let Err(e) = crate::notification::notification_print(&print, msg.as_str()) {
        eprintln!("Can't use print notification: {}", e);
      }
    }

    if let Some(slack) = self.slack.notify(&WhenNotify::End, is_success) {
      if let Err(e) = crate::notification::post_slack(&slack, msg.as_str()) {
        eprintln!("Can't use slack notification: {}", e);
      }
    }

    if let Some(discord) = self.discord.notify(&WhenNotify::End, is_success) {
      if let Err(e) = crate::notification::post_discord(&discord, msg.as_str()) {
        eprintln!("Can't use discord notification: {}", e);
      }
    }

    if let Some(email) = self.mail.notify(&WhenNotify::End, is_success) {
      if let Err(e) = crate::notification::notification_email(&email, msg.as_str()).await {
        eprintln!("Can't use email notification: {}", e);
      }
    }
  }

  fn update_environments(&mut self, env: &HashMap<String, String>) {
    if let Some(print) = &mut self.print {
      print.output = templates::replace(&print.output, env);
    }

    if let Some(slack) = &mut self.slack {
      slack.channel = templates::replace(
        &env
          .get(self::de::ENV_NOTIFICATION_SLACK_CHANNEL)
          .unwrap_or(&slack.channel),
        env,
      );
      slack.url = templates::replace(
        &env
          .get(self::de::ENV_NOTIFICATION_SLACK_URL)
          .unwrap_or(&slack.url),
        env,
      );
      slack.emoji = slack
        .emoji
        .clone()
        .map(|emoji| templates::replace(&emoji, env));
      slack.username = slack.username.clone().map(|username| {
        templates::replace(
          &env
            .get(self::de::ENV_NOTIFICATION_SLACK_USERNAME)
            .unwrap_or(&username),
          env,
        )
      });
    }

    if let Some(discord) = &mut self.discord {
      discord.url = templates::replace(
        &env
          .get(self::de::ENV_NOTIFICATION_DISCORD_URL)
          .unwrap_or(&discord.url),
        env,
      );
      discord.username = discord.username.clone().map(|username| {
        templates::replace(
          &env
            .get(self::de::ENV_NOTIFICATION_DISCORD_USERNAME)
            .unwrap_or(&username),
          env,
        )
      });
    }

    if let Some(email) = &mut self.mail {
      email.from = email.from.with_environments(env);
      email.to = email.to.with_environments(env);
      email.subject = templates::replace(&email.subject, env);
      email.smtp.hostname = templates::replace(
        &env
          .get(self::de::ENV_NOTIFICATION_EMAIL_SMTP_HOSTNAME)
          .unwrap_or(&email.smtp.hostname),
        env,
      );
      email.smtp.secret = templates::replace(
        &env
          .get(self::de::ENV_NOTIFICATION_EMAIL_SMTP_SECRET)
          .unwrap_or(&email.smtp.secret),
        env,
      );
      email.smtp.username = email.smtp.username.clone().map(|username| {
        templates::replace(
          &env
            .get(self::de::ENV_NOTIFICATION_EMAIL_SMTP_USERNAME)
            .unwrap_or(&username),
          env,
        )
      });
    };
  }
}

impl Mail {
  pub fn smtp_hostname(&self) -> &String {
    &self.smtp.hostname
  }

  pub fn smtp_port(&self) -> u16 {
    self.smtp.port
  }

  pub fn smtp_username(&self) -> &String {
    match &self.smtp.username {
      Some(username) => username,
      None => self.from.email(),
    }
  }

  pub fn smtp_secret(&self) -> &String {
    &self.smtp.secret
  }

  pub fn smtp_tls(&self) -> bool {
    self.smtp.tls
  }
}

impl Default for OnFailure {
  fn default() -> OnFailure {
    OnFailure::Continue
  }
}

impl WhenNotify {
  pub fn should_notify(&self, when: &WhenNotify, success: Option<bool>) -> bool {
    self != &WhenNotify::Never
      && (self == &WhenNotify::Always
        || self == when
        || (Some(false) == success && self == &WhenNotify::Fail))
  }
}

trait When {
  fn when(&self) -> &Option<WhenNotify>;
}

impl When for Print {
  fn when(&self) -> &Option<WhenNotify> {
    &self.when
  }
}

impl When for Slack {
  fn when(&self) -> &Option<WhenNotify> {
    &self.when
  }
}
impl When for Discord {
  fn when(&self) -> &Option<WhenNotify> {
    &self.when
  }
}

impl When for Mail {
  fn when(&self) -> &Option<WhenNotify> {
    &self.when
  }
}

trait Notify {
  fn notify(&self, when: &WhenNotify, success: Option<bool>) -> Self;
}

impl<T: Clone + When> Notify for Option<T> {
  fn notify(&self, state: &WhenNotify, success: Option<bool>) -> Self {
    if let Some(it) = self {
      if let Some(when) = it.when() {
        if !when.should_notify(state, success) {
          return None;
        }
      }
      return Some(it.clone());
    }
    None
  }
}

impl Default for Messages {
  fn default() -> Self {
    Self {
      task_end: String::from(
        "`{hostname}`: Task `{task.id}` ended with status code {task.status_code}",
      ),
      all_tasks_end: String::from(
        "`{hostname}`: All tasks ended. Got {resume.success} success and {resume.failures} failure.",
      ),
      task_failed: String::from(
        "`{hostname}`: Tasks ended prematurely. Got {resume.success} success and {resume.failures} failure. Contains one critical failure.",
      ),
    }
  }
}

impl Default for WhenNotify {
  fn default() -> Self {
    Self::End
  }
}

impl Into<(String, String)> for MailAddress {
  fn into(self) -> (String, String) {
    match self {
      MailAddress::A(a) => ("".into(), a.into()),
      MailAddress::NA { name, address } => (name.unwrap_or("".into()), address.into()),
      MailAddress::V(v) => v.first().map(|e| e.clone().into()).unwrap(),
    }
  }
}

impl Into<Vec<(String, String)>> for MailAddress {
  fn into(self) -> Vec<(String, String)> {
    match &self {
      MailAddress::A(a) => vec![("".into(), a.into())],
      MailAddress::NA { name, address } => {
        vec![(name.clone().unwrap_or("".into()), address.into())]
      }
      MailAddress::V(v) => v.into_iter().map(|e| e.clone().into()).collect(),
    }
  }
}

impl MailAddress {
  fn email(&self) -> &String {
    match self {
      Self::A(email) => email,
      Self::NA { name: _, address } => address,
      Self::V(addresses) => addresses.first().unwrap().email(),
    }
  }

  fn with_environments(&self, env: &HashMap<String, String>) -> Self {
    match self {
      Self::A(email) => Self::A(templates::replace(&email, &env)),
      Self::NA { name, address } => Self::NA {
        name: name.clone().map(|name| templates::replace(&name, &env)),
        address: templates::replace(&address, &env),
      },
      Self::V(addresses) => Self::V(
        addresses
          .iter()
          .map(|addr| addr.with_environments(&env))
          .collect(),
      ),
    }
  }
}

fn os_str_to_string(os: &Option<&OsStr>) -> String {
  format!("{}", os.unwrap_or_default().display())
}

fn basename<S: AsRef<str>>(filename: S) -> String {
  let filename = filename.as_ref().to_string();
  let split: Vec<&str> = filename.split(".").collect();
  let len = split.len();
  let basename: Vec<&str> = split.into_iter().take((len - 1).max(1)).collect();
  basename.join(".")
}

#[cfg(test)]
mod test {
  use super::*;
  use regex::Regex;

  const SAMPLE_YAML: &str = "tests/resources/sample.yml";
  const NOTIFICATION_YAML: &str = "tests/resources/notification.yml";
  const CONCURRENCY_YAML: &str = "tests/resources/concurrency.yml";
  const ON_FAILURE_YAML: &str = "tests/resources/on_failure.yml";
  const ENVIRONMENT: &str = "tests/resources/environment.yml";

  #[test]
  pub fn get_no_tasks() -> anyhow::Result<()> {
    let config: Config = serde_yaml::from_str(
      "
    notifications:
      slack: none
    ",
    )?;

    assert_eq!(config.notification, None);
    assert_eq!(config.tasks, HashMap::new());
    Ok(())
  }

  #[test]
  pub fn get_tasks_single_empty_task() -> anyhow::Result<()> {
    let config: Config = serde_yaml::from_str(
      "
    tasks:
      a:
    ",
    )?;
    let mut expected: HashMap<String, Task> = HashMap::new();
    expected.insert(
      String::from("a"),
      Task::new(String::from("a"), vec![], vec![], None),
    );
    assert_eq!(config.tasks, expected);
    Ok(())
  }

  #[test]
  pub fn get_tasks_single_command_task() -> anyhow::Result<()> {
    let config: Config = serde_yaml::from_str(
      "
    tasks:
      a:
        commands:
        - echo OK
    ",
    )?;
    let mut expected: HashMap<String, Task> = HashMap::new();
    expected.insert(
      String::from("a"),
      Task::new(
        String::from("a"),
        vec![String::from("echo OK")],
        vec![],
        None,
      ),
    );

    assert_eq!(config.tasks, expected);
    Ok(())
  }

  #[test]
  pub fn get_tasks_single_command_depends_on_task() -> anyhow::Result<()> {
    let config: Config = serde_yaml::from_str(
      "
    tasks:
      a:
        commands:
        - echo OK
        depends_on:
        - b
    ",
    )?;

    let mut expected: HashMap<String, Task> = HashMap::new();
    expected.insert(
      String::from("a"),
      Task::new(
        String::from("a"),
        vec![String::from("echo OK")],
        vec![String::from("b")],
        None,
      ),
    );

    assert_eq!(config.tasks, expected);
    Ok(())
  }

  #[test]
  pub fn get_email_notifiaction_default_values() -> anyhow::Result<()> {
    let notification: Notification = serde_yaml::from_str(
      "
    email:
      from: sender@example.com
      to: receiver@example.com
      smtp:
        hostname: smtp.example.com
        secret: secret-password
    ",
    )?;
    let expected_smtp = MailSMTP {
      hostname: "smtp.example.com".to_string(),
      port: 587,
      username: None,
      secret: "secret-password".to_string(),
      tls: true,
    };
    let expected_mail = Mail {
      from: MailAddress::A("sender@example.com".to_string()),
      to: MailAddress::A("receiver@example.com".to_string()),
      subject: super::de::default_email_subject(),
      smtp: expected_smtp,
      when: None,
    };
    let email = notification.mail;

    assert!(email.is_some());
    assert_eq!(email.clone(), Some(expected_mail));
    assert_eq!(
      email.clone().unwrap().smtp_username(),
      &"sender@example.com".to_string()
    );
    Ok(())
  }

  #[test]
  fn sample_yaml() {
    let config = Config::from_path(SAMPLE_YAML).unwrap();

    let mut a = Task::new("a".to_string(), vec![echo("a"), sleep("0.5")], vec![], None);
    a.environment = config.environment.clone();
    let mut b = Task::new("b", vec![echo("b"), sleep("0.5")], vs(&["a"]), None);
    b.environment = config.environment.clone();
    let mut c = Task::new("c", vec![echo("c")], vs(&["a"]), None);
    c.environment = config.environment.clone();
    let mut d = Task::new("d", vec![echo("d")], vs(&["b", "c"]), None);
    d.environment = config.environment.clone();

    assert_eq!(config.notification, None);
    assert_eq!(config.concurrency, -1);
    assert_eq!(config.working_dir, Some(String::from("/custom/directory")));
    assert_eq!(config.stdout, Some(String::from("none")));
    assert_eq!(config.stderr, Some(String::from("none")));
    assert_eq!(config.tasks.len(), 4);
    assert_eq!(config.tasks.get(&"a".to_string()), Some(&a));
    assert_eq!(config.tasks.get(&"b".to_string()), Some(&b));
    assert_eq!(config.tasks.get(&"c".to_string()), Some(&c));
    assert_eq!(config.tasks.get(&"d".to_string()), Some(&d));
  }

  #[test]
  fn concurrency_yaml() {
    let config = Config::from_path(CONCURRENCY_YAML).unwrap();

    let mut a1 = Task::new(
      "a1",
      vec![
        echo("Begin {task.id} at {date.utc.now}"),
        sleep("0.5"),
        echo("End a1"),
      ],
      vec![],
      None,
    );
    a1.environment = config.environment.clone();
    let mut a2 = Task::new(
      "a2",
      vec![
        echo("Begin {task.id} at {date.utc.today}"),
        sleep("1"),
        echo("End a2"),
      ],
      vec![],
      None,
    );
    a2.environment = config.environment.clone();
    let mut b = Task::new(
      "b",
      vec![
        echo("Begin {task.id} at {date.utc.time}"),
        sleep("0.5"),
        echo("End b"),
      ],
      vs(&["a1", "a2"]),
      None,
    );
    b.environment = config.environment.clone();
    let mut c = Task::new(
      "c",
      vec![
        echo("Begin {task.id} at {date.local.now}"),
        sleep("1"),
        echo("End c"),
      ],
      vs(&["a1"]),
      None,
    );
    c.environment = config.environment.clone();
    let mut d = Task::new(
      "d",
      vec![
        echo("Begin {task.id} at {date.local.today}"),
        sleep("0.5"),
        echo("End d"),
      ],
      vs(&["a1"]),
      None,
    );
    d.environment = config.environment.clone();
    let mut e = Task::new(
      "e",
      vec![
        echo("Begin {task.id} at {date.local.time}"),
        sleep("0.5"),
        echo("End e"),
      ],
      vs(&["b", "c", "d"]),
      None,
    );
    e.environment = config.environment.clone();
    let mut f = Task::new(
      "f",
      vec![
        echo("Begin {task.id} on {hostname}"),
        sleep("1"),
        echo("End f"),
      ],
      vs(&["c"]),
      None,
    );
    f.environment = config.environment.clone();

    assert_eq!(config.notification, None);
    assert_eq!(config.concurrency, 2);
    assert_eq!(config.tasks.len(), 7);
    assert_eq!(config.tasks.get(&"a1".to_string()), Some(&a1));
    assert_eq!(config.tasks.get(&"a2".to_string()), Some(&a2));
    assert_eq!(config.tasks.get(&"b".to_string()), Some(&b));
    assert_eq!(config.tasks.get(&"c".to_string()), Some(&c));
    assert_eq!(config.tasks.get(&"d".to_string()), Some(&d));
    assert_eq!(config.tasks.get(&"e".to_string()), Some(&e));
    assert_eq!(config.tasks.get(&"f".to_string()), Some(&f));
  }

  #[test]
  fn notification_yaml() {
    let config = Config::from_path(NOTIFICATION_YAML).unwrap();

    let mut a = Task::new(
      "a",
      vec![echo("Begin a"), sleep("0.5"), echo("End a")],
      vec![],
      None,
    );
    a.environment = config.environment.clone();
    let mut b = Task::new(
      "b",
      vec![echo("Begin b"), sleep("0.5"), echo("End b")],
      vs(&["a"]),
      None,
    );
    b.environment = config.environment.clone();
    let mut c = Task::new(
      "c",
      vec![echo("Begin c"), sleep("1"), echo("End c")],
      vs(&["a"]),
      None,
    );
    c.environment = config.environment.clone();
    let mut d = Task::new(
      "d",
      vec![echo("Begin d"), sleep("0.5"), echo("End d")],
      vs(&["a"]),
      None,
    );
    d.environment = config.environment.clone();
    let mut e = Task::new(
      "e",
      vec![echo("Begin e"), sleep("0.5"), echo("End e")],
      vs(&["b", "c", "d"]),
      None,
    );
    e.environment = config.environment.clone();

    let slack = Slack {
      url: "https://hooks.slack.com/services/XXXXX/XXXXX/XXXXX".to_string(),
      channel: "#channel".to_string(),
      username: Some("runtasktic".to_string()),
      emoji: Some(":rocket:".to_string()),
      when: None,
    };
    let discord = Discord {
      url: "https://discord.com/api/webhooks/XXXXX/XXXXX".to_string(),
      username: Some("runtasktic".to_string()),
      when: None,
    };
    let print = Print {
      output: "stderr".to_string(),
      when: None,
    };
    let email = Mail {
      from: MailAddress::NA {
        name: Some("Sender Name".to_string()),
        address: "sender@example.com".to_string(),
      },
      to: MailAddress::V(vec![MailAddress::NA {
        name: Some("Receiver Name".to_string()),
        address: "receiver@example.com".to_string(),
      }]),
      subject: "Subject".to_string(),
      smtp: MailSMTP {
        hostname: "smtp.example.com".to_string(),
        port: 1587,
        username: Some("sender@example.com".to_string()),
        secret: "secret-password".to_string(),
        tls: false,
      },
      when: None,
    };
    let notification = Notification {
      slack: Some(slack),
      discord: Some(discord),
      print: Some(print),
      mail: Some(email),
      when: WhenNotify::Always,
      messages: Messages::default(),
    };

    assert_eq!(config.notification, Some(notification));
    assert_eq!(config.concurrency, -1);
    assert_eq!(config.tasks.len(), 5);
    assert_eq!(config.tasks.get(&"a".to_string()), Some(&a));
    assert_eq!(config.tasks.get(&"b".to_string()), Some(&b));
    assert_eq!(config.tasks.get(&"c".to_string()), Some(&c));
    assert_eq!(config.tasks.get(&"d".to_string()), Some(&d));
    assert_eq!(config.tasks.get(&"e".to_string()), Some(&e));
  }

  #[test]
  fn on_failure_yaml() {
    let config = Config::from_path(ON_FAILURE_YAML).unwrap();

    let mut a = Task::new(
      "a",
      vec![echo("Begin a"), format!("unknown-cmd"), echo("End a")],
      vec![],
      Some(OnFailure::Continue),
    );
    a.environment = config.environment.clone();
    let mut b = Task::new(
      "b",
      vec![echo("Begin b"), format!("unknown-cmd"), echo("End b")],
      vs(&["a"]),
      Some(OnFailure::Exit),
    );
    b.environment = config.environment.clone();
    let mut c = Task::new(
      "c",
      vec![echo("Begin c"), sleep("1"), echo("End c")],
      vs(&["a"]),
      None,
    );
    c.environment = config.environment.clone();
    let mut d = Task::new(
      "d",
      vec![echo("Begin d"), sleep("0.5"), echo("End d")],
      vs(&["a"]),
      None,
    );
    d.environment = config.environment.clone();
    let mut e = Task::new(
      "e",
      vec![echo("Begin e"), sleep("0.5"), echo("End e")],
      vs(&["b", "c", "d"]),
      None,
    );
    e.environment = config.environment.clone();

    assert_eq!(config.on_failure, OnFailure::Continue);
    assert_eq!(config.notification, None);
    assert_eq!(config.concurrency, 2);
    assert_eq!(config.tasks.len(), 5);
    assert_eq!(config.tasks.get(&"a".to_string()), Some(&a));
    assert_eq!(config.tasks.get(&"b".to_string()), Some(&b));
    assert_eq!(config.tasks.get(&"c".to_string()), Some(&c));
    assert_eq!(config.tasks.get(&"d".to_string()), Some(&d));
    assert_eq!(config.tasks.get(&"e".to_string()), Some(&e));
  }

  fn echo(msg: &str) -> String {
    format!("echo {}", msg)
  }

  fn sleep(time: &str) -> String {
    format!("sleep {}", time)
  }

  fn vs(vec: &[&str]) -> Vec<String> {
    vec.iter().map(|s| s.to_string()).collect()
  }

  #[test]
  fn environment() {
    let config = Config::from_path(ENVIRONMENT).unwrap();
    let tasks = config.tasks;
    let global_env = format!("global_env value");

    let expected_slack = Slack {
      url: global_env.clone(),
      channel: global_env.clone(),
      username: Some(global_env.clone()),
      emoji: Some(global_env.clone()),
      when: None,
    };
    let expected_discord = Discord {
      url: global_env.clone(),
      username: Some(global_env.clone()),
      when: None,
    };
    let expected_print = Print {
      output: global_env.clone(),
      when: None,
    };
    let expected_email = Mail {
      from: MailAddress::NA {
        name: Some(global_env.clone()),
        address: global_env.clone(),
      },
      to: MailAddress::V(vec![MailAddress::NA {
        name: Some(global_env.clone()),
        address: global_env.clone(),
      }]),
      subject: global_env.clone(),
      smtp: MailSMTP {
        hostname: global_env.clone(),
        port: 1587,
        username: Some(global_env.clone()),
        secret: global_env.clone(),
        tls: false,
      },
      when: None,
    };
    let expected_notification = Notification {
      slack: Some(expected_slack),
      discord: Some(expected_discord),
      print: Some(expected_print),
      mail: Some(expected_email),
      when: WhenNotify::End,
      messages: Messages::default(),
    };

    assert_eq!(
      tasks.get("precedence").unwrap().full_command(),
      format!("from task_env_1, from env_task_file_2, from env_3, from env_file_4")
    );
    assert_eq!(tasks.get("empty").unwrap().full_command(), format!(""));
    assert_eq!(
      tasks.get("eq_no_quote").unwrap().full_command(),
      format!("no quotes")
    );
    assert_eq!(tasks.get("spaces").unwrap().full_command(), format!(""));
    assert_eq!(
      tasks.get("trim").unwrap().full_command(),
      format!("trim spaces")
    );
    assert_eq!(
      tasks.get("config_relative").unwrap().full_command(),
      format!("environment.yml environment resources tests/resources/environment.yml")
    );
    assert!(
      Regex::new(&format!("^/.*/{ENVIRONMENT}$"))
        .unwrap()
        .is_match(&tasks.get("config_realpath").unwrap().full_command())
    );
    assert!(
      Regex::new(&format!("^/.*/resources$"))
        .unwrap()
        .is_match(&tasks.get("config_dirpath").unwrap().full_command())
    );
    assert_eq!(config.notification, Some(expected_notification));
  }

  #[test]
  fn basename() {
    assert_eq!(super::basename("basename"), "basename");
    assert_eq!(super::basename("basename.yml"), "basename");
    assert_eq!(
      super::basename("basename.with.dots.yaml"),
      "basename.with.dots"
    );
  }
}
