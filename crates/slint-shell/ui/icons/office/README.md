# `ui/icons/office/` 新版单源母版图标接入说明（供 Claude Code 阅读）

> 本文档对应 `docs/ICON_DESIGN_SPEC.md`（v1.1），共 **158 枚**已去重的 `48×48` 办公套件母版 SVG。  
> 已有目录 `fluent/`、`lucide/`、`motion/` **均未修改**，请按下方策略渐进迁移。

---

## 1. 当前目录状态与保留策略

```text
crates/slint-shell/ui/icons/
├── office/            # [新增] 158 枚 10-Token 母版 SVG
│   ├── common/        # 33 枚：剪贴板、形状格式、排列、文本框、通用批注/校对/查找替换等
│   ├── writer/        # 42 枚：设计（含新增主题按钮）、引用、邮件、布局、视图、修订等
│   ├── calc/          # 46 枚：公式大按钮（15）、透视/切片器/行列、Polars/SQL/DF 数据、图表设计
│   └── impress/       # 37 枚：幻灯片、版式、设计、切换、放映、幻灯片母版、视图、动画工具
├── motion/            # [保留] 动画/切换彩色画廊（48×48），继续原样使用
├── lucide/            # [保留] topbar AI 星星等少量单色 UI 图标
└── fluent/            # [逐步替换] 仅保留顶栏、窗口控制键 win_*、小箭头 chevron_* 等单色 chrome
```

**几何规范**：`viewBox="0 0 48 48"`、主外框微圆角 `rx="1.8"`、内部格/箭头/折角 `rx="0"` + `stroke-linejoin="miter"`、描边 `2.0–2.1`、**零 `<text>` 标签**（所有字母/符号均已转纯 `<path>`）。

---

## 2. ⚠️ 接入前必读的 3 个关键坑

1. **禁止直接用 `@image-url("icons/office/...")` 加载母版文件！**  
   这 158 个 `.svg` 是**换肤母版模板**，里面写的是 `__INK__`、`__BLUE_FILL__` 等占位 Token，直接打开或交给 `resvg` / Gwenview 会显示**空白**。必须先经过 Token 替换再渲染，或预渲染出静态主题目录。
2. **透明度请使用 SVG 1.1 写法，不要用 `rgba(...)`**  
   部分渲染器（如 QtSvg / Gwenview）对属性中的 `fill="rgba(...)"` 支持不佳。替换填充 Token 时，请直接替换为 **`fill="#RRGGBB" fill-opacity="0.xx"`**（下表已给出完整属性串）。
3. **移除新接入 Ribbon 按钮上的 `colorize` 属性**  
   Slint `Image` 一旦设置 `colorize`，会把整张多色图标压平为纯单色，`OfficeMac` / `Dark` 主题色会丢失。仅在顶栏、窗口控制键、小箭头等单色 chrome 上保留 `colorize`。

---

## 3. 10-Token 完整色板映射表（SVG 1.1 兼容）

以下替换均为精确字面量替换，无正则依赖：

| 原文片段 | `OfficeMac`（推荐默认） | `FluentMono`（黑白专注） | `Dark`（暗色模式） |
| :--- | :--- | :--- | :--- |
| `__INK__` | `#3B4046` | `#42464B` | `#DDE3EA` |
| `__MUTED__` | `#8A929A` | `#8C9197` | `#7D8794` |
| `__BLUE__` | `#2F7AC4` | `#42464B` | `#6BA8E5` |
| `__GREEN__` | `#2D8A57` | `#42464B` | `#5EC08A` |
| `__RED__` | `#C84B4B` | `#42464B` | `#E57E7E` |
| `__SURFACE__` | `#FFFFFF` | `#FFFFFF` | `#252B36` |
| `fill="__BLUE_FILL__"` | `fill="#2F7AC4" fill-opacity="0.16"` | `fill="none"` | `fill="#6BA8E5" fill-opacity="0.20"` |
| `fill="__GREEN_FILL__"` | `fill="#2D8A57" fill-opacity="0.16"` | `fill="none"` | `fill="#5EC08A" fill-opacity="0.20"` |
| `fill="__RED_FILL__"` | `fill="#C84B4B" fill-opacity="0.15"` | `fill="none"` | `fill="#E57E7E" fill-opacity="0.20"` |
| `fill="__ROW_WASH__"` | `fill="#8A929A" fill-opacity="0.09"` | `fill="none"` | `fill="#7D8794" fill-opacity="0.12"` |

