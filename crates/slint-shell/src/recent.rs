//! 最近打开的文件:一行一个路径,最新在前。清空只删记录,不碰文件。
use crate::AppWindow;
use slint::{Color, ModelRc, SharedString, VecModel};
use std::path::{Path, PathBuf};

const MAX: usize = 10;

fn store() -> Option<PathBuf> {
    let base = std::env::var_os("XDG_CONFIG_HOME")
        .or_else(|| std::env::var_os("APPDATA"))
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".config")))?;
    Some(base.join("roe-office").join("recent.txt"))
}

fn load() -> Vec<String> {
    let text = store().and_then(|p| std::fs::read_to_string(p).ok()).unwrap_or_default();
    text.lines().filter(|l| !l.is_empty()).take(MAX).map(String::from).collect()
}

fn save(list: &[String]) {
    let Some(file) = store() else { return };
    if let Some(dir) = file.parent() {
        let _ = std::fs::create_dir_all(dir);
    }
    if let Err(e) = std::fs::write(&file, list.join("\n")) {
        eprintln!("[recent] 写入失败: {e}");
    }
}

pub fn add(path: &Path) {
    let item = path.to_string_lossy().into_owned();
    let mut list = load();
    list.retain(|x| *x != item);
    list.insert(0, item);
    list.truncate(MAX);
    save(&list);
}

pub fn remove(path: &Path) {
    let item = path.to_string_lossy();
    let mut list = load();
    list.retain(|x| x.as_str() != item);
    save(&list);
}

pub fn clear() {
    save(&[]);
}

pub fn get(index: usize) -> Option<PathBuf> {
    load().get(index).map(PathBuf::from)
}

fn color(path: &Path) -> Color {
    let ext = path.extension().and_then(|e| e.to_str()).unwrap_or("").to_ascii_lowercase();
    let (r, g, b) = match ext.as_str() {
        "pdf" => (0xa6, 0x2c, 0x2b),
        "xlsx" | "ods" | "csv" | "sai" => (0x21, 0x73, 0x46),
        "pptx" | "odp" | "pai" => (0xc4, 0x3e, 0x1b),
        _ => (0x2b, 0x57, 0x9a),
    };
    Color::from_rgb_u8(r, g, b)
}

fn model<T: Clone + 'static>(items: Vec<T>) -> ModelRc<T> {
    ModelRc::new(VecModel::from(items))
}

pub fn refresh(app: &AppWindow) {
    let list: Vec<PathBuf> = load().into_iter().map(PathBuf::from).collect();
    let text = |s: Option<&std::ffi::OsStr>| SharedString::from(s.unwrap_or_default().to_string_lossy().as_ref());
    app.set_recent_names(model(list.iter().map(|p| text(p.file_name())).collect()));
    app.set_recent_dirs(model(list.iter().map(|p| text(p.parent().map(|d| d.as_os_str()))).collect()));
    app.set_recent_colors(model(list.iter().map(|p| color(p)).collect()));
}
