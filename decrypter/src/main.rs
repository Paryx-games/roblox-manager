#[cfg(not(target_os = "windows"))]
compile_error!("RM Export Viewer supports Windows only.");

use iced::widget::{
    button, column, container, pick_list, row, scrollable, text, text_input, Space,
};
use iced::{application, event, window, Alignment, Color, Element, Length, Size, Task, Theme};
use ram_core::account_export::ExportFormat;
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
    loading: bool,
    error: Option<String>,
    generation: u64,
    overwrite_pending: Option<PathBuf>,
}

#[derive(Clone)]
enum SaveResult {
    Saved,
    AlreadyExists(PathBuf),
}

struct DecryptedExport {
    bytes: Vec<u8>,
    rows: Vec<ExportRow>,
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
    RefreshDirectory,
    SelectBrowserEntry(BrowserEntry),
    DirectoryLoaded {
        generation: u64,
        result: Result<Vec<BrowserEntry>, &'static str>,
    },
    SaveFormatChanged(OutputFormat),
    SaveFilenameChanged(String),
    BrowserFilterChanged(String),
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
        iced::Event::Window(window::Event::FileHovered(_)) => Some(Message::FileHovered),
        iced::Event::Window(window::Event::FilesHoveredLeft) => Some(Message::FilesHoveredLeft),
        iced::Event::Window(window::Event::FileDropped(path)) => Some(Message::FileDropped(path)),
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
        loading: true,
        error: None,
        generation,
        overwrite_pending: None,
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
    let mut file = if overwrite {
        std::fs::OpenOptions::new()
            .write(true)
            .truncate(true)
            .open(&path)
            .map_err(|_| "The decrypted file could not be saved.")?
    } else {
        match std::fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&path)
        {
            Ok(file) => file,
            Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists => {
                return Ok(SaveResult::AlreadyExists(path));
            }
            Err(_) => return Err("The decrypted file could not be saved."),
        }
    };

    if file.write_all(&bytes).is_err() {
        drop(file);
        if !overwrite {
            let _ = std::fs::remove_file(&path);
        }
        return Err("The decrypted file could not be saved.");
    }
    Ok(SaveResult::Saved)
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
        Message::DirectoryLoaded { generation, result } => {
            if let Some(browser) = app
                .browser
                .as_mut()
                .filter(|browser| browser.generation == generation)
            {
                browser.loading = false;
                match result {
                    Ok(entries) => {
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
            if let Some(browser) = app.browser.as_mut() {
                browser.filename = filename;
                browser.overwrite_pending = None;
            }
        }
        Message::BrowserFilterChanged(filter) => {
            if let Some(browser) = app.browser.as_mut() {
                browser.filter = filter;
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
            button("Browse Downloads").on_press_maybe((!app.busy).then_some(Message::OpenFile)),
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
        text_input("Filter this folder", &browser.filter).on_input(Message::BrowserFilterChanged),
    );

    if browser.mode == BrowserMode::Save {
        content = content.push(text("Choose JSON or CSV and enter a file name.").size(13));
        content = content.push(
            row![
                text_input("File name", &browser.filename).on_input(Message::SaveFilenameChanged),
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
    } else if browser.entries.iter().all(|entry| {
        !entry
            .name
            .to_lowercase()
            .contains(&browser.filter.trim().to_lowercase())
    }) {
        content = content.push(
            text(match browser.mode {
                BrowserMode::Open => "No matching .rmexport files or folders were found here.",
                BrowserMode::Save => "No matching folders were found. You can save in this folder.",
            })
            .size(13),
        );
    } else {
        let mut entries = column![].spacing(6).width(Length::Fill);
        let filter = browser.filter.trim().to_lowercase();
        for entry in browser
            .entries
            .iter()
            .filter(|entry| entry.name.to_lowercase().contains(&filter))
        {
            let kind = if entry.is_directory {
                "Folder"
            } else {
                "Encrypted RM export"
            };
            entries = entries.push(
                button(
                    row![
                        text(&entry.name),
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
            let rows = text
                .split("\n\n")
                .filter(|block| !block.trim().is_empty())
                .map(|block| {
                    block
                        .lines()
                        .map(|line| {
                            let (key, value) = line.split_once(": ").ok_or(())?;
                            Ok((
                                key.to_string(),
                                value.replace("\\r", "\r").replace("\\n", "\n"),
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
