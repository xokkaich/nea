//! The folder downloads are saved in (Nea+ settings, `custom.downloads.folder`):
//! the settings page asks for the system's folder picker with a message, and
//! the folder chosen goes to the settings like any other change. The
//! engine is told the folder for each download as it starts
//! (`download_watch`).

use std::path::PathBuf;

use webview2_com::take_pwstr;
use windows::{
    Win32::{
        Foundation::HWND,
        System::Com::{CLSCTX_INPROC_SERVER, CoCreateInstance},
        UI::Shell::{FOS_FORCEFILESYSTEM, FOS_PICKFOLDERS, FileOpenDialog, IFileOpenDialog, SIGDN_FILESYSPATH},
    },
    core::HSTRING,
};

use super::App;

impl App {
    /// Lets the person pick the downloads folder, and keeps it.
    pub(super) fn choose_download_folder(&mut self) {
        let title = crate::lang::tr("Choose the folder for downloads").into_owned();
        let Some(folder) = pick_folder(self.hwnd, &title) else { return };
        let mut next = self.settings.clone();
        next.custom.downloads.folder = folder.to_string_lossy().into_owned();
        next.custom.clamp();
        self.install_settings(next, true);
    }
}

/// The system folder picker (IFileOpenDialog with FOS_PICKFOLDERS).
fn pick_folder(owner: HWND, title: &str) -> Option<PathBuf> {
    let _modal = crate::diag::modal();
    unsafe {
        let dialog: IFileOpenDialog = CoCreateInstance(&FileOpenDialog, None, CLSCTX_INPROC_SERVER).ok()?;
        let options = dialog.GetOptions().ok()?;
        dialog.SetOptions(options | FOS_PICKFOLDERS | FOS_FORCEFILESYSTEM).ok()?;
        let _ = dialog.SetTitle(&HSTRING::from(title));
        dialog.Show(Some(owner)).ok()?;
        let item = dialog.GetResult().ok()?;
        let path = item.GetDisplayName(SIGDN_FILESYSPATH).ok()?;
        Some(PathBuf::from(take_pwstr(path)))
    }
}
