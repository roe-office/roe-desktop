mod session;
pub mod table_preview;
pub mod chart_ref;
pub use session::*;

/// 占位符提示文案语言开关（true=英文，false=中文）。
pub fn set_placeholder_lang(en: bool) {
    roe_api::set_placeholder_lang_en(en);
}

/// 字体菜单的数据源。
pub fn available_fonts() -> &'static [String] {
    roe_api::list_available_fonts()
}
