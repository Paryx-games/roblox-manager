#[cfg(not(target_os = "windows"))]
compile_error!("RM Export Viewer supports Windows only.");

use iced::widget::{
    button, column, container, pick_list, row, scrollable, text, text_input, Space,
};
use iced::{
    application, event, keyboard, window, Alignment, Color, Element, Length, Size, Task, Theme,
};
use ram_core::account_export::{ExportFormat, TXT_V2_HEADER};
use std::collections::BTreeMap;
use std::io::{Read, Write};
use std::path::PathBuf;
use std::sync::Arc;
use zeroize::{Zeroize, Zeroizing};

const MAX_CONTAINER_BYTES: usize = ram_core::account_export::MAX_EXPORT_BYTES * 2;

type ExportRow = Vec<(String, String)>;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum OutputFormat {
    Json,
    Csv,
}

impl OutputFormat {
    fn extension(self) -> &'static str {
        match self {
            Self::Json => "json",
            Self::Csv => "csv",
        }
    }
}

impl Default for OutputFormat {
    fn default() -> Self {
        Self::Json
    }
}

impl std::fmt::Display for OutputFormat {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            Self::Json => "JSON",
            Self::Csv => "CSV",
        })
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum BrowserMode {
    Open,
    Save,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Drive(char);

impl std::fmt::Display for Drive {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}:", self.0)
    }
}

impl Drive {
    fn root(self) -> PathBuf {
        PathBuf::from(format!("{self}\\"))
    }
}

fn logical_drives() -> Vec<Drive> {
    // SAFETY: GetLogicalDrives takes no arguments and returns a bit mask.
    let mask = unsafe { windows_sys::Win32::Storage::FileSystem::GetLogicalDrives() };
    (0..26)
        .filter(|index| mask & (1 << index) != 0)
        .map(|index| Drive(char::from(b'A' + index)))
        .collect()
}

#[derive(Clone)]
struct BrowserEntry {
    name: String,
    path: PathBuf,
    is_directory: bool,
}

struct DirectoryBrowser {
    mode: BrowserMode,
    directory: PathBuf,
    filename: String,
    filter: String,
    entries: Vec<BrowserEntry>,
    selected_entry: Option<usize>,
    loading: bool,
    error: Option<String>,
    generation: u64,
    overwrite_pending: Option<PathBuf>,
    drives: Vec<Drive>,
}

#[derive(Clone)]
enum SaveResult {
    Saved,
    AlreadyExists(PathBuf),
}

struct DecryptedExport {
    bytes: Vec<u8>,
    rows: Vec<ExportRow>,
    conversion_notice: Option<&'static str>,
}

impl Drop for DecryptedExport {
    fn drop(&mut self) {
        self.bytes.zeroize();
        for row in &mut self.rows {
            for (_, value) in row {
                value.zeroize();
            }
        }
    }
}

#[derive(Default)]
struct ExportViewer {
    source: Option<PathBuf>,
    container: Vec<u8>,
    password: String,
    decrypted: Option<Arc<DecryptedExport>>,
    revealed_cookies: Vec<bool>,
    output_format: OutputFormat,
    browser: Option<DirectoryBrowser>,
    browser_generation: u64,
    error: Option<String>,
    notice: Option<String>,
    busy: bool,
    busy_message: Option<&'static str>,
    drop_target_active: bool,
    operation_id: u64,
}

#[derive(Clone)]
enum Message {
    OpenFile,
    CloseBrowser,
    NavigateUp,
    NavigateDownloads,
    NavigateDrive(Drive),
    RefreshDirectory,
    SelectBrowserEntry(BrowserEntry),
    DirectoryLoaded {
        generation: u64,
        result: Result<Vec<BrowserEntry>, &'static str>,
    },
    SaveFormatChanged(OutputFormat),
    SaveFilenameChanged(String),
    BrowserFilterChanged(String),
    BrowserSelectionUp,
    BrowserSelectionDown,
    ActivateBrowserSelection,
    SaveFile,
    ConfirmOverwrite,
    CancelOverwrite,
    SaveFinished {
        operation_id: u64,
        result: Result<SaveResult, &'static str>,
    },
    FileDropped(PathBuf),
    FileHovered,
    FilesHoveredLeft,
    ContainerLoaded {
        operation_id: u64,
        result: Result<(PathBuf, Vec<u8>), &'static str>,
    },
    PasswordChanged(String),
    Decrypt,
    DecryptionFinished {
        operation_id: u64,
        result: Result<Arc<DecryptedExport>, &'static str>,
    },
    ToggleCookie(usize),
    SavePlaintext,
    Clear,
}

impl std::fmt::Debug for Message {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::OpenFile => f.write_str("OpenFile"),
            Self::CloseBrowser => f.write_str("CloseBrowser"),
            Self::NavigateUp => f.write_str("NavigateUp"),
            Self::NavigateDownloads => f.write_str("NavigateDownloads"),
            Self::NavigateDrive(_) => f.write_str("NavigateDrive"),
            Self::RefreshDirectory => f.write_str("RefreshDirectory"),
            Self::SelectBrowserEntry(entry) => f
                .debug_struct("SelectBrowserEntry")
                .field("kind", &if entry.is_directory { "folder" } else { "file" })
                .finish(),
            Self::DirectoryLoaded { generation, result } => f
                .debug_struct("DirectoryLoaded")
                .field("generation", generation)
                .field("result", &if result.is_ok() { "success" } else { "failed" })
                .finish(),
            Self::SaveFormatChanged(format) => {
                f.debug_tuple("SaveFormatChanged").field(format).finish()
            }
            Self::SaveFilenameChanged(_) => f.write_str("SaveFilenameChanged([name])"),
            Self::BrowserFilterChanged(_) => f.write_str("BrowserFilterChanged([filter])"),
            Self::BrowserSelectionUp => f.write_str("BrowserSelectionUp"),
            Self::BrowserSelectionDown => f.write_str("BrowserSelectionDown"),
            Self::ActivateBrowserSelection => f.write_str("ActivateBrowserSelection"),
            Self::SaveFile => f.write_str("SaveFile"),
            Self::ConfirmOverwrite => f.write_str("ConfirmOverwrite"),
            Self::CancelOverwrite => f.write_str("CancelOverwrite"),
            Self::SaveFinished {
                operation_id,
                result,
            } => f
                .debug_struct("SaveFinished")
                .field("operation_id", operation_id)
                .field("result", &if result.is_ok() { "success" } else { "failed" })
                .finish(),
            Self::FileDropped(_) => f.write_str("FileDropped([path])"),
            Self::FileHovered => f.write_str("FileHovered"),
            Self::FilesHoveredLeft => f.write_str("FilesHoveredLeft"),
            Self::ContainerLoaded {
                operation_id,
                result,
            } => f
                .debug_struct("ContainerLoaded")
                .field("operation_id", operation_id)
                .field("result", &if result.is_ok() { "success" } else { "failed" })
                .finish(),
            Self::PasswordChanged(_) => f.write_str("PasswordChanged([redacted])"),
            Self::Decrypt => f.write_str("Decrypt"),
            Self::DecryptionFinished {
                operation_id,
                result,
            } => f
                .debug_struct("DecryptionFinished")
                .field("operation_id", operation_id)
                .field("result", &if result.is_ok() { "success" } else { "failed" })
                .finish(),
            Self::ToggleCookie(index) => f.debug_tuple("ToggleCookie").field(index).finish(),
            Self::SavePlaintext => f.write_str("SavePlaintext"),
            Self::Clear => f.write_str("Clear"),
        }
    }
}