> **说明**：`__RED__` / `__RED_FILL__` 仅用于「主题」「颜色」三色提示、`条件格式` 三阶对比条，以及删除/清除/关闭/拒绝/隐藏等破坏性语义角标；常规图标保持克制的中性深灰骨架 + 淡蓝/淡绿。

---

## 4. 推荐接入方案

### 方案 A（推荐）：Rust 动态换肤（1 套母版 → 任意主题实时切换）
1. 确认 `crates/slint-shell/Cargo.toml` 中 `slint` 已开启 `"svg"` feature。
2. 新建 `src/icon_theme.rs`：
   - 用 `include_str!`（或 `include_dir!`）把 `ui/icons/office/**/*.svg` 编入二进制；
   - 定义 `enum IconTheme { OfficeMac, FluentMono, Dark }`；
   - 实现 `render_icon(raw: &str, theme: IconTheme) -> slint::Image`：按第 3 节替换 10 个片段后调用 `Image::load_from_svg_data(svg.as_bytes())`；
   - 用 `HashMap<(IconTheme, &'static str), Image>` 做缓存，避免重复解析。
3. 在 Slint 侧暴露全局 `IconPack`（或按 Tab 分组 global），主题切换时刷新绑定；**仅给迁移到 `office/` 的按钮去掉 `colorize`**。

### 方案 B（快速预览 / 静态 fallback）：预渲染出可直接看图的静态目录
如果需要用 Gwenview / GitHub / `@image-url()` 直接浏览成品，可用脚本将 `office/` 渲染到项目内的持久化目录（例如 `office_mac/` 和 `office_mono/`，**不要写到 `/tmp/`**）：
```bash
python3 - <<'EOF'
import re
from pathlib import Path

src = Path("crates/slint-shell/ui/icons/office")
presets = {
    "office_mac": {
        "__INK__": "#3B4046", "__MUTED__": "#8A929A", "__BLUE__": "#2F7AC4",
        "__GREEN__": "#2D8A57", "__RED__": "#C84B4B", "__SURFACE__": "#FFFFFF",
        'fill="__BLUE_FILL__"': 'fill="#2F7AC4" fill-opacity="0.16"',
        'fill="__GREEN_FILL__"': 'fill="#2D8A57" fill-opacity="0.16"',
        'fill="__RED_FILL__"': 'fill="#C84B4B" fill-opacity="0.15"',
        'fill="__ROW_WASH__"': 'fill="#8A929A" fill-opacity="0.09"',
    },
    "office_mono": {
        "__INK__": "#42464B", "__MUTED__": "#8C9197", "__BLUE__": "#42464B",
        "__GREEN__": "#42464B", "__RED__": "#42464B", "__SURFACE__": "#FFFFFF",
        'fill="__BLUE_FILL__"': 'fill="none"',
        'fill="__GREEN_FILL__"': 'fill="none"',
        'fill="__RED_FILL__"': 'fill="none"',
        'fill="__ROW_WASH__"': 'fill="none"',
    },
}
for out_name, mapping in presets.items():
    out = src.parent / out_name
    for p in sorted(src.rglob("*.svg")):
        txt = p.read_text(encoding="utf-8")
        for k, v in mapping.items():
            txt = txt.replace(k, v)
        assert "__" not in txt, f"Unresolved token in {p}"
        dst = out / p.relative_to(src)
        dst.parent.mkdir(parents=True, exist_ok=True)
        dst.write_text(txt, encoding="utf-8")
    print(f"rendered -> {out}")
EOF
```

