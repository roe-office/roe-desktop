//! PDF 查看模式:持有当前文档的渲染线程,排版页面并按可见范围请求渲染。
use crate::{ui_lang, AppWindow, PdfSlot};
use crate::ui_lang::StatusExt;
use roe_pdf::{Event, OpenError, PageImage, PageSize, RenderKind, Viewer};
use slint::{ComponentHandle, Image, Model, ModelRc, Rgba8Pixel, SharedPixelBuffer, VecModel};
use std::cell::{Cell, RefCell};
use std::collections::{HashMap, HashSet};
use std::rc::Rc;

/// 缩略图框内可用尺寸(逻辑像素),与 PdfView.slint 一致。
const THUMB_W: f32 = 126.0;
const THUMB_H: f32 = 158.0;
/// 100% 缩放时每 pt 的逻辑像素数。
const PX_PER_PT: f32 = 96.0 / 72.0;
/// 页间距(pt)。
const GAP: f32 = 12.0;
/// 缩略图行高与上边距(逻辑像素),与 PdfView.slint 一致。
const THUMB_ROW: f32 = 188.0;
const THUMB_PAD: f32 = 8.0;
/// 可见范围外多渲染的张数,以及超出多少张后释放。
const THUMB_AHEAD: usize = 2;
const THUMB_KEEP: usize = 20;

struct Row {
    first: usize,
    y: f32,
    h: f32,
}

#[derive(Default)]
struct Pages {
    slots: Rc<VecModel<PdfSlot>>,
    rows: Vec<Row>,
    /// (连续, 双页, 非连续时当前行首页)
    layout: Option<(bool, bool, usize)>,
    images: HashMap<usize, Image>,
    /// 已按当前比例渲染(或确认失败)的页。
    fresh: HashSet<usize>,
    pending: HashSet<usize>,
    wanted: Vec<usize>,
    scale: f32,
    generation: u64,
    valid_from: u64,
}

struct Session {
    id: u64,
    viewer: Viewer,
    sizes: Vec<PageSize>,
    thumbs: Rc<VecModel<Image>>,
    thumb_loaded: HashSet<usize>,
    thumb_pending: HashSet<usize>,
    thumb_generation: u64,
    pages: Pages,
    /// 仅打开成功前保留,供输入密码后重试。
    bytes: Vec<u8>,
    tried: bool,
}

impl Pages {
    fn set_image(&self, page: usize, image: Image) {
        let Some(first) = self.slots.row_data(0).map(|s| s.page as usize) else { return };
        let Some(i) = page.checked_sub(first) else { return };
        if let Some(mut slot) = self.slots.row_data(i) {
            slot.image = image;
            self.slots.set_row_data(i, slot);
        }
    }

    fn build(&mut self, app: &AppWindow, sizes: &[PageSize], continuous: bool, step: usize, page: usize) {
        let range = if continuous {
            0..sizes.len()
        } else {
            let start = page / step * step;
            start..(start + step).min(sizes.len())
        };
        let list: Vec<usize> = range.collect();
        let row_width = |row: &[usize]| {
            row.iter().map(|&p| sizes[p].width_pt).sum::<f32>() + GAP * (row.len() - 1) as f32
        };
        let width = list.chunks(step).map(row_width).fold(0.0, f32::max);
        let mut slots = Vec::with_capacity(list.len());
        let mut y = 0.0;
        self.rows.clear();
        for row in list.chunks(step) {
            let h = row.iter().map(|&p| sizes[p].height_pt).fold(0.0, f32::max);
            let mut x = (width - row_width(row)) / 2.0;
            for &p in row {
                slots.push(PdfSlot {
                    page: p as i32,
                    x,
                    y,
                    w: sizes[p].width_pt,
                    h: sizes[p].height_pt,
                    image: self.images.get(&p).cloned().unwrap_or_default(),
                });
                x += sizes[p].width_pt + GAP;
            }
            self.rows.push(Row { first: row[0], y, h });
            y += h + GAP;
        }
        app.set_pdf_content_w(width);
        app.set_pdf_content_h((y - GAP).max(0.0));
        self.slots.set_vec(slots);
    }
}

impl Session {
    /// 只渲染缩略图栏可见范围附近的页,远离的释放。
    fn update_thumbs(&mut self, app: &AppWindow) {
        let count = self.sizes.len();
        let height = app.get_pdf_thumb_height();
        if height <= 0.0 {
            return;
        }
        let top = (app.get_pdf_thumb_top() - THUMB_PAD).max(0.0);
        let first = ((top / THUMB_ROW) as usize).min(count);
        let last = (((top + height) / THUMB_ROW).ceil() as usize).min(count);

        let keep = first.saturating_sub(THUMB_KEEP)..last + THUMB_KEEP;
        let gone: Vec<usize> = self.thumb_loaded.iter().filter(|p| !keep.contains(p)).copied().collect();
        for p in gone {
            self.thumb_loaded.remove(&p);
            self.thumbs.set_row_data(p, Image::default());
        }

        let missing: Vec<usize> = (first.saturating_sub(THUMB_AHEAD)..(last + THUMB_AHEAD).min(count))
            .filter(|p| !self.thumb_loaded.contains(p))
            .collect();
        if missing.iter().all(|p| self.thumb_pending.contains(p)) {
            return;
        }
        self.thumb_generation += 1;
        let factor = app.window().scale_factor();
        for &p in &missing {
            let size = self.sizes[p];
            let fit = (THUMB_W / size.width_pt).min(THUMB_H / size.height_pt);
            self.viewer.request(RenderKind::Thumbnail, p, fit * factor, self.thumb_generation);
        }
        self.thumb_pending = missing.into_iter().collect();
    }