fn main() -> iced::Result {
    let icon = window::icon::from_file_data(
        include_bytes!("../assets/icon.png"),
        Some(image::ImageFormat::Png),
    )
    .expect("the bundled viewer icon must be a valid PNG");
    application(ExportViewer::default, update, view)
        .title(|_: &ExportViewer| format!("RM Export Viewer {}", env!("CARGO_PKG_VERSION")))
        .theme(|_: &ExportViewer| {
            Theme::custom(
                "Roblox Manager",
                iced::theme::Palette {
                    background: Color::from_rgb8(10, 10, 11),
                    text: Color::from_rgb8(240, 240, 241),
                    primary: Color::from_rgb8(62, 99, 246),
                    success: Color::from_rgb8(50, 184, 92),
                    warning: Color::from_rgb8(224, 169, 62),
                    danger: Color::from_rgb8(224, 85, 90),
                },
            )
        })
        .subscription(|_| event::listen_with(handle_platform_event))
        .window(window::Settings {
            size: Size::new(920.0, 720.0),
            min_size: Some(Size::new(720.0, 540.0)),
            icon: Some(icon),
            ..Default::default()
        })
        .run()
}

fn handle_platform_event(
    event: iced::Event,
    status: event::Status,
    _: window::Id,
) -> Option<Message> {
    if status != event::Status::Ignored {
        return None;
    }

    match event {
        iced::Event::Keyboard(keyboard::Event::KeyPressed {
            key,
            modifiers,
            repeat: false,
            ..
        }) if modifiers == keyboard::Modifiers::CTRL
            && matches!(key.as_ref(), keyboard::Key::Character("o" | "O")) =>
        {
            Some(Message::OpenFile)
        }
        iced::Event::Keyboard(keyboard::Event::KeyPressed {
            key,
            modifiers,
            repeat: false,
            ..
        }) if modifiers == keyboard::Modifiers::default() => browser_keyboard_message(&key),
        iced::Event::Window(window::Event::FileHovered(_)) => Some(Message::FileHovered),
        iced::Event::Window(window::Event::FilesHoveredLeft) => Some(Message::FilesHoveredLeft),
        iced::Event::Window(window::Event::FileDropped(path)) => Some(Message::FileDropped(path)),
        _ => None,
    }
}

fn browser_keyboard_message(key: &keyboard::Key) -> Option<Message> {
    match key {
        keyboard::Key::Named(keyboard::key::Named::ArrowUp) => Some(Message::BrowserSelectionUp),
        keyboard::Key::Named(keyboard::key::Named::ArrowDown) => {
            Some(Message::BrowserSelectionDown)
        }
        keyboard::Key::Named(keyboard::key::Named::Enter | keyboard::key::Named::Space) => {
            Some(Message::ActivateBrowserSelection)
        }
        _ => None,
    }
}

fn start_read(app: &mut ExportViewer, path: PathBuf) -> Task<Message> {
    if app.busy {
        return Task::none();
    }

    app.clear_plaintext();
    app.container.zeroize();
    app.source = None;
    app.password.zeroize();
    app.error = None;
    app.notice = None;
    app.browser = None;
    app.busy = true;
    app.busy_message = Some("Loading export locally...");
    app.operation_id = app.operation_id.wrapping_add(1);
    let operation_id = app.operation_id;

    Task::perform(
        async move {
            std::thread::Builder::new()
                .name("rm-export-read".into())
                .spawn(move || read_container(&path).map(|bytes| (path, bytes)))
                .map_err(|_| "The file loading task could not start.")?
                .join()
                .unwrap_or(Err("The file loading task failed."))
        },
        move |result| Message::ContainerLoaded {
            operation_id,
            result,
        },
    )
}

fn start_browse(
    app: &mut ExportViewer,
    mode: BrowserMode,
    directory: PathBuf,
    filename: String,
) -> Task<Message> {
    if app.busy {
        return Task::none();
    }

    app.browser_generation = app.browser_generation.wrapping_add(1);
    let generation = app.browser_generation;
    app.error = None;
    app.browser = Some(DirectoryBrowser {
        mode,
        directory: directory.clone(),
        filename,
        filter: String::new(),
        entries: Vec::new(),
        selected_entry: None,
        loading: true,
        error: None,
        generation,
        overwrite_pending: None,
        drives: if mode == BrowserMode::Save {
            logical_drives()
        } else {
            Vec::new()
        },
    });

    Task::perform(
        async move {
            std::thread::Builder::new()
                .name("rm-export-list-folder".into())
                .spawn(move || read_directory(&directory, mode))
                .map_err(|_| "The folder scan could not start.")?
                .join()
                .unwrap_or(Err("The folder scan failed."))
        },
        move |result| Message::DirectoryLoaded { generation, result },
    )
}

fn downloads_dir() -> PathBuf {
    dirs::download_dir()
        .filter(|path| path.is_absolute())
        .or_else(|| std::env::current_dir().ok())
        .unwrap_or_else(|| PathBuf::from("."))
}

