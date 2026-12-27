# 图标接入说明(以本文为准;office/README.md 是早期设计稿)

## 目录
- office/       母版,含 __INK__ 等占位符,界面不能直接引用
- office_mac/   彩色渲染结果,Ribbon 用
- office_mono/  单色渲染结果,启动页、批注、Agent 页、自动保存用
- fluent/       顶栏主页/打开/保存/打印/撤销/重做、窗口按钮等,保持不换
- motion/       动画与切换画廊
母版子目录:common(多端共用)、writer、calc、impress、mono(纯单色)。
暂时没引用的备用图标不要删,换主题要用。

## 新增或重绘图标
1. 母版规格:viewBox 0 0 48 48,颜色只写占位符,不用 rgba 和 <text>。
   色板见 render.py。
2. 按上面的子目录复制到 office/。
3. 仓库根目录运行:python3 crates/slint-shell/ui/icons/render.py
4. git status 检查:只应出现本次图标的母版和两套渲染结果。
   出现其它文件,说明脚本和仓库不一致,先不要提交。
不要手改 office_mac/ 和 office_mono/。删母版时,两套渲染结果要一起删。

## 引用
- 路径相对 slint 文件,例如 ribbon/ 下:
  @image-url("../icons/office_mac/common/paste.svg")
- 彩色图标不加 colorize(会压成单色);mono 图标可以加。
- 尺寸由按钮组件决定:RibbonButton 20px(另一种布局 18px),
  下拉/颜色菜单 20px,大按钮 32px,弹层按钮 28px。

## 带下拉的按钮
- 大按钮用 RibbonBigButton 的 dropdown: true,箭头是 DropArrow,
  不要用 ▾ 字符。
- 弹层放在 app.slint 根层。按钮传坐标时要减掉自身偏移:
  x = self.absolute-position.x - self.x
  y = self.absolute-position.y - self.y + self.height
