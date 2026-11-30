use std::path::PathBuf;

#[cfg(windows)]
pub(super) fn pick(window: &tauri::WebviewWindow, folder: bool) -> Result<Vec<PathBuf>, String> {
    use windows::{
        Win32::{
            Foundation::{ERROR_CANCELLED, HWND},
            System::Com::{
                CLSCTX_INPROC_SERVER, COINIT_APARTMENTTHREADED, CoCreateInstance, CoInitializeEx,
                CoTaskMemFree, CoUninitialize,
            },
            UI::Shell::{
                FOS_ALLOWMULTISELECT, FOS_FORCEFILESYSTEM, FOS_PICKFOLDERS, FileOpenDialog,
                IFileOpenDialog, IShellItem, SIGDN_FILESYSPATH,
            },
        },
        core::HRESULT,
    };

    struct Apartment;
    impl Drop for Apartment {
        fn drop(&mut self) {
            // Balances the successful COM initialization on this thread.
            unsafe { CoUninitialize() }
        }
    }

    fn path(item: &IShellItem) -> windows::core::Result<PathBuf> {
        // The shell allocates the display name with the COM allocator.
        unsafe {
            let name = item.GetDisplayName(SIGDN_FILESYSPATH)?;
            let path = PathBuf::from(std::ffi::OsString::from_wide(name.as_wide()));
            CoTaskMemFree(Some(name.0.cast()));
            Ok(path)
        }
    }

    use std::os::windows::ffi::OsStringExt;
    let hwnd = window.hwnd().map_err(|error| error.to_string())?;
    let result = (|| -> windows::core::Result<Vec<PathBuf>> {
        // The dialog runs on a dedicated blocking thread with its own apartment.
        unsafe {
            CoInitializeEx(None, COINIT_APARTMENTTHREADED).ok()?;
            let _apartment = Apartment;
            let dialog: IFileOpenDialog =
                CoCreateInstance(&FileOpenDialog, None, CLSCTX_INPROC_SERVER)?;
            let options = if folder {
                FOS_PICKFOLDERS
            } else {
                FOS_ALLOWMULTISELECT
            };
            dialog.SetOptions(dialog.GetOptions()? | FOS_FORCEFILESYSTEM | options)?;
            if let Err(error) = dialog.Show(Some(HWND(hwnd.0))) {
                if error.code() == HRESULT::from_win32(ERROR_CANCELLED.0) {
                    return Ok(Vec::new());
                }
                return Err(error);
            }
            if folder {
                return Ok(vec![path(&dialog.GetResult()?)?]);
            }
            let items = dialog.GetResults()?;
            (0..items.GetCount()?)
                .map(|index| path(&items.GetItemAt(index)?))
                .collect()
        }
    })();
    result.map_err(|error| format!("Could not open the file picker: {error}"))
}

#[cfg(not(windows))]
pub(super) fn pick(_: &tauri::WebviewWindow, _: bool) -> Result<Vec<PathBuf>, String> {
    Err("The native file picker is available on Windows".to_owned())
}