fn read_directory(
    directory: &std::path::Path,
    mode: BrowserMode,
) -> Result<Vec<BrowserEntry>, &'static str> {
    let entries = std::fs::read_dir(directory).map_err(|_| "This folder could not be opened.")?;
    let mut result = Vec::new();
    for entry in entries {
        let Ok(entry) = entry else {
            continue;
        };
        let Ok(file_type) = entry.file_type() else {
            continue;
        };
        let is_directory = file_type.is_dir();
        let is_export = entry
            .path()
            .extension()
            .and_then(|extension| extension.to_str())
            .is_some_and(|extension| extension.eq_ignore_ascii_case("rmexport"));
        if is_directory || (mode == BrowserMode::Open && is_export) {
            result.push(BrowserEntry {
                name: entry.file_name().to_string_lossy().into_owned(),
                path: entry.path(),
                is_directory,
            });
        }
    }
    result.sort_by(|left, right| {
        right
            .is_directory
            .cmp(&left.is_directory)
            .then_with(|| left.name.to_lowercase().cmp(&right.name.to_lowercase()))
    });
    Ok(result)
}

fn filtered_entries(browser: &DirectoryBrowser) -> impl Iterator<Item = &BrowserEntry> {
    let filter = browser.filter.trim().to_lowercase();
    browser
        .entries
        .iter()
        .filter(move |entry| entry.name.to_lowercase().contains(&filter))
}

fn move_browser_selection(browser: &mut DirectoryBrowser, down: bool) {
    let count = filtered_entries(browser).count();
    if count == 0 {
        browser.selected_entry = None;
        return;
    }

    let Some(selected) = browser.selected_entry else {
        browser.selected_entry = Some(if down { 0 } else { count - 1 });
        return;
    };
    browser.selected_entry = Some(if down {
        (selected + 1) % count
    } else {
        (selected + count - 1) % count
    });
}

fn selected_browser_entry(browser: &DirectoryBrowser) -> Option<BrowserEntry> {
    filtered_entries(browser)
        .nth(browser.selected_entry?)
        .cloned()
}

fn start_save(app: &mut ExportViewer, path: PathBuf, overwrite: bool) -> Task<Message> {
    if app.busy {
        return Task::none();
    }
    let Some(export) = app.decrypted.as_ref().cloned() else {
        return Task::none();
    };

    app.error = None;
    app.busy = true;
    app.busy_message = Some("Saving decrypted file...");
    app.operation_id = app.operation_id.wrapping_add(1);
    let operation_id = app.operation_id;
    let format = app.output_format;
    Task::perform(
        async move {
            std::thread::Builder::new()
                .name("rm-export-save".into())
                .spawn(move || write_export_file(path, export, format, overwrite))
                .map_err(|_| "The save task could not start.")?
                .join()
                .unwrap_or(Err("The save task failed."))
        },
        move |result| Message::SaveFinished {
            operation_id,
            result,
        },
    )
}

fn output_path(
    directory: &std::path::Path,
    filename: &str,
    format: OutputFormat,
) -> Result<PathBuf, &'static str> {
    let filename = filename.trim();
    if filename.is_empty()
        || filename == "."
        || filename == ".."
        || filename
            .chars()
            .any(|character| character.is_control() || "<>:\"/\\|?*".contains(character))
    {
        return Err("Enter a valid file name without a folder path.");
    }
    let base = filename
        .strip_suffix(&format!(".{}", format.extension()))
        .unwrap_or(filename);
    if base.is_empty() || base.ends_with(['.', ' ']) {
        return Err("Enter a valid file name without a folder path.");
    }
    let reserved = base.split('.').next().unwrap_or(base).to_ascii_uppercase();
    if matches!(reserved.as_str(), "CON" | "PRN" | "AUX" | "NUL")
        || (reserved.len() == 4
            && (reserved.starts_with("COM") || reserved.starts_with("LPT"))
            && reserved.as_bytes()[3].is_ascii_digit())
    {
        return Err("Choose a different file name.");
    }
    Ok(directory.join(format!("{base}.{}", format.extension())))
}

fn write_export_file(
    path: PathBuf,
    export: Arc<DecryptedExport>,
    format: OutputFormat,
    overwrite: bool,
) -> Result<SaveResult, &'static str> {
    let bytes = encode_export(&export, format)?;
    write_export_bytes(path, &bytes, overwrite)
}

fn write_export_bytes(
    path: PathBuf,
    bytes: &[u8],
    overwrite: bool,
) -> Result<SaveResult, &'static str> {
    const SAVE_FAILED: &str = "The decrypted file could not be saved.";
    let parent = path.parent().ok_or(SAVE_FAILED)?;
    let mut file = tempfile::NamedTempFile::new_in(parent).map_err(|_| SAVE_FAILED)?;
    file.write_all(bytes).map_err(|_| SAVE_FAILED)?;
    file.as_file().sync_all().map_err(|_| SAVE_FAILED)?;
    let committed = if overwrite {
        file.persist(&path)
    } else {
        file.persist_noclobber(&path)
    };
    match committed {
        Ok(_) => Ok(SaveResult::Saved),
        Err(error) if !overwrite && error.error.kind() == std::io::ErrorKind::AlreadyExists => {
            Ok(SaveResult::AlreadyExists(path))
        }
        Err(_) => Err(SAVE_FAILED),
    }
}

fn encode_export(
    export: &DecryptedExport,
    format: OutputFormat,
) -> Result<Zeroizing<Vec<u8>>, &'static str> {
    let bytes = match format {
        OutputFormat::Json => {
            let rows: Vec<BTreeMap<&str, &str>> = export
                .rows
                .iter()
                .map(|row| {
                    row.iter()
                        .map(|(field, value)| (field.as_str(), value.as_str()))
                        .collect()
                })
                .collect();
            serde_json::to_vec_pretty(&rows)
                .map_err(|_| "The decrypted file could not be encoded.")?
        }
        OutputFormat::Csv => {
            let Some(headers) = export.rows.first() else {
                return Err("The decrypted export has no account rows.");
            };
            let headers: Vec<_> = headers.iter().map(|(field, _)| field.as_str()).collect();
            let mut lines = vec![headers.join(",")];
            for row in &export.rows {
                lines.push(
                    headers
                        .iter()
                        .map(|header| {
                            let value = row
                                .iter()
                                .find(|(field, _)| field == header)
                                .map_or("", |(_, value)| value.as_str());
                            csv_cell(value)
                        })
                        .collect::<Vec<_>>()
                        .join(","),
                );
            }
            lines.join("\r\n").into_bytes()
        }
    };
    Ok(Zeroizing::new(bytes))
}

