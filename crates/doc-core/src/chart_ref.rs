//! 图表数据源:文本(如 Sheet1!A1:C4)与 0-based 坐标互转。

/// 0-based 列号 -> 字母(0->A, 25->Z, 26->AA)。
pub fn col_to_letters(c: u32) -> String {
    let mut n = c + 1;
    let mut out: Vec<u8> = Vec::new();
    while n > 0 {
        out.push(b'A' + ((n - 1) % 26) as u8);
        n = (n - 1) / 26;
    }
    out.reverse();
    String::from_utf8(out).unwrap_or_default()
}

/// 0-based 含端点坐标 -> 文本。sheet 名含空格等特殊字符时加单引号;名字为空则不带前缀。
pub fn format_source_ref(sheet_name: &str, r1: u32, c1: u32, r2: u32, c2: u32) -> String {
    let a = format!("{}{}", col_to_letters(c1), r1 + 1);
    let b = format!("{}{}", col_to_letters(c2), r2 + 1);
    let range = if r1 == r2 && c1 == c2 { a } else { format!("{a}:{b}") };
    if sheet_name.is_empty() {
        return range;
    }
    let needs_quote = sheet_name
        .chars()
        .any(|ch| ch.is_whitespace() || matches!(ch, '!' | ':' | '\'' | '[' | ']' | '.'));
    if needs_quote {
        format!("'{}'!{}", sheet_name.replace('\'', "''"), range)
    } else {
        format!("{sheet_name}!{range}")
    }
}

/// 文本 -> (sheet 下标, r1, c1, r2, c2),0-based 含端点。无 sheet 前缀时用 current。
/// 只做格式与 sheet 存在性检查;行数/系列数上限由内核 set_chart_style 校验。
pub fn parse_source_ref(
    text: &str, names: &[String], current: usize,
) -> Result<(usize, u32, u32, u32, u32), String> {
    let (name, (r1, c1), (r2, c2)) = roe_model::calc::parse_a1_range(text)
        .ok_or_else(|| "无法识别区域,请输入如 Sheet1!A1:C4 或 A1:C4".to_string())?;
    let sheet = match name {
        None => current,
        Some(n) => names
            .iter()
            .position(|x| x == &n)
            .or_else(|| names.iter().position(|x| x.eq_ignore_ascii_case(&n)))
            .ok_or_else(|| format!("工作表 {n} 不存在"))?,
    };
    if c2 <= c1 {
        return Err("区域至少要 2 列(分类列 + 数据列)".to_string());
    }
    Ok((sheet, r1, c1, r2, c2))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn names() -> Vec<String> { vec!["Sheet1".into(), "Data".into(), "my sheet".into()] }

    #[test]
    fn letters() {
        assert_eq!(col_to_letters(0), "A");
        assert_eq!(col_to_letters(25), "Z");
        assert_eq!(col_to_letters(26), "AA");
        assert_eq!(col_to_letters(701), "ZZ");
        assert_eq!(col_to_letters(702), "AAA");
    }

    #[test]
    fn format_plain_quoted_and_empty() {
        assert_eq!(format_source_ref("Sheet1", 0, 0, 3, 2), "Sheet1!A1:C4");
        assert_eq!(format_source_ref("my sheet", 0, 0, 3, 2), "'my sheet'!A1:C4");
        assert_eq!(format_source_ref("a'b", 1, 1, 1, 1), "'a''b'!B2");
        assert_eq!(format_source_ref("", 0, 0, 3, 2), "A1:C4");
    }

    #[test]
    fn parse_with_and_without_sheet() {
        assert_eq!(parse_source_ref("Data!B2:D9", &names(), 0).unwrap(), (1, 1, 1, 8, 3));
        assert_eq!(parse_source_ref("a1:c4", &names(), 2).unwrap(), (2, 0, 0, 3, 2));
        assert_eq!(parse_source_ref("data!A1:B2", &names(), 0).unwrap().0, 1);
        assert_eq!(parse_source_ref("$A$1:$C$4", &names(), 0).unwrap(), (0, 0, 0, 3, 2));
    }

    #[test]
    fn parse_errors() {
        assert!(parse_source_ref("Nope!A1:B2", &names(), 0).unwrap_err().contains("Nope"));
        assert!(parse_source_ref("A1", &names(), 0).is_err());
        assert!(parse_source_ref("A1:A9", &names(), 0).is_err());
        assert!(parse_source_ref("garbage", &names(), 0).is_err());
        assert!(parse_source_ref("", &names(), 0).is_err());
    }

    #[test]
    fn roundtrip_quoted() {
        let t = format_source_ref("my sheet", 4, 1, 9, 5);
        assert_eq!(parse_source_ref(&t, &names(), 0).unwrap(), (2, 4, 1, 9, 5));
    }
}