---

## 5. 重点去重与结构调整清单（迁移时对照）

本次重绘重点解决了以下历史复用/缺失问题：

- **消除 `fluent/insert_image.svg`（原 34× 复用）**：
  - `RibbonImageFormat.slint`、`RibbonFrameFormat.slint`、`*ShapeFormat.slint` 请改接 `common/shape_fill*.svg`、`common/shape_outline.svg`、`common/arrange_*.svg`。
- **消除 `fluent/arrow_rotate_clockwise.svg`（原 12× 复用）**：
  - 替换 (`Ctrl+H`) → `common/replace_text.svg`
  - 更新目录 → `writer/update_toc.svg`
  - 更新表格 → `writer/update_caption_table.svg`
  - 计算选项 → `calc/formula_calc_options.svg`
  - 全部刷新 → `calc/data_refresh_all.svg`
  - 重置幻灯片 → `impress/slide_reset.svg`
  - 关闭母版视图 → `impress/master_close.svg`
- **消除 `fluent/document.svg`（原 11× 复用）**：
  - Writer 空白页 → `writer/blank_page.svg`
  - Writer 页面视图 → `writer/view_page.svg`
  - Writer 设计→字体 → `writer/design_fonts.svg`
  - Impress 讲义母版 / 备注母版 → `impress/master_handout.svg` / `impress/master_notes.svg`
- **拆解 Writer 引用 Tab 的 4 连相同 `Ab¹`**：
  - `writer/footnote_insert.svg`、`endnote_insert.svg`、`footnote_delete.svg`、`endnote_delete.svg`
- **补齐/调整已知 UI 计划**：
  - `WriterRibbonDesign.slint`：画廊最左侧新增 **`主题`** 按钮，接 `writer/design_theme.svg`。
  - `Impress`：`设计` Tab 计划挪到 `插入` 后面。
  - `CalcRibbonFormula.slint`：`formula_*.svg`（15 枚）均已按大按钮比例绘制，可直接升大按钮。
  - `ImpressRibbonAnimation.slint`：`anim_*.svg`（7 枚）对齐了 10-Token 规范，与 `motion/` 画廊并存。
- **共用复用提示**：
  - `Impress` 幻灯片母版里的背景填充/渐变/图案/纹理直接复用 `common/shape_fill*.svg` 和 `impress/slide_background.svg`。
  - `Writer` / `Impress` 审阅 Tab 共用 `common/spell_check.svg`、`comment_delete.svg`、`compare_docs.svg`、`translate.svg`。
- **已知待办（不在本次 158 枚内）**：
  - 各种细分**图表类型**图标（柱/条/折线/面积/饼/散点/雷达/漏斗/瀑布等）待需求确定后单独补齐。
  - `Calc` 的 `页面布局`、`审阅`、`告诉我` 三个 Tab 目前仍为空，待确认按钮清单后接入。

---

## 6. 建议执行顺序（给 Claude Code）

1. 先只读检查 `crates/slint-shell/Cargo.toml` 和 `crates/slint-shell/ui/ribbon/`，确认 `svg` feature 已启用。
2. 选 **1 个样板 Tab**（推荐 `ImpressRibbonAnimation` 或 `WriterRibbonDesign`）完成 `icon_theme.rs` 接线 + 去除 `colorize` + 编译运行确认 `OfficeMac` / `FluentMono` 双主题显示正常。
3. 确认无误后，按 `common/ShapeFormat` → `Writer` → `Calc` → `Impress` 顺序分步替换，**每完成一个 Tab 编译验证一次**。
4. 全量替换完成后，**不要直接删除 `fluent/`**，先用 `rg "icons/fluent/"` 确认哪些 chrome 图标仍在引用，再清理未被引用的旧文件。