fn csv_cell(value: &str) -> String {
    let dangerous = value.trim_start().starts_with(['=', '+', '-', '@'])
        || value.starts_with(['\t', '\r', '\n']);
    format!(
        "\"{}{}\"",
        if dangerous { "'" } else { "" },
        value.replace('"', "\"\"")
    )
}

fn update(app: &mut ExportViewer, message: Message) -> Task<Message> {
    match message {
        Message::OpenFile => {
            if app.busy || app.browser.is_some() {
                return Task::none();
            }
            return start_browse(app, BrowserMode::Open, downloads_dir(), String::new());
        }
        Message::CloseBrowser => {
            if !app.busy {
                app.browser = None;
                app.error = None;
            }
        }
        Message::NavigateUp => {
            if let Some(browser) = app.browser.as_ref() {
                if let Some(parent) = browser.directory.parent() {
                    return start_browse(
                        app,
                        browser.mode,
                        parent.to_path_buf(),
                        browser.filename.clone(),
                    );
                }
            }
        }
        Message::NavigateDownloads => {
            if let Some(browser) = app.browser.as_ref() {
                return start_browse(app, browser.mode, downloads_dir(), browser.filename.clone());
            }
        }
        Message::NavigateDrive(drive) => {
            if let Some(browser) = app.browser.as_ref().filter(|browser| {
                browser.mode == BrowserMode::Save
                    && !browser.loading
                    && browser.drives.contains(&drive)
            }) {
                return start_browse(app, browser.mode, drive.root(), browser.filename.clone());
            }
        }
        Message::RefreshDirectory => {
            if let Some(browser) = app.browser.as_ref() {
                return start_browse(
                    app,
                    browser.mode,
                    browser.directory.clone(),
                    browser.filename.clone(),
                );
            }
        }
        Message::SelectBrowserEntry(entry) => {
            let Some(browser) = app.browser.as_ref() else {
                return Task::none();
            };
            if browser.loading || app.busy {
                return Task::none();
            }
            if entry.is_directory {
                return start_browse(app, browser.mode, entry.path, browser.filename.clone());
            }
            if browser.mode == BrowserMode::Open {
                return start_read(app, entry.path);
            }
        }
        Message::BrowserSelectionUp => {
            if let Some(browser) = app
                .browser
                .as_mut()
                .filter(|browser| !browser.loading && !app.busy)
            {
                move_browser_selection(browser, false);
            }
        }
        Message::BrowserSelectionDown => {
            if let Some(browser) = app
                .browser
                .as_mut()
                .filter(|browser| !browser.loading && !app.busy)
            {
                move_browser_selection(browser, true);
            }
        }
        Message::ActivateBrowserSelection => {
            let entry = app
                .browser
                .as_ref()
                .filter(|browser| !browser.loading && !app.busy)
                .and_then(selected_browser_entry);
            if let Some(entry) = entry {
                return update(app, Message::SelectBrowserEntry(entry));
            }
        }
        Message::DirectoryLoaded { generation, result } => {
            if let Some(browser) = app
                .browser
                .as_mut()
                .filter(|browser| browser.generation == generation)
            {
                browser.loading = false;
                match result {
                    Ok(entries) => {
                        browser.selected_entry = (!entries.is_empty()).then_some(0);
                        browser.entries = entries;
                        browser.error = None;
                    }
                    Err(error) => browser.error = Some(error.into()),
                }
            }
        }
        Message::SaveFormatChanged(format) => {
            if !app.busy {
                app.output_format = format;
                if let Some(browser) = app.browser.as_mut() {
                    browser.overwrite_pending = None;
                }
            }
        }
        Message::SaveFilenameChanged(filename) => {
            if app.busy {
                return Task::none();
            }
            if let Some(browser) = app.browser.as_mut() {
                browser.filename = filename;
                browser.overwrite_pending = None;
            }
        }
        Message::BrowserFilterChanged(filter) => {
            if let Some(browser) = app.browser.as_mut() {
                browser.filter = filter;
                let has_matches = filtered_entries(browser).next().is_some();
                browser.selected_entry = has_matches.then_some(0);
            }
        }
        Message::SaveFile => {
            let Some(browser) = app.browser.as_ref() else {
                return Task::none();
            };
            if browser.mode != BrowserMode::Save || browser.loading || app.busy {
                return Task::none();
            }
            let path = match output_path(&browser.directory, &browser.filename, app.output_format) {
                Ok(path) => path,
                Err(error) => {
                    app.error = Some(error.into());
                    return Task::none();
                }
            };
            return start_save(app, path, false);
        }
        Message::ConfirmOverwrite => {
            if app.busy {
                return Task::none();
            }
            let Some(path) = app
                .browser
                .as_mut()
                .and_then(|browser| browser.overwrite_pending.take())
            else {
                return Task::none();
            };
            return start_save(app, path, true);
        }
        Message::CancelOverwrite => {
            if let Some(browser) = app.browser.as_mut() {
                browser.overwrite_pending = None;
            }
        }
        Message::SaveFinished {
            operation_id,
            result,
        } => {
            if operation_id != app.operation_id {
                return Task::none();
            }
            app.busy = false;
            app.busy_message = None;
            match result {
                Ok(SaveResult::Saved) => {
                    app.browser = None;
                    app.notice = Some(
                        "Decrypted file saved. Anyone with the file can read its contents.".into(),
                    );
                    app.error = None;
                }
                Ok(SaveResult::AlreadyExists(path)) => {
                    if let Some(browser) = app.browser.as_mut() {
                        browser.overwrite_pending = Some(path);
                    }
                }
                Err(error) => app.error = Some(error.into()),
            }
        }
        Message::FileDropped(path) => {
            app.drop_target_active = false;
            if app.busy {
                return Task::none();
            }
            let is_export = path
                .extension()
                .and_then(|extension| extension.to_str())
                .is_some_and(|extension| extension.eq_ignore_ascii_case("rmexport"));
            if !is_export {
                app.error = Some("Drop an RM .rmexport file to open it.".into());
                return Task::none();
            }
            app.browser = None;
            return start_read(app, path);
        }
        Message::FileHovered => app.drop_target_active = true,
        Message::FilesHoveredLeft => app.drop_target_active = false,
        Message::ContainerLoaded {
            operation_id,
            result,
        } => {
            if operation_id != app.operation_id {
                return Task::none();
            }
            app.busy = false;
            app.busy_message = None;
            match result {
                Ok((path, bytes)) => {
                    app.container = bytes;
                    app.source = Some(path);
                    app.error = None;
                    app.notice = None;
                }
                Err(error) => app.error = Some(error.into()),
            }
        }
        Message::PasswordChanged(mut password) => {
            app.password.zeroize();
            std::mem::swap(&mut app.password, &mut password);
            password.zeroize();
            app.error = None;
        }
        Message::Decrypt => {
            if app.busy || app.container.is_empty() || app.password.is_empty() {
                return Task::none();
            }
            app.error = None;
            app.notice = None;
            app.busy = true;
            app.busy_message = Some("Decrypting locally...");
            app.operation_id = app.operation_id.wrapping_add(1);
            let operation_id = app.operation_id;
            let password = Zeroizing::new(std::mem::take(&mut app.password));
            let container = app.container.clone();
            return Task::perform(
                async move {
                    std::thread::Builder::new()
                        .name("rm-export-decrypt".into())
                        .spawn(move || decrypt_export(container, password))
                        .map_err(|_| "The decryption task could not start.")?
                        .join()
                        .unwrap_or(Err("The decryption task failed."))
                },
                move |result| Message::DecryptionFinished {
                    operation_id,
                    result,
                },
            );
        }
        Message::DecryptionFinished {
            operation_id,
            result,
        } => {
            if operation_id != app.operation_id {
                return Task::none();
            }
            app.busy = false;
            app.busy_message = None;
            match result {
                Ok(export) => {
                    app.clear_plaintext();
                    app.container.zeroize();
                    app.revealed_cookies = vec![false; export.rows.len()];
                    app.decrypted = Some(export);
                    app.notice = Some(
                        "Export decrypted locally. Cookies stay hidden until revealed.".into(),
                    );
                }
                Err(error) => app.error = Some(error.into()),
            }
        }
        Message::ToggleCookie(index) => {
            if let Some(revealed) = app.revealed_cookies.get_mut(index) {
                *revealed = !*revealed;
            }
        }
        Message::SavePlaintext => {
            if app.decrypted.is_some() {
                let directory = app
                    .source
                    .as_ref()
                    .and_then(|source| source.parent())
                    .filter(|path| path.is_absolute())
                    .map(PathBuf::from)
                    .unwrap_or_else(downloads_dir);
                let filename = "roblox-accounts".to_string();
                return start_browse(app, BrowserMode::Save, directory, filename);
            }
        }
        Message::Clear => {
            app.operation_id = app.operation_id.wrapping_add(1);
            app.busy = false;
            app.busy_message = None;
            app.container.zeroize();
            app.source = None;
            app.password.zeroize();
            app.browser = None;
            app.clear_plaintext();
            app.error = None;
            app.notice = None;
        }
    }
    Task::none()
}

