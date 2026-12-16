use std::path::{Path, PathBuf};

use crate::spawn;

#[derive(Debug, Clone, PartialEq)]
pub struct DesktopApp {
    pub(crate) name: String,
    pub(crate) exec: String,
    pub(crate) icon: Option<String>,
    pub(crate) icon_path: Option<PathBuf>,
    pub(crate) description: Option<String>,
    // prismshell: id файла, категории, ключевые слова, общее имя, путь к .desktop
    // prismshell: the file id, categories, keywords, the generic name, the .desktop path
    pub(crate) id: String,
    pub(crate) categories: Vec<String>,
    pub(crate) keywords: Vec<String>,
    pub(crate) generic: Option<String>,
    pub(crate) path: PathBuf,
    // prismshell (patch 30): StartupWMClass=, the window's app_id when it differs from the file's name ("TelegramDesktop")
    pub(crate) wm_class: Option<String>,
    // prismshell (patch 35): the [Desktop Action …] sections in the order Actions= lists them ("new private window")
    pub(crate) actions: Vec<DesktopAction>,
}

// prismshell (patch 35): one action from a .desktop file: its (translated) name and its command
#[derive(Debug, Clone, PartialEq)]
pub struct DesktopAction {
    pub(crate) name: String,
    pub(crate) exec: String,
}

impl DesktopAction {
    pub fn name(&self) -> &str {
        &self.name
    }

    pub fn exec(&self) -> &str {
        &self.exec
    }

    // starts it and moves on without waiting
    pub fn launch(&self) {
        spawn(&self.exec);
    }
}

impl DesktopApp {
    pub fn name(&self) -> &str {
        &self.name
    }

    // the command line, without the %f style placeholders
    pub fn exec(&self) -> &str {
        &self.exec
    }

    // the icon's name in the icon theme, like "firefox"
    pub fn icon(&self) -> Option<&str> {
        self.icon.as_deref()
    }

    // the image file for the icon, a png when the theme has one
    pub fn icon_path(&self) -> Option<&Path> {
        self.icon_path.as_deref()
    }

    // the entry's Comment, or its GenericName like "Web Browser" when it has none
    pub fn description(&self) -> Option<&str> {
        self.description.as_deref()
    }

    // prismshell: the desktop file id without ".desktop", like "org.mozilla.firefox"
    pub fn id(&self) -> &str {
        &self.id
    }

    // prismshell: Categories= from the entry, like ["Network", "WebBrowser"]
    pub fn categories(&self) -> &[String] {
        &self.categories
    }

    // prismshell: Keywords= (localised when the entry has them), for search
    pub fn keywords(&self) -> &[String] {
        &self.keywords
    }

    // prismshell: GenericName=, like "Web Browser"
    pub fn generic(&self) -> Option<&str> {
        self.generic.as_deref()
    }

    // prismshell: where the .desktop file lives
    pub fn path(&self) -> &Path {
        &self.path
    }

    // prismshell (patch 30): StartupWMClass=, like "TelegramDesktop" for org.telegram.desktop
    pub fn wm_class(&self) -> Option<&str> {
        self.wm_class.as_deref()
    }

    // prismshell (patch 35): what the .desktop file offers besides plain opening
    pub fn actions(&self) -> &[DesktopAction] {
        &self.actions
    }

    // starts the program and moves on without waiting for it
    pub fn launch(&self) {
        spawn(&self.exec);
    }
}
