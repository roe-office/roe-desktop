//! md/txt 预览用:先把文本解析成块(标题/列表/表格/普通段),再生成 Rhai 脚本。
//! 第一期只映射标题(#~###)、无序/有序列表、表格。代码块、引用、行内加粗斜体不映射,
//! 行内标记由 md_plain::inline 去掉。纯函数,不依赖文档会话。

use crate::md_plain::inline;

#[derive(Debug, Clone, PartialEq)]
pub enum Block {
    /// style: Heading1~3;list: (kind, variant),kind 1 项目符号 2 编号
    Para { text: String, style: Option<&'static str>, list: Option<(i64, i64)> },
    Table(Vec<Vec<String>>),
}

pub struct Plan {
    /// 第一个块是段落时,其文字由调用方写进新文档自带的空段落 0
    pub first_text: Option<String>,
    /// 每项是一批可直接 execute_script 的语句
    pub scripts: Vec<String>,
}

fn plain(text: String) -> Block {
    Block::Para { text, style: None, list: None }
}

fn is_table_line(t: &str) -> bool {
    t.len() > 1 && t.starts_with('|') && t.ends_with('|')
}

fn is_sep_row(t: &str) -> bool {
    let inner = &t[1..t.len() - 1];
    inner.contains('-') && inner.chars().all(|c| matches!(c, '|' | '-' | ':' | ' '))
}

fn split_cells(t: &str) -> Vec<String> {
    t[1..t.len() - 1].split('|').map(|c| inline(c.trim())).collect()
}

fn is_rule(t: &str) -> bool {
    t.chars().all(|c| matches!(c, '-' | '*' | '_' | ' ')) && t.chars().filter(|c| *c != ' ').count() >= 3
}

fn list_item(t: &str) -> Option<(i64, &str)> {
    for p in ["- ", "* ", "+ "] {
        if let Some(r) = t.strip_prefix(p) { return Some((1, r)); }
    }
    let d = t.chars().take_while(|c| c.is_ascii_digit()).count();
    if d > 0 && d <= 9 {
        let rest = &t[d..];
        if let Some(r) = rest.strip_prefix(". ").or_else(|| rest.strip_prefix(") ")) {
            return Some((2, r));
        }
    }
    None
}

fn normalize_table(mut rows: Vec<Vec<String>>) -> Option<Block> {
    rows.truncate(200);
    let nc = rows.iter().map(|r| r.len()).max()?.min(50);
    if nc == 0 { return None; }
    for r in rows.iter_mut() {
        r.truncate(nc);
        while r.len() < nc { r.push(String::new()); }
    }
    Some(Block::Table(rows))
}

fn push(blocks: &mut Vec<Block>, pending_blank: &mut bool, b: Block) {
    // 只在两个普通段之间保留一个空段,标题/列表/表格前后不留空
    let need = *pending_blank
        && matches!(blocks.last(), Some(Block::Para { text, style: None, list: None }) if !text.is_empty())
        && matches!(&b, Block::Para { style: None, list: None, .. });
    if need { blocks.push(plain(String::new())); }
    *pending_blank = false;
    blocks.push(b);
}

pub fn parse_markdown(raw: &str) -> Vec<Block> {
    let lines: Vec<&str> = raw.lines().collect();
    let mut blocks: Vec<Block> = Vec::new();
    let mut in_fence = false;
    let mut pending_blank = false;
    let mut i = 0;
    while i < lines.len() {
        let line = lines[i];
        i += 1;
        let t = line.trim();
        if t.starts_with("```") { in_fence = !in_fence; continue; }
        if in_fence {
            blocks.push(plain(line.trim_end().to_string()));
            pending_blank = false;
            continue;
        }
        if t.is_empty() { pending_blank = true; continue; }
        if is_rule(t) { continue; }
        if is_table_line(t) {
            let mut rows: Vec<Vec<String>> = Vec::new();
            let mut cur = t;
            loop {
                if !is_sep_row(cur) { rows.push(split_cells(cur)); }
                if i < lines.len() && is_table_line(lines[i].trim()) {
                    cur = lines[i].trim();
                    i += 1;
                } else {
                    break;
                }
            }
            if let Some(tb) = normalize_table(rows) { push(&mut blocks, &mut pending_blank, tb); }
            continue;
        }
        let hashes = t.chars().take_while(|c| *c == '#').count();
        if (1..=6).contains(&hashes) && t[hashes..].starts_with(' ') {
            let text = inline(t[hashes..].trim());
            if !text.is_empty() {
                let style = match hashes { 1 => "Heading1", 2 => "Heading2", _ => "Heading3" };
                push(&mut blocks, &mut pending_blank, Block::Para { text, style: Some(style), list: None });
            }
            continue;
        }
        if let Some((kind, rest)) = list_item(t) {
            push(&mut blocks, &mut pending_blank,
                 Block::Para { text: inline(rest.trim()), style: None, list: Some((kind, 1)) });
            continue;
        }
        let body = t.strip_prefix('>').map(|r| r.trim()).unwrap_or(t);
        push(&mut blocks, &mut pending_blank, plain(inline(body)));
    }
    blocks
}

/// txt:每行一个段落,空行也保留
pub fn parse_text(raw: &str) -> Vec<Block> {
    raw.lines().map(|l| plain(l.to_string())).collect()
}

fn esc(s: &str) -> String {
    s.replace('\\', "\\\\").replace('"', "\\\"")
}

/// 新文档自带 1 个空段落(body 下标 0)。n 始终等于当前 body 元素数。
pub fn build_plan(blocks: &[Block]) -> Plan {
    let mut stmts: Vec<String> = Vec::new();
    let mut first_text: Option<String> = None;
    let mut n: usize = 1;
    for (k, b) in blocks.iter().enumerate() {
        match b {
            Block::Para { text, style, list } => {
                let idx;
                if k == 0 {
                    first_text = Some(text.clone());
                    idx = 0;
                } else {
                    stmts.push(format!("append_paragraph(\"{}\");", esc(text)));
                    idx = n;
                    n += 1;
                }
                if let Some(s) = style { stmts.push(format!("apply_paragraph_style({idx}, \"{s}\");")); }
                if let Some((kind, var)) = list { stmts.push(format!("set_paragraph_list({idx}, {kind}, {var});")); }
            }
            Block::Table(rows) => {
                let nr = rows.len();
                let nc = rows[0].len();
                let pos = if k == 0 { 0 } else { n };
                stmts.push(format!("insert_table({pos}, {nr}, {nc});"));
                n += 1;
                for (r, row) in rows.iter().enumerate() {
                    for (c, cell) in row.iter().enumerate() {
                        if !cell.is_empty() {
                            stmts.push(format!("set_table_cell({pos}, {r}, {c}, \"{}\");", esc(cell)));
                        }
                    }
                }
            }
        }
    }
    // 空白文档没有内置标题样式,出现标题时先定义,否则 apply_paragraph_style 只挂名字不变样
    if blocks.iter().any(|b| matches!(b, Block::Para { style: Some(_), .. })) {
        let defs = [("Heading1", 22.0), ("Heading2", 18.0), ("Heading3", 15.0)];
        let mut head: Vec<String> = defs.iter().map(|(n, sz)| {
            format!("add_paragraph_style(`{{\"name\":\"{n}\",\"font_size\":{sz:.1},\"bold\":true}}`);")
        }).collect();
        head.extend(stmts);
        stmts = head;
    }
    let scripts = stmts.chunks(200).map(|c| c.join("\n")).collect();
    Plan { first_text, scripts }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_mixed() {
        let b = parse_markdown("# 标题\n\n正文\n\n- a\n- b\n1. x\n\n| 项 | 说明 |\n|---|---|\n| a | b |\n");
        assert_eq!(b.len(), 6);
        assert_eq!(b[0], Block::Para { text: "标题".into(), style: Some("Heading1"), list: None });
        assert_eq!(b[1], plain("正文".into()));
        assert_eq!(b[2], Block::Para { text: "a".into(), style: None, list: Some((1, 1)) });
        assert_eq!(b[4], Block::Para { text: "x".into(), style: None, list: Some((2, 1)) });
        assert_eq!(b[5], Block::Table(vec![vec!["项".into(), "说明".into()], vec!["a".into(), "b".into()]]));
    }

    #[test]
    fn blank_only_between_plain() {
        let b = parse_markdown("甲\n\n乙");
        assert_eq!(b, vec![plain("甲".into()), plain(String::new()), plain("乙".into())]);
    }

    #[test]
    fn txt_keeps_blank_lines() {
        assert_eq!(parse_text("a\n\nb").len(), 3);
    }

    #[test]
    fn plan_indexes() {
        let p = build_plan(&parse_markdown("# T\n正文\n| a |\n|---|\n| b |"));
        assert_eq!(p.first_text.as_deref(), Some("T"));
        let s = p.scripts.join("\n");
        assert!(s.contains("apply_paragraph_style(0, \"Heading1\");"));
        assert!(s.contains("add_paragraph_style(`{\"name\":\"Heading1\""));
        assert!(s.contains("append_paragraph(\"正文\");"));
        assert!(s.contains("insert_table(2, 2, 1);"));
        assert!(s.contains("set_table_cell(2, 1, 0, \"b\");"));
    }

    #[test]
    fn plan_table_first() {
        let p = build_plan(&parse_markdown("| a |\n|---|\n| b |\n\ntext"));
        assert_eq!(p.first_text, None);
        let s = p.scripts.join("\n");
        assert!(s.contains("insert_table(0, 2, 1);"));
        assert!(s.contains("append_paragraph(\"text\");"));
    }
}