impl ExportViewer {
    fn clear_plaintext(&mut self) {
        self.decrypted = None;
        self.revealed_cookies.clear();
    }
}

impl Drop for ExportViewer {
    fn drop(&mut self) {
        self.password.zeroize();
        self.container.zeroize();
    }
}

fn read_container(path: &std::path::Path) -> Result<Vec<u8>, &'static str> {
    let file = std::fs::File::open(path).map_err(|_| "The selected file could not be read.")?;
    let size = file
        .metadata()
        .map_err(|_| "The selected file could not be read.")?
        .len();
    if size == 0 {
        return Err("The selected file is empty.");
    }
    if size > MAX_CONTAINER_BYTES as u64 {
        return Err("The selected file is too large to open.");
    }

    let mut bytes = Vec::with_capacity(size as usize);
    file.take(MAX_CONTAINER_BYTES as u64 + 1)
        .read_to_end(&mut bytes)
        .map_err(|_| "The selected file could not be read.")?;
    if bytes.is_empty() {
        return Err("The selected file is empty.");
    }
    if bytes.len() > MAX_CONTAINER_BYTES {
        return Err("The selected file is too large to open.");
    }
    Ok(bytes)
}

fn decrypt_export(
    container: Vec<u8>,
    password: Zeroizing<String>,
) -> Result<Arc<DecryptedExport>, &'static str> {
    let (format, bytes) = ram_core::crypto::export::open(&container, &password)
        .map_err(|_| "The export could not be decrypted. Check the password and file integrity.")?;
    let mut bytes = Zeroizing::new(bytes);
    let rows =
        parse_rows(format, &bytes).map_err(|_| "The decrypted export could not be displayed.")?;
    Ok(Arc::new(DecryptedExport {
        conversion_notice: conversion_notice(format, &bytes),
        bytes: std::mem::take(&mut *bytes),
        rows,
    }))
}