    fn update(&mut self, app: &AppWindow) {
        let count = self.sizes.len();
        if count == 0 {
            return;
        }
        self.update_thumbs(app);
        let continuous = app.get_pdf_continuous();
        let step = if app.get_pdf_two_page() { 2 } else { 1 };
        let mut page = (app.get_pdf_page().max(1) as usize).min(count) - 1;
        let key = (continuous, step == 2, if continuous { 0 } else { page / step * step });
        let pages = &mut self.pages;
        let rebuilt = pages.layout != Some(key);
        if rebuilt {
            pages.build(app, &self.sizes, continuous, step, page);
            pages.layout = Some(key);
            app.set_pdf_message("".into());
        }

        let top = app.get_pdf_view_top();
        let height = app.get_pdf_view_height();
        // 连续滚动时由滚动位置决定当前页;当前行仍完整可见则保持不变
        if continuous && !rebuilt {
            let now = page / step;
            let row = &pages.rows[now];
            let visible = row.y >= top - 1.0 && row.y + row.h <= top + height + 1.0;
            if !visible {
                let probe = top + height / 3.0;
                let i = pages.rows.partition_point(|r| r.y + r.h < probe).min(pages.rows.len() - 1);
                if i != now {
                    page = pages.rows[i].first;
                    app.set_pdf_page(page as i32 + 1);
                }
            }
        }

        // 需要渲染的页:当前页、可见行、前后各一行
        let (from, to) = if continuous {
            let first = pages.rows.partition_point(|r| r.y + r.h < top);
            let last = pages.rows.partition_point(|r| r.y <= top + height);
            (first.saturating_sub(1), (last + 1).min(pages.rows.len()))
        } else {
            (0, pages.rows.len())
        };
        let mut wanted = vec![page];
        for row in &pages.rows[from.min(to)..to] {
            for p in row.first..(row.first + step).min(count) {
                if p != page {
                    wanted.push(p);
                }
            }
        }

        let scale = app.get_pdf_zoom() * PX_PER_PT * app.window().scale_factor();
        if scale != pages.scale {
            pages.scale = scale;
            pages.fresh.clear();
            pages.pending.clear();
            pages.valid_from = pages.generation + 1;
        }

        let gone: Vec<usize> = pages.images.keys().filter(|p| !wanted.contains(p)).copied().collect();
        for p in gone {
            pages.images.remove(&p);
            pages.set_image(p, Image::default());
        }
        pages.fresh.retain(|p| wanted.contains(p));

        let missing: Vec<usize> = wanted.iter().filter(|p| !pages.fresh.contains(p)).copied().collect();
        pages.wanted = wanted;
        if missing.iter().all(|p| pages.pending.contains(p)) {
            return;
        }
        pages.generation += 1;
        for &p in &missing {
            self.viewer.request(RenderKind::Page, p, scale, pages.generation);
        }
        pages.pending = missing.into_iter().collect();
    }
}

thread_local! {
    static SESSION: RefCell<Option<Session>> = RefCell::new(None);
    static NEXT_ID: Cell<u64> = Cell::new(1);
}

pub fn setup(app: &AppWindow) {
    let weak = app.as_weak();
    app.on_pdf_view_changed(move || {
        if let Some(app) = weak.upgrade() {
            update(&app);
        }
    });
    let weak = app.as_weak();
    app.on_pdf_password(move |password| {
        if let Some(app) = weak.upgrade() {
            retry(&app, password.to_string());
        }
    });
}

fn update(app: &AppWindow) {
    SESSION.with(|s| {
        if let Some(sess) = s.borrow_mut().as_mut() {
            sess.update(app);
        }
    });
}

fn next_id() -> u64 {
    NEXT_ID.with(|n| n.replace(n.get() + 1))
}

fn spawn_viewer(app: &AppWindow, id: u64, bytes: Vec<u8>, password: String) -> Viewer {
    let weak = app.as_weak();
    Viewer::open(bytes, password, move |event| {
        let weak = weak.clone();
        let _ = slint::invoke_from_event_loop(move || {
            if let Some(app) = weak.upgrade() {
                handle(&app, id, event);
            }
        });
    })
}

