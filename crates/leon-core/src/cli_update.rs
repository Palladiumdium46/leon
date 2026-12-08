//! The coding CLIs' installs and updates (DOCTOR-4, I54): each CLI's
//! version is compared with its repository's latest release whenever Leon
//! looks for its own (`update`). On the user's word only, Leon installs a
//! missing CLI with its vendor's installer, updates one it manages, or
//! starts managing one the user installed (`clis.managed`). One runs at a
//! time per CLI: a second click while it runs is ignored. After an install
//! or an update, `PATH` is read again (I11, I54), then the CLI's version,
//! Doctor and the CLI's models, so its new models show without a restart;
//! an install whose CLI is not found then failed, and an update that left
//! the version as it was says so. Conversations keep running; on Windows,
//! where a running program cannot be replaced, whether an update copes
//! with a CLI an open conversation holds is ⚠️ not verified.

use std::sync::Arc;

use leon_domain::{BackendKind, CliAction};

use crate::app::Core;
use crate::repo::Internal;

/// A CLI's installed version (`None`: not installed) and its latest
/// release's (`None`: not installed, or GitHub could not tell).
pub(crate) type CliRead = (Option<String>, Option<String>);

/// What a CLI's installer or update said, or, when it failed, why; whether
/// an update left the version as it was; and the version read after it.
#[derive(Debug)]
pub(crate) struct CliDone {
    pub(crate) action: CliAction,
    pub(crate) said: Result<String, String>,
    pub(crate) unchanged: bool,
    pub(crate) version: Option<String>,
}

impl Core {
    /// Asks `backend`'s installed version and, when it is installed, its
    /// latest release, in the background, for check `round`.
    pub(crate) fn check_cli(&self, backend: BackendKind, round: u64) {
        let (backends, github) = (
            Arc::clone(&self.ports.backends),
            Arc::clone(&self.ports.github),
        );
        let tx = self.internal_tx.clone();
        crate::jobs::spawn(move || {
            let installed = backends.version(backend);
            let latest = installed.as_ref().and_then(|_| {
                let repo = backend.releases();
                match github.latest_release(repo) {
                    Ok(release) => Some(release.version),
                    Err(error) => {
                        tracing::warn!(cli = backend.id(), repo, %error, "could not read a CLI's latest release");
                        None
                    }
                }
            });
            let _ = tx.send(Internal::CliRead(backend, round, (installed, latest)));
        });
    }

    /// What `backend`'s version and its latest release are, unless a later
    /// check was asked since; what runs for it, and what that said, are
    /// kept.
    pub(crate) fn cli_read(
        &mut self,
        backend: BackendKind,
        round: u64,
        (installed, latest): CliRead,
    ) {
        if round < self.cli_round {
            return;
        }
        let cli = self.cli_updates.entry(backend).or_default();
        cli.installed = installed;
        cli.latest = latest;
        self.show_doctor();
    }

    /// What the user asked Leon to do for `backend`.
    pub(crate) fn cli_action(&mut self, backend: BackendKind, action: CliAction) {
        let managed = self.manages(backend);
        let allowed = self.cli_updates.get(&backend).is_some_and(|cli| {
            cli.running.is_none()
                && match action {
                    CliAction::Install => cli.installed.is_none(),
                    CliAction::Update => managed && cli.installed.is_some(),
                    CliAction::Manage => !managed,
                }
        });
        if !allowed {
            return;
        }
        match action {
            CliAction::Manage => self.manage_cli(backend),
            CliAction::Install | CliAction::Update => self.run_cli(backend, action),
        }
    }

    /// Leon manages `backend` (`clis.managed`).
    pub(crate) fn manages(&self, backend: BackendKind) -> bool {
        self.state.settings.managed_clis.contains(&backend)
    }

    /// Adds `backend` to the CLIs Leon manages, saved in the config file.
    fn manage_cli(&mut self, backend: BackendKind) {
        if self.manages(backend) {
            return;
        }
        let mut settings = self.state.settings.clone();
        settings.managed_clis.push(backend);
        self.save_settings(settings);
        self.show_doctor();
    }

    /// Installs or updates `backend` in the background, then reads `PATH`
    /// and its version again: an install whose CLI is not found then
    /// failed.
    fn run_cli(&mut self, backend: BackendKind, action: CliAction) {
        let mut before = None;
        if let Some(cli) = self.cli_updates.get_mut(&backend) {
            cli.running = Some(action);
            cli.said = None;
            cli.unchanged = false;
            before.clone_from(&cli.installed);
        }
        self.show_doctor();
        let backends = Arc::clone(&self.ports.backends);
        let reread_path = self.ports.reread_path;
        let tx = self.internal_tx.clone();
        crate::jobs::spawn(move || {
            let said = match action {
                CliAction::Install => backends.install(backend),
                CliAction::Update | CliAction::Manage => backends.update(backend),
            };
            reread_path();
            let version = backends.version(backend);
            let unchanged = action == CliAction::Update
                && said.is_ok()
                && before.is_some()
                && version == before;
            let said = match said {
                Ok(_) if action == CliAction::Install && version.is_none() => Err(format!(
                    "installed, but {} is not found on PATH",
                    backend.display_name()
                )),
                said => said.map_err(|e| e.message),
            };
            let _ = tx.send(Internal::CliDone(
                backend,
                CliDone {
                    action,
                    said,
                    unchanged,
                    version,
                },
            ));
        });
    }

    /// `backend`'s installer or update is done: what it said and the version
    /// read after it show; a CLI installed is managed; Doctor and the CLI's
    /// models are read again.
    pub(crate) fn cli_done(&mut self, backend: BackendKind, done: CliDone) {
        let installed = done.action == CliAction::Install && done.said.is_ok();
        if let Some(cli) = self.cli_updates.get_mut(&backend) {
            cli.running = None;
            cli.installed = done.version;
            cli.said = Some((done.action, done.said));
            cli.unchanged = done.unchanged;
        }
        if installed {
            self.manage_cli(backend);
        }
        self.show_doctor();
        self.run_doctor();
        self.ask_models([backend]);
    }
}
