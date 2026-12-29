//! Neutral settings contribution slots and read-only scope for desktop shell settings pages.

use std::{collections::BTreeSet, rc::Rc};

use affine_client::{AccountAccess, DEFAULT_CLOUD_SERVER_ID};
use affine_store::{AccountScope, CanonicalOrigin};
use ui::{App, SharedString};

use super::{CONTRIBUTED_ID_PREFIX, ShellLocale, WindowContributions};
use crate::DesktopShellView;

/// Read-only shell context passed to contributed settings controls.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SettingsScope {
    account: Option<AccountScope>,
    origin: Option<CanonicalOrigin>,
    workspace_id: String,
    session_epoch: Option<u64>,
    server_features: Option<BTreeSet<String>>,
}

impl SettingsScope {
    /// Active signed-in cloud account for the active workspace or shell, if any.
    pub fn account(&self) -> Option<&AccountScope> {
        self.account.as_ref()
    }

    /// Server origin associated with the active workspace, active account, or default server.
    pub fn origin(&self) -> Option<&CanonicalOrigin> {
        self.origin.as_ref()
    }

    /// Active workspace identifier (remote workspace ID when cloud-bound, else local ID).
    pub fn workspace_id(&self) -> &str {
        &self.workspace_id
    }

    /// Whether the server at [`Self::origin`] advertises `feature`.
    ///
    /// Returns `None` when no server origin is known or the server feature set is unknown or
    /// unsupported. Returns `Some(false)` when a known feature set omits `feature`.
    pub fn has_feature(&self, feature: &str) -> Option<bool> {
        self.server_features
            .as_ref()
            .map(|features| features.contains(feature))
    }

    /// Whether `other` refers to the same account, server origin, workspace, and sign-in epoch,
    /// ignoring asynchronous `server_features` updates.
    pub(crate) fn same_identity(&self, other: &Self) -> bool {
        self.account == other.account
            && self.origin == other.origin
            && self.workspace_id == other.workspace_id
            && self.session_epoch == other.session_epoch
    }
}

/// Confirmation dialog copy shown before committing a contributed settings toggle.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SettingsToggleConfirm {
    pub title: SharedString,
    pub body: SharedString,
    pub confirm_label: SharedString,
    pub destructive: bool,
}

/// Current presentation and optional confirmation metadata of a contributed settings toggle.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ToggleState {
    pub label: SharedString,
    pub description: SharedString,
    pub checked: bool,
    pub confirm: Option<SettingsToggleConfirm>,
}

/// A contributed boolean toggle row rendered at the start of `Editor -> General`.
#[derive(Clone)]
pub struct SettingsToggle {
    /// Starts with [`CONTRIBUTED_ID_PREFIX`] and is unique among contributed toggles.
    pub id: &'static str,
    /// Reads the current row state for `scope` and `locale`, or `None` to hide the row.
    pub read: Rc<dyn Fn(&SettingsScope, ShellLocale, &App) -> Option<ToggleState>>,
    /// Commits the next boolean state. Returning `true` closes Settings and refreshes
    /// contributed views and visibility.
    pub commit: Rc<dyn Fn(bool, &mut App) -> bool>,
    /// Contributed sidebar tab IDs whose unmounted document views are evicted when this toggle
    /// commits. An empty slice leaves unmounted tab caches intact.
    pub invalidates_tabs: &'static [&'static str],
}

impl WindowContributions<'_> {
    /// Register a contributed toggle row at the start of `Editor -> General`.
    ///
    /// A toggle with the same ID replaces the previous registration. A toggle whose ID does not
    /// start with [`CONTRIBUTED_ID_PREFIX`] is ignored.
    pub fn add_editor_general_toggle(&mut self, row: SettingsToggle) {
        if !row.id.starts_with(CONTRIBUTED_ID_PREFIX) {
            return;
        }
        let contributions = &mut self.shell.contributions;
        contributions.editor_general_toggle_gen =
            contributions.editor_general_toggle_gen.wrapping_add(1);
        let reg_gen = contributions.editor_general_toggle_gen;
        contributions
            .editor_general_toggles
            .retain(|(_, known)| known.id != row.id);
        contributions.editor_general_toggles.push((reg_gen, row));
        self.ensure_server_features_requested();
    }
}

impl DesktopShellView {
    /// Build the read-only settings scope for the active workspace and server origin.
    pub(crate) fn settings_scope(&self) -> SettingsScope {
        let (ws_account, workspace_id) = self.active_workspace_scope_parts();
        let usable = |scope: &&AccountScope| {
            !matches!(
                self.cloud.access(scope),
                AccountAccess::Sealed | AccountAccess::SignedOut
            )
        };
        let account = ws_account
            .filter(usable)
            .or_else(|| self.cloud.active_scope.as_ref().filter(usable))
            .cloned();
        let session_epoch = account
            .as_ref()
            .and_then(|scope| self.cloud.session_epochs.get(scope).copied());
        let origin = account
            .as_ref()
            .map(|scope| scope.origin.clone())
            .or_else(|| ws_account.map(|scope| scope.origin.clone()))
            .or_else(|| {
                self.cloud
                    .servers
                    .iter()
                    .find(|entry| entry.id == DEFAULT_CLOUD_SERVER_ID || entry.built_in)
                    .or_else(|| self.cloud.servers.first())
                    .and_then(|entry| CanonicalOrigin::parse(&entry.base_url).ok())
            });
        let server_features = origin.as_ref().and_then(|origin| {
            let entry = self
                .cloud
                .servers
                .iter()
                .find(|entry| entry.base_url == origin.as_str())?;
            Some(entry.feature_names()?.map(str::to_owned).collect())
        });
        SettingsScope {
            account,
            origin,
            workspace_id: workspace_id.to_owned(),
            session_epoch,
            server_features,
        }
    }
}
