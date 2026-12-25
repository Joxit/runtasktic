use crate::config::{Config, OnFailure};
use crate::fst::TaskFst;
use crate::process::Process;
use crate::utils::eta::Eta;
use crate::utils::logger;
use crate::utils::traits::{Executable, WaitSchedule};
use anyhow::{Context, Result};
use chrono::Local;
use clap::Parser;
use cron::Schedule;
use libc::{SIG_IGN, SIGHUP, fork, signal};
use std::collections::HashSet;
use std::fs;
use std::future::IntoFuture;
use std::path::{Path, PathBuf};
use tokio::{runtime::Runtime, task::JoinHandle};

#[derive(Parser, Debug)]
pub struct Run {
  /// Configurations path (YAML)
  #[arg()]
  config: Vec<PathBuf>,
  /// Override the starting task to focus on specific jobs we want to process.
  /// When using many configuration files, start states must be in the first configuration file.
  /// Can be many task ids with comma separated values.
  #[arg(long = "start", short = 's', number_of_values = 1)]
  starts: Vec<String>,
  /// File with ids overriding the starting task to focus on specific jobs we want to process.
  /// When using many configuration files, start states must be in the first configuration file.
  /// The file must be one id per line.
  #[arg(long = "start-file", number_of_values = 1)]
  starts_file: Vec<String>,
  /// Set to done listed tasks if the job had already been started before.
  /// Can be many task ids with comma separated values.
  #[arg(long = "done", number_of_values = 1)]
  done: Vec<String>,
  /// File with ids overriding the done tasks if the job had already been started before.
  /// The file must be one id per line.
  #[arg(long = "done-file", number_of_values = 1)]
  done_file: Vec<String>,
  /// Run the task in background
  #[arg(long = "background", short = 'b')]
  background: bool,
  /// Schedule your tasks using cron expression.
  #[arg(long = "cron")]
  cron: Option<Schedule>,
  /// Notification rule to apply `all`, `none`, `<notification provider>`, `<when>` or `<notification provider>:<when>`. Can be repeated or join with comma `,`
  #[arg(long = "notification", value_delimiter = ',')]
  notification: Vec<super::NotificationArg>,
  /// Show progress with the estimated number of seconds before finishing.
  #[arg(long = "eta")]
  eta: bool,
  /// Override configuration's value for stdout. Use `none` or `/dev/null` to disable output and use `-` for inherit.
  #[arg(long = "stdout")]
  stdout: Option<String>,
  /// Override configuration's value for stderr. Use `none` or `/dev/null` to disable output and use `-` for inherit.
  #[arg(long = "stderr")]
  stderr: Option<String>,
  /// Display debug messages on STDERR
  #[arg(long = "verbose", short = 'v')]
  verbose: bool,
}

impl Run {
  pub fn exec(&self) -> Result<()> {
    if self.verbose {
      logger::init_with_level(log::Level::Debug, "runtasktik::run")?;
    }
    for config in &self.config {
      ensure!(
        config.exists(),
        "The config file {} does not exists",
        config.display()
      )
    }
    let timezone = Local::now().timezone();

    if self.config.is_empty() {
      crate::Runtasktic::display_help("run");
    }

    if self.background && unsafe { fork() } != 0 {
      // The main process should return
      return Ok(());
    } else if self.background {
      // Ignoring SIGHUP in background mode
      unsafe { signal(SIGHUP, SIG_IGN) };
    }

    let starts = self.starts()?;
    let done = self.done()?;

    loop {
      self.cron.wait(timezone);

      for (i, config) in self.config.iter().enumerate() {
        let starts = if i == 0 { &starts } else { &vec![] };
        self.run(&config.as_path(), starts, &done)?;
      }
      if self.cron.is_none() {
        return Ok(());
      }
    }
  }

