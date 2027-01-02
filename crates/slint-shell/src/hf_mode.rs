//! Writer 页眉页脚原地编辑: 进入/退出、输入与光标

use crate::{writer_ensure_cursor_visible, writer_refresh_canvas, AppState, AppWindow, SelectionRect};
use doc_core::CANVAS_OFFSET_PT;
use slint::platform::Key;
use crate::ui_lang::StatusExt;

pub(crate) fn active(s: &AppState) -> bool {
    s.writer_hf.is_some() && s.session.as_ref().map_or(false, |x| x.hf_container() != 0)
}

/// 命中页眉页脚则切到该目标并放置光标
fn place(app: &AppWindow, s: &mut AppState, x: f32, y: f32) -> bool {
    let Some(sess) = s.session.as_ref() else { return false };
    let Some(json) = sess.hf_hit_test(x, y - CANVAS_OFFSET_PT) else { return false };
    let v: serde_json::Value = serde_json::from_str(&json).unwrap_or_default();
    let get = |k: &str| v[k].as_u64().map(|n| n as u32);
    let (Some(id), Some(para), Some(off), Some(page)) =
        (get("container_id"), get("local_para_index"), get("char_offset"), get("page_index"))
    else { return false };
    sess.hf_enter(id);
    s.writer_hf = Some((para, off, page));
    reset_ime(app, s);
    show_cursor(app, s);
    true
}

fn redraw(app: &AppWindow, s: &mut AppState) {
    writer_refresh_canvas(app, s);
    app.set_writer_needs_render(true);
}

/// 取消页码待删除状态
fn disarm(app: &AppWindow, s: &mut AppState) {
    if s.writer_hf_armed.take().is_none() { return; }
    if let Some(sess) = s.session.as_ref() { sess.hf_set_armed(None); }
    redraw(app, s);
}

fn reset_ime(app: &AppWindow, s: &mut AppState) {
    disarm(app, s);
    app.invoke_writer_ime_clear_buffer();
    s.writer_ime_session_start = None;
    s.writer_ime_session_prev_len = 0;
}

fn set_cursor(app: &AppWindow, x: f32, y: f32, h: f32) {
    app.set_writer_cursor_x(x as i32);
    app.set_writer_cursor_y(y as i32);
    app.set_writer_cursor_h(h as i32);
    app.set_writer_cursor_visible(true);
}

fn show_cursor(app: &AppWindow, s: &AppState) {
    let (Some((para, off, page)), Some(sess)) = (s.writer_hf, s.session.as_ref()) else { return };
    let Some(json) = sess.hf_cursor_rect(page, para, off) else { return };
    let v: serde_json::Value = serde_json::from_str(&json).unwrap_or_default();
    let get = |k: &str| v[k].as_f64().unwrap_or(0.0) as f32;
    set_cursor(app, get("x"), get("y") + CANVAS_OFFSET_PT, get("height"));
}

pub(crate) fn double_click(app: &AppWindow, s: &mut AppState, x: f32, y: f32) {
    s.writer_dragging = false;
    if place(app, s, x, y) {
        s.writer_cell_cursor = None;
        s.writer_cell_sel_anchor = None;
        s.writer_cell_sel_focus = None;
        s.writer_sel_anchor_para = s.writer_cursor_para;
        s.writer_sel_anchor_offset = s.writer_cursor_offset;
        app.set_writer_selection_rects(slint::ModelRc::new(slint::VecModel::from(Vec::<SelectionRect>::new())));
        app.set_writer_obj_sel(-1);
        app.set_formula_box_visible(false);
        app.set_writer_needs_render(true);
        app.set_status_msg("正在编辑页眉页脚, 按 Esc 退出".into());
    } else {
        exit(app, s);
    }
}

/// 编辑态单击: 点在正文区忽略
pub(crate) fn click(app: &AppWindow, s: &mut AppState, x: f32, y: f32) {
    place(app, s, x, y);
}

pub(crate) fn exit(app: &AppWindow, s: &mut AppState) {
    if !active(s) { return; }
    if let Some(sess) = s.session.as_ref() { sess.hf_exit(); }
    s.writer_hf = None;
    reset_ime(app, s);
    let (p, o) = (s.writer_cursor_para, s.writer_cursor_offset);
    if p >= 0 {
        if let Some(sess) = s.session.as_mut() {
            let (cx, cy, _w, h) = sess.writer_query_cursor_rect(p as u64, o as u64);
            set_cursor(app, cx, cy, h);
        }
    }
    app.set_writer_needs_render(true);
    app.set_status_msg("已退出页眉页脚编辑".into());
}