/// 用输入的密码重新打开当前 PDF。
fn retry(app: &AppWindow, password: String) {
    SESSION.with(|s| {
        let mut s = s.borrow_mut();
        let Some(sess) = s.as_mut() else { return };
        if sess.bytes.is_empty() {
            return;
        }
        sess.id = next_id();
        sess.tried = true;
        sess.viewer = spawn_viewer(app, sess.id, sess.bytes.clone(), password);
        app.set_pdf_need_password(false);
        app.set_pdf_message(ui_lang::t("正在打开…", "Opening…").into());
    });
}

/// 打开其他文档时释放 PDF。
pub fn close() {
    SESSION.with(|s| *s.borrow_mut() = None);
}

pub fn open(app: &AppWindow, bytes: Vec<u8>) {
    let id = next_id();
    let viewer = spawn_viewer(app, id, bytes.clone(), String::new());
    SESSION.with(|s| {
        *s.borrow_mut() = Some(Session {
            id,
            viewer,
            sizes: Vec::new(),
            thumbs: Rc::new(VecModel::default()),
            thumb_loaded: HashSet::new(),
            thumb_pending: HashSet::new(),
            thumb_generation: 0,
            pages: Pages::default(),
            bytes,
            tried: false,
        })
    });

    app.set_pdf_need_password(false);
    app.set_pdf_thumbs(ModelRc::default());
    app.set_pdf_slots(ModelRc::default());
    app.set_pdf_content_w(0.0);
    app.set_pdf_content_h(0.0);
    app.set_pdf_page_count(0);
    app.set_pdf_page(1);
    app.set_pdf_zoom(1.0);
    app.set_pdf_message(ui_lang::t("正在打开…", "Opening…").into());
    app.set_doc_type("pdf".into());
    app.set_sidebar_kind("none".into());
    app.set_ai_panel_visible(false);
    app.set_show_start_page(false);
    app.set_status_msg("".into());
}

fn to_image(p: &PageImage) -> Image {
    Image::from_rgba8(SharedPixelBuffer::<Rgba8Pixel>::clone_from_slice(&p.rgba, p.width, p.height))
}

fn handle(app: &AppWindow, id: u64, event: Event) {
    let mut opened = false;
    SESSION.with(|s| {
        let mut s = s.borrow_mut();
        // 已换文档的旧结果丢弃
        let Some(sess) = s.as_mut().filter(|x| x.id == id) else { return };
        match event {
            Event::Opened(sizes) => {
                sess.thumbs = Rc::new(VecModel::from(vec![Image::default(); sizes.len()]));
                app.set_pdf_thumbs(ModelRc::from(sess.thumbs.clone()));
                app.set_pdf_slots(ModelRc::from(sess.pages.slots.clone()));
                app.set_pdf_page_count(sizes.len() as i32);
                app.set_pdf_message("".into());
                sess.sizes = sizes;
                sess.bytes = Vec::new();
                opened = true;
            }
            Event::OpenFailed(e) => {
                let text = match e {
                    OpenError::Password => {
                        app.set_pdf_need_password(true);
                        if sess.tried {
                            ui_lang::t("密码错误,请重试", "Wrong password, try again")
                        } else {
                            ui_lang::t("这个 PDF 已加密,请输入密码", "This PDF is encrypted. Enter the password")
                        }
                    }
                    OpenError::Invalid => ui_lang::t("无法解析这个 PDF", "Cannot parse this PDF"),
                };
                app.set_pdf_message(text.into());
            }
            Event::Rendered { kind: RenderKind::Page, generation, image } => {
                let pages = &mut sess.pages;
                if generation >= pages.valid_from {
                    pages.pending.remove(&image.page);
                    if pages.wanted.contains(&image.page) {
                        let picture = to_image(&image);
                        pages.images.insert(image.page, picture.clone());
                        pages.fresh.insert(image.page);
                        pages.set_image(image.page, picture);
                    }
                }
            }
            Event::Rendered { kind: RenderKind::Thumbnail, image, .. } => {
                if image.page < sess.thumbs.row_count() {
                    sess.thumb_pending.remove(&image.page);
                    sess.thumb_loaded.insert(image.page);
                    sess.thumbs.set_row_data(image.page, to_image(&image));
                }
            }
            Event::RenderFailed { kind: RenderKind::Page, generation, page } => {
                if generation >= sess.pages.valid_from {
                    sess.pages.pending.remove(&page);
                    // 记为已处理,避免反复重试
                    sess.pages.fresh.insert(page);
                    if !app.get_pdf_continuous() {
                        app.set_pdf_message(ui_lang::t("本页渲染失败", "Failed to render this page").into());
                    }
                }
            }
            Event::RenderFailed { kind: RenderKind::Thumbnail, page, .. } => {
                // 记为已处理,避免反复重试
                sess.thumb_pending.remove(&page);
                sess.thumb_loaded.insert(page);
            }
        }
    });
    if opened {
        update(app);
    }
}