  fn run(&self, config_path: &Path, starts: &Vec<String>, done: &HashSet<String>) -> Result<()> {
    let rt = Runtime::new()?;

    let mut config = Config::from_path(&config_path)
      .with_context(|| format!("Can't process the config file {}", config_path.display()))?;

    if config.tasks().is_empty() {
      bail!(
        "Need at least one task in the config file to run: `{}`",
        config_path.display()
      );
    }

    for notif_arg in &self.notification {
      notif_arg.config_mut(&mut config);
    }

    let mut graph = TaskFst::new();
    for task in config.tasks_values_mut() {
      task.set_state(graph.add_state(task.id()));
    }

    for task in config.tasks.values() {
      if (task.depends_on.len() == 0 && starts.len() == 0)
        || (starts.len() > 0 && starts.contains(task.id()))
      {
        graph.add_start_state(task.state());
      } else {
        for prev in task.depends_on.iter() {
          let err_msg = anyhow!("{} depends on {} but does not exists", task.id(), prev);
          let prev_state = config.tasks.get(prev).ok_or(err_msg)?.state();
          graph.add_arc(prev_state, task.state());
        }
      }
    }

    if graph.is_cyclic() {
      bail!("Can't execute your configuration. There is a deadlock in your tasks !");
    }

    config.set_stdout(&self.stdout.clone());
    config.set_stderr(&self.stderr.clone());

    let processes: &mut Vec<Option<Process>> = &mut vec![];
    for _ in 0..graph.len() {
      processes.push(None);
    }

    let mut joins: Vec<JoinHandle<()>> = vec![];
    let mut exit_success = 0;
    let mut exit_failure = 0;
    let mut ask_for_exit = false;
    let graph_iter = &mut graph.iter();

    if starts.len() != 0 {
      graph
        .reachable_states()
        .iter()
        .enumerate()
        .filter(|(_, reachable)| !*reachable)
        .for_each(|(state, _)| graph_iter.set_done(state));
    }

    let mut eta = Eta::new(
      self.eta,
      self.background,
      config.stderr.clone(),
      graph_iter.n_todo() as usize,
    )?;

    let start = Local::now();
    loop {
      if graph_iter.has_next()
        && (graph_iter.n_in_progress() < config.concurrency || config.concurrency < 0)
        && !ask_for_exit
      {
        let task_fst = graph_iter.next().unwrap();
        let label = task_fst.label().to_string();
        let task = config.tasks().get(&label).unwrap();
        if done.contains(task_fst.label()) {
          debug!("Task {label} already marked as done");
          graph_iter.mark_done(task_fst.id());
        } else {
          debug!("Executing task {label}");
          let process = task.exec(&config, self.background)?;
          processes[task_fst.id()] = Some(process);
        }
      } else if graph_iter.is_done() {
        break;
      } else {
        let mut done = 0;
        for id in 0..processes.len() {
          if let Some(process) = processes[id].as_mut() {
            if let Ok(Some(exit)) = process.try_wait() {
              let label = graph.get_state_from_id(id).label().to_string();
              let is_failure = if exit.success {
                exit_success = exit_success + 1;
                false
              } else {
                exit_failure = exit_failure + 1;
                true
              };
              debug!(
                "Task {label} finished with status code {} in {}s",
                exit.status, exit.elapsed
              );

              done = done + 1;
              graph_iter.mark_done(id);
              processes[id] = None;

              if let Some(notification) = config.notification.clone() {
                let task = config.tasks.get(&label).unwrap().clone();
                let join = rt.spawn(async move {
                  notification.notify_task_end(&task, exit).await;
                });
                joins.push(join);
                joins = joins
                  .into_iter()
                  .filter(|j| !j.is_finished())
                  .collect::<Vec<JoinHandle<()>>>();
              }
              let on_failure = config.tasks.get(&label).unwrap().on_failure.clone();

              if is_failure && on_failure.unwrap_or(config.on_failure) == OnFailure::Exit {
                ask_for_exit = true;
              }
              eta.finished_task();
            }
          }
        }

        if graph_iter.n_in_progress() == 0 && ask_for_exit {
          break;
        } else if done == 0 {
          std::thread::sleep(std::time::Duration::from_millis(100));
        }
      }
      eta.tick();
    }

    for join in joins.into_iter() {
      rt.block_on(join.into_future())?;
    }

    if let Some(notification) = config.notification {
      rt.block_on(notification.notify_all_tasks_end(
        exit_success,
        exit_failure,
        ask_for_exit,
        &config.environment,
      ));
    }

    let elapsed = (Local::now() - start).num_milliseconds() as f64 / 1000f64;
    debug!("All task ended, {exit_success} success and {exit_failure} failures in {elapsed}s",);
    eta.end();

    Ok(())
  }

  fn starts(&self) -> anyhow::Result<Vec<String>> {
    let mut starts = vec![self.starts.clone()];
    for file in &self.starts_file {
      starts.push(
        fs::read_to_string(file)?
          .split("\n")
          .filter(|s| !s.is_empty())
          .map(|s| s.to_string())
          .collect(),
      );
    }
    Ok(starts.concat())
  }

  fn done(&self) -> anyhow::Result<HashSet<String>> {
    let mut done = vec![self.done.clone()];
    for file in &self.done_file {
      done.push(
        fs::read_to_string(file)?
          .split("\n")
          .filter(|s| !s.is_empty())
          .map(|s| s.to_string())
          .collect(),
      );
    }
    Ok(HashSet::from_iter(done.concat().into_iter()))
  }
}