/// 功能区与快捷键命令。返回 true 表示已拦下
pub(crate) fn command(app: &AppWindow, s: &mut AppState, sub: &str) -> bool {
    match sub {
        "sync" | "show_marks" | "font_list" => false,
        "header_footer_dialog" | "header_footer_apply" | "page_setup_dialog" => { exit(app, s); false }
        _ => {
            app.set_status_msg("页眉页脚编辑中暂不支持该操作, 按 Esc 退出".into());
            true
        }
    }
}

/// 按编辑结果移动光标并重绘
fn apply(app: &AppWindow, s: &mut AppState, json: Option<String>) {
    let Some(json) = json else { return };
    let v: serde_json::Value = serde_json::from_str(&json).unwrap_or_default();
    let (Some(para), Some(off)) = (v["local_para_index"].as_u64(), v["char_offset"].as_u64()) else { return };
    if let Some(c) = s.writer_hf.as_mut() {
        c.0 = para as u32;
        c.1 = off as u32;
    }
    writer_refresh_canvas(app, s);
    show_cursor(app, s);
    writer_ensure_cursor_visible(app);
    app.set_writer_needs_render(true);
}

pub(crate) fn input(app: &AppWindow, s: &mut AppState, text: &str) {
    let Some((para, off, _)) = s.writer_hf else { return };
    disarm(app, s);
    let json = s.session.as_ref().and_then(|x| {
        if text == "\n" || text == "\r" { x.split_paragraph(para, off) } else { x.insert_text(para, off, text) }
    });
    apply(app, s, json);
}

/// 只粘贴纯文本, 换行分段, 整次算一步撤销
pub(crate) fn paste(app: &AppWindow, s: &mut AppState, text: &str) {
    let Some((mut para, mut off, _)) = s.writer_hf else { return };
    let text = text.replace("\r\n", "\n").replace('\r', "\n");
    if text.is_empty() { return; }
    reset_ime(app, s);
    let Some(sess) = s.session.as_mut() else { return };
    sess.writer_undo_group(true);
    let mut last = None;
    for (i, line) in text.split('\n').enumerate() {
        let line: String = line.chars().filter(|c| !c.is_control() || *c == '\t').collect();
        let mut steps = Vec::new();
        if i > 0 { steps.push(None); }
        if !line.is_empty() { steps.push(Some(line)); }
        for step in steps {
            let json = match step {
                Some(t) => sess.insert_text(para, off, &t),
                None => sess.split_paragraph(para, off),
            };
            let Some(json) = json else { continue };
            let v: serde_json::Value = serde_json::from_str(&json).unwrap_or_default();
            if let (Some(p), Some(o)) = (v["local_para_index"].as_u64(), v["char_offset"].as_u64()) {
                para = p as u32;
                off = o as u32;
            }
            last = Some(json);
        }
    }
    sess.writer_undo_group(false);
    apply(app, s, last);
}

/// 返回 true 表示按键已处理。编辑态下所有导航键都不落到正文
pub(crate) fn key(app: &AppWindow, s: &mut AppState, key: &slint::SharedString) -> bool {
    let is = |k: Key| *key == slint::SharedString::from(k);
    if !active(s) { return is(Key::Escape); }
    if is(Key::Escape) { exit(app, s); return true; }
    let Some((para, off, _)) = s.writer_hf else { return true };
    let armed = s.writer_hf_armed;
    reset_ime(app, s);
    if is(Key::Backspace) || is(Key::Delete) {
        let back = is(Key::Backspace);
        let start = s.session.as_ref().and_then(|x| x.hf_field_to_delete(para, off, back));
        if let Some(start) = start.filter(|_| armed != Some((para, off, back))) {
            s.writer_hf_armed = Some((para, off, back));
            if let Some(sess) = s.session.as_ref() { sess.hf_set_armed(Some((para, start))); }
            redraw(app, s);
            app.set_status_msg("再按一次删除页码".into());
            return true;
        }
    }
    let json = s.session.as_ref().and_then(|x| {
        if is(Key::LeftArrow) { x.cursor_move_inline(para, off, 0) }
        else if is(Key::RightArrow) { x.cursor_move_inline(para, off, 1) }
        else if is(Key::Backspace) { x.delete_char(para, off, 0) }
        else if is(Key::Delete) { x.delete_char(para, off, 1) }
        else { None }
    });
    apply(app, s, json);
    true
}