fn view(app: &ExportViewer) -> Element<'_, Message> {
    if let Some(browser) = app.browser.as_ref() {
        return view_browser(app, browser);
    }

    let mut content = column![
        text(format!("RM Export Viewer {}", env!("CARGO_PKG_VERSION"))).size(26),
        text("Open a password-protected account export and inspect it on this device.").size(14),
        text("Export files can contain Roblox cookies. Keep them private.").size(13),
        row![
            button("Browse Downloads (Ctrl+O)")
                .on_press_maybe((!app.busy).then_some(Message::OpenFile)),
            text(
                app.source
                    .as_ref()
                    .map_or("No file selected".to_string(), |path| path
                        .file_name()
                        .unwrap_or_default()
                        .to_string_lossy()
                        .to_string())
            )
            .size(13),
        ]
        .spacing(12)
        .align_y(Alignment::Center),
        text(if app.drop_target_active {
            "Release to open this .rmexport file"
        } else {
            "Or drag and drop an .rmexport file here"
        })
        .size(13),
    ]
    .spacing(12)
    .width(Length::Fill);

    if app.busy && app.container.is_empty() {
        content = content.push(text(app.busy_message.unwrap_or("Working locally...")).size(13));
    }

    if !app.container.is_empty() && app.decrypted.is_none() {
        content = content.push(text("Export password").size(14));
        content = content.push(
            text_input("Enter the password used for this export", &app.password)
                .secure(true)
                .on_input_maybe((!app.busy).then_some(Message::PasswordChanged))
                .on_submit_maybe(
                    (!app.busy && !app.password.is_empty()).then_some(Message::Decrypt),
                ),
        );
        if app.busy {
            content = content.push(text(app.busy_message.unwrap_or("Working locally...")).size(13));
        }
        content =
            content.push(button("Decrypt export").on_press_maybe(
                (!app.busy && !app.password.is_empty()).then_some(Message::Decrypt),
            ));
    }

    if let Some(error) = &app.error {
        content = content.push(text(error).size(13));
    }
    if let Some(notice) = &app.notice {
        content = content.push(text(notice).size(13));
    }

    if let Some(export) = &app.decrypted {
        if let Some(notice) = export.conversion_notice {
            content = content.push(text(notice).size(13));
        }
        content = content.push(
            row![
                text("Save format").size(14),
                pick_list(
                    [OutputFormat::Json, OutputFormat::Csv],
                    Some(app.output_format),
                    Message::SaveFormatChanged,
                ),
            ]
            .spacing(10)
            .align_y(Alignment::Center),
        );
        content = content.push(
            row![
                text(format!(
                    "{} account{}",
                    export.rows.len(),
                    if export.rows.len() == 1 { "" } else { "s" }
                ))
                .size(16),
                Space::new().width(Length::Fill),
                button("Save decrypted file")
                    .on_press_maybe((!app.busy).then_some(Message::SavePlaintext)),
                button("Close export").on_press_maybe((!app.busy).then_some(Message::Clear)),
            ]
            .spacing(10)
            .align_y(Alignment::Center),
        );

        let mut rows = column![].spacing(12).width(Length::Fill);
        for (index, fields) in export.rows.iter().enumerate() {
            let mut account = column![text(format!("Account {}", index + 1)).size(16)]
                .spacing(8)
                .width(Length::Fill);
            for (field, value) in fields {
                if field == "cookie" {
                    let revealed = app.revealed_cookies.get(index).copied().unwrap_or(false);
                    account = account.push(
                        row![
                            text("Cookie").size(13),
                            Space::new().width(Length::Fill),
                            button(if revealed {
                                "Hide cookie"
                            } else {
                                "Reveal cookie"
                            })
                            .on_press(Message::ToggleCookie(index)),
                        ]
                        .align_y(Alignment::Center),
                    );
                    account = account.push(
                        text(if revealed {
                            value.as_str()
                        } else {
                            "Hidden. Select Reveal cookie to show it."
                        })
                        .size(13),
                    );
                } else {
                    account = account.push(
                        row![
                            text(field_label(field))
                                .size(13)
                                .width(Length::Fixed(150.0)),
                            text(value).size(13),
                        ]
                        .spacing(12),
                    );
                }
            }
            rows = rows.push(
                container(account)
                    .padding(14)
                    .width(Length::Fill)
                    .style(container::rounded_box),
            );
        }
        content = content.push(scrollable(rows).height(Length::Fill));
    } else {
        content = content.push(Space::new().height(Length::Fill));
    }

    container(content)
        .padding(24)
        .width(Length::Fill)
        .height(Length::Fill)
        .into()
}

fn view_browser<'a>(app: &'a ExportViewer, browser: &'a DirectoryBrowser) -> Element<'a, Message> {
    let title = match browser.mode {
        BrowserMode::Open => "Open an RM export",
        BrowserMode::Save => "Save decrypted export",
    };
    let mut content = column![
        text(title).size(22),
        text(browser.directory.to_string_lossy().to_string()).size(12),
        row![
            button("Up one folder").on_press_maybe(
                (!app.busy && !browser.loading && browser.directory.parent().is_some())
                    .then_some(Message::NavigateUp),
            ),
            button("Downloads").on_press_maybe(
                (!app.busy && !browser.loading).then_some(Message::NavigateDownloads)
            ),
            button("Refresh").on_press_maybe(
                (!app.busy && !browser.loading).then_some(Message::RefreshDirectory)
            ),
            Space::new().width(Length::Fill),
            button("Cancel").on_press_maybe((!app.busy).then_some(Message::CloseBrowser)),
        ]
        .spacing(8)
        .align_y(Alignment::Center),
    ]
    .spacing(12)
    .width(Length::Fill);

    content = content.push(
        text_input("Filter this folder", &browser.filter)
            .on_input(Message::BrowserFilterChanged)
            .on_submit(Message::ActivateBrowserSelection),
    );
    content = content.push(
        text("Use the Up and Down arrow keys to select an entry, then press Enter or Space.")
            .size(13),
    );

    if browser.mode == BrowserMode::Save {
        content = content.push(
            pick_list(
                if app.busy || browser.loading {
                    &[]
                } else {
                    browser.drives.as_slice()
                },
                None::<Drive>,
                Message::NavigateDrive,
            )
            .placeholder("Choose a drive"),
        );
        if let Some(notice) = app
            .decrypted
            .as_ref()
            .and_then(|export| export.conversion_notice)
        {
            content = content.push(text(notice).size(13));
        }
        content = content.push(text("Choose JSON or CSV and enter a file name.").size(13));
        content = content.push(
            row![
                text_input("File name", &browser.filename)
                    .on_input_maybe((!app.busy).then_some(Message::SaveFilenameChanged)),
                text(format!(".{}", app.output_format.extension())).size(13),
                pick_list(
                    [OutputFormat::Json, OutputFormat::Csv],
                    Some(app.output_format),
                    Message::SaveFormatChanged,
                ),
            ]
            .spacing(10)
            .align_y(Alignment::Center),
        );
        if let Some(path) = &browser.overwrite_pending {
            let name = path
                .file_name()
                .unwrap_or_default()
                .to_string_lossy()
                .to_string();
            content = content.push(
                row![
                    text(format!("{name} already exists. Replace it?")).size(13),
                    Space::new().width(Length::Fill),
                    button("Replace file")
                        .on_press_maybe((!app.busy).then_some(Message::ConfirmOverwrite)),
                    button("Keep existing")
                        .on_press_maybe((!app.busy).then_some(Message::CancelOverwrite)),
                ]
                .spacing(8)
                .align_y(Alignment::Center),
            );
        } else {
            content = content.push(
                button("Save decrypted file")
                    .on_press_maybe((!app.busy && !browser.loading).then_some(Message::SaveFile)),
            );
        }
    }

    if browser.loading {
        content = content.push(text("Loading this folder locally...").size(13));
    } else if filtered_entries(browser).next().is_none() {
        content = content.push(
            text(match browser.mode {
                BrowserMode::Open => "No matching .rmexport files or folders were found here.",
                BrowserMode::Save => "No matching folders were found. You can save in this folder.",
            })
            .size(13),
        );
    } else {
        let mut entries = column![].spacing(6).width(Length::Fill);
        for (index, entry) in filtered_entries(browser).enumerate() {
            let kind = if entry.is_directory {
                "Folder"
            } else {
                "Encrypted RM export"
            };
            entries = entries.push(
                button(
                    row![
                        text(format!(
                            "{}{}",
                            if browser.selected_entry == Some(index) {
                                "> "
                            } else {
                                "  "
                            },
                            entry.name
                        )),
                        Space::new().width(Length::Fill),
                        text(kind).size(12),
                    ]
                    .align_y(Alignment::Center),
                )
                .width(Length::Fill)
                .on_press_maybe(
                    (!app.busy && !browser.loading)
                        .then_some(Message::SelectBrowserEntry(entry.clone())),
                ),
            );
        }
        content = content.push(scrollable(entries).height(Length::Fill));
    }

    if app.busy {
        content = content.push(text(app.busy_message.unwrap_or("Working locally...")).size(13));
    }
    if let Some(error) = &browser.error {
        content = content.push(text(error).size(13));
    }
    if let Some(error) = &app.error {
        content = content.push(text(error).size(13));
    }

    container(content)
        .padding(24)
        .width(Length::Fill)
        .height(Length::Fill)
        .into()
}

fn conversion_notice(format: ExportFormat, bytes: &[u8]) -> Option<&'static str> {
    match format {
        ExportFormat::Csv => Some(
            "CSV exports may include apostrophes added for spreadsheet safety. The viewer keeps them when saving as JSON.",
        ),
        ExportFormat::Txt if !bytes.starts_with(TXT_V2_HEADER.as_bytes()) => Some(
            "Older TXT exports cannot distinguish literal backslash sequences from line breaks. The viewer leaves those sequences as written.",
        ),
        _ => None,
    }
}

fn unescape_txt(value: &str) -> Result<String, ()> {
    let mut result = String::with_capacity(value.len());
    let mut characters = value.chars();
    while let Some(character) = characters.next() {
        result.push(match character {
            '\\' => match characters.next() {
                Some('\\') => '\\',
                Some('r') => '\r',
                Some('n') => '\n',
                _ => return Err(()),
            },
            other => other,
        });
    }
    Ok(result)
}

fn parse_rows(format: ExportFormat, bytes: &[u8]) -> Result<Vec<ExportRow>, ()> {
    match format {
        ExportFormat::Json => {
            let values: Vec<BTreeMap<String, serde_json::Value>> =
                serde_json::from_slice(bytes).map_err(|_| ())?;
            Ok(values
                .into_iter()
                .map(|row| {
                    row.into_iter()
                        .map(|(key, value)| {
                            let value = match value {
                                serde_json::Value::String(value) => value,
                                other => other.to_string(),
                            };
                            (key, value)
                        })
                        .collect()
                })
                .collect())
        }
        ExportFormat::Csv => {
            let mut reader = csv::ReaderBuilder::new().from_reader(bytes);
            let headers = reader.headers().map_err(|_| ())?.clone();
            let mut rows = Vec::new();
            for record in reader.records() {
                let record = record.map_err(|_| ())?;
                rows.push(
                    headers
                        .iter()
                        .zip(record.into_iter())
                        .map(|(header, value)| (header.to_string(), value.to_string()))
                        .collect(),
                );
            }
            Ok(rows)
        }
        ExportFormat::Txt => {
            let text = std::str::from_utf8(bytes).map_err(|_| ())?;
            let versioned = text.strip_prefix(TXT_V2_HEADER);
            let rows = versioned
                .unwrap_or(text)
                .split("\n\n")
                .filter(|block| !block.trim().is_empty())
                .map(|block| {
                    block
                        .lines()
                        .map(|line| {
                            let (key, value) = line.split_once(": ").ok_or(())?;
                            Ok((
                                key.to_string(),
                                if versioned.is_some() {
                                    unescape_txt(value)?
                                } else {
                                    value.to_owned()
                                },
                            ))
                        })
                        .collect()
                })
                .collect::<Result<Vec<ExportRow>, ()>>()?;
            Ok(rows)
        }
    }
}

fn field_label(field: &str) -> String {
    field
        .split('_')
        .map(|part| {
            let mut chars = part.chars();
            chars.next().map_or_else(String::new, |first| {
                first.to_uppercase().chain(chars).collect()
            })
        })
        .collect::<Vec<_>>()
        .join(" ")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn shortcuts_respect_event_status_and_active_operations() {
        let key = keyboard::Key::Character("o".into());
        let event = iced::Event::Keyboard(keyboard::Event::KeyPressed {
            key: key.clone(),
            modified_key: key,
            physical_key: keyboard::key::Physical::Code(keyboard::key::Code::KeyO),
            location: keyboard::Location::Standard,
            modifiers: keyboard::Modifiers::CTRL,
            text: None,
            repeat: false,
        });
        let window = window::Id::unique();
        assert!(handle_platform_event(event.clone(), event::Status::Captured, window).is_none());
        let open = handle_platform_event(event, event::Status::Ignored, window).unwrap();
        let mut app = ExportViewer::default();
        app.busy = true;
        let _ = update(&mut app, open.clone());
        assert!(app.browser.is_none());
        app.busy = false;
        let _ = update(&mut app, open);
        assert_eq!(app.browser.as_ref().unwrap().mode, BrowserMode::Open);
    }

    #[test]
    fn browser_keyboard_navigation_activates_the_selected_entry() {
        let folder = tempfile::tempdir().unwrap();
        let first = folder.path().join("first");
        let second = folder.path().join("second");
        std::fs::create_dir(&first).unwrap();
        std::fs::create_dir(&second).unwrap();

        assert!(matches!(
            browser_keyboard_message(&keyboard::Key::Named(keyboard::key::Named::ArrowDown)),
            Some(Message::BrowserSelectionDown)
        ));
        for key in [keyboard::key::Named::Enter, keyboard::key::Named::Space] {
            assert!(matches!(
                browser_keyboard_message(&keyboard::Key::Named(key)),
                Some(Message::ActivateBrowserSelection)
            ));
        }

        let mut app = ExportViewer::default();
        app.browser = Some(DirectoryBrowser {
            mode: BrowserMode::Open,
            directory: folder.path().to_path_buf(),
            filename: String::new(),
            filter: String::new(),
            entries: vec![
                BrowserEntry {
                    name: "first".into(),
                    path: first.clone(),
                    is_directory: true,
                },
                BrowserEntry {
                    name: "second".into(),
                    path: second,
                    is_directory: true,
                },
            ],
            selected_entry: Some(0),
            loading: false,
            error: None,
            generation: 0,
            overwrite_pending: None,
            drives: Vec::new(),
        });

        let _ = update(&mut app, Message::BrowserSelectionDown);
        assert_eq!(app.browser.as_ref().unwrap().selected_entry, Some(1));
        let _ = update(&mut app, Message::BrowserSelectionUp);
        assert_eq!(app.browser.as_ref().unwrap().selected_entry, Some(0));
        let _ = update(&mut app, Message::ActivateBrowserSelection);
        assert_eq!(app.browser.as_ref().unwrap().directory, first);
    }

    #[test]
    fn in_flight_save_keeps_the_filename_used_by_the_overwrite_prompt() {
        let folder = tempfile::tempdir().unwrap();
        let mut app = ExportViewer::default();
        let _ = start_browse(
            &mut app,
            BrowserMode::Save,
            folder.path().into(),
            "original".into(),
        );
        app.busy = true;
        let _ = update(&mut app, Message::SaveFilenameChanged("other".into()));
        let original = folder.path().join("original.json");
        let _ = update(
            &mut app,
            Message::SaveFinished {
                operation_id: 0,
                result: Ok(SaveResult::AlreadyExists(original.clone())),
            },
        );
        let browser = app.browser.as_ref().unwrap();
        assert_eq!(browser.filename, "original");
        assert_eq!(browser.overwrite_pending, Some(original));
    }

    #[test]
    fn selecting_another_drive_keeps_the_filename_and_clears_stale_confirmation() {
        let mut app = ExportViewer::default();
        let _ = start_browse(
            &mut app,
            BrowserMode::Save,
            PathBuf::from(r"C:\"),
            "accounts".into(),
        );
        let browser = app.browser.as_mut().unwrap();
        browser.loading = false;
        browser.drives = vec![Drive('C'), Drive('D')];
        browser.overwrite_pending = Some(PathBuf::from(r"C:\accounts.json"));

        let _ = update(&mut app, Message::NavigateDrive(Drive('D')));
        let browser = app.browser.as_ref().unwrap();
        assert_eq!(browser.directory, PathBuf::from(r"D:\"));
        assert_eq!(browser.filename, "accounts");
        assert!(browser.overwrite_pending.is_none());
    }

    #[test]
    fn writes_replace_only_after_confirmation_and_remove_failed_staging_files() {
        let folder = tempfile::tempdir().unwrap();
        let path = folder.path().join("output.json");
        assert!(matches!(
            write_export_bytes(path.clone(), b"original", false),
            Ok(SaveResult::Saved)
        ));
        assert!(
            matches!(write_export_bytes(path.clone(), b"new", false), Ok(SaveResult::AlreadyExists(p)) if p == path)
        );
        assert_eq!(std::fs::read(&path).unwrap(), b"original");

        // On Windows an open handle without delete sharing prevents replacement.
        use std::os::windows::fs::OpenOptionsExt;
        let guard = std::fs::OpenOptions::new()
            .read(true)
            .share_mode(1)
            .open(&path)
            .unwrap();
        assert!(write_export_bytes(path.clone(), b"new", true).is_err());
        assert_eq!(std::fs::read(&path).unwrap(), b"original");
        assert_eq!(folder.path().read_dir().unwrap().count(), 1);
        drop(guard);

        assert!(matches!(
            write_export_bytes(path.clone(), b"new", true),
            Ok(SaveResult::Saved)
        ));
        assert_eq!(std::fs::read(path).unwrap(), b"new");
        assert_eq!(folder.path().read_dir().unwrap().count(), 1);
    }

    #[test]
    fn txt_distinguishes_literal_backslashes_from_line_breaks() {
        let legacy = br"alias: team\north";
        assert_eq!(
            parse_rows(ExportFormat::Txt, legacy).unwrap()[0][0].1,
            r"team\north"
        );
        assert!(conversion_notice(ExportFormat::Txt, legacy).is_some());
        let modern = format!("{TXT_V2_HEADER}{}", r"alias: team\\north\r\nsecond\\");
        assert_eq!(
            parse_rows(ExportFormat::Txt, modern.as_bytes()).unwrap()[0][0].1,
            "team\\north\r\nsecond\\"
        );
        assert!(conversion_notice(ExportFormat::Txt, modern.as_bytes()).is_none());
    }

    #[test]
    fn csv_conversion_preserves_ambiguous_apostrophes_and_csv_protection() {
        let bytes = b"alias\r\n\"'+Builder\"";
        let export = DecryptedExport {
            bytes: bytes.to_vec(),
            rows: parse_rows(ExportFormat::Csv, bytes).unwrap(),
            conversion_notice: conversion_notice(ExportFormat::Csv, bytes),
        };
        assert!(export.conversion_notice.is_some());
        let json = encode_export(&export, OutputFormat::Json).unwrap();
        let values: serde_json::Value = serde_json::from_slice(&json).unwrap();
        assert_eq!(values[0]["alias"], "'+Builder");
        assert_eq!(csv_cell("+Builder"), "\"'+Builder\"");
    }
}
