# danmo-office — 无头文档理解与编辑封装层

`danmo-office` 把 BetterOffice 引擎的文档能力封装成**普通 Rust 函数**：打开、理解、编辑、保存、按页导出图片。它不画 UI、不默认写盘；tool call JSON、工具注册与写回策略属于宿主（danmo-work），不在本 crate。

## 定位与边界

- 复用四个 surface crate 的无头引擎 struct：`WordDocument`、`Workbook`、`Presentation`、`PdfDocument`。它们的编辑方法（`set_paragraph_text`、`edit_cells`、`set_story_lines` …）就是宿主直接调用的函数，本 crate 原样 re-export。
- 统一入口 `OfficeDocument`：按扩展名打开（docx / xlsx / pptx / pdf）、`info()`、`plain_text()`、`save_bytes()`、`render_page()`，以及 `as_word_mut()` 等访问器进入各家族的编辑 API。
- 写盘永远显式：`save_to`、`export_pages`、`RenderedImage::save`。`save_to` 走临时文件 + rename 的原子替换。`SavePolicy` / `DocumentCapabilities` 随 `OfficeKind` 提供，宿主可以收紧、不能放宽。
- 能力边界（BetterOffice 0.6，如实声明，不做假按钮）：
  - **PDF**：读取 / 搜索 / 渲染，无编辑引擎；`save_bytes` 返回 `UnsupportedOperation`。
  - **Sheet**：无无头栅格化器；`render_page` / `export_pages` 拒绝工作簿。
  - **新建**：仅支持从行数据 / CSV 新建工作簿；引擎未公开 Word / Slides 的从零创建路径。
  - **旧二进制格式**：`.doc` / `.xls` / `.ppt` 不是引擎输入，`OfficeKind::from_path` 返回 `None`。

## 理解路径（推荐分工）

- **表格 → CSV**。网格横向宽度不可控，渲染成图片既不便也不完整；读数据一律走 CSV：`sheet_to_csv` 整表（公式已重算、数字格式已应用），超宽 / 超大表用 `sheet_range_to_csv` 读窗口。需要单元格坐标 / 公式源 / 类型时用 `sheet_data`。表格渲染被明确拒绝，不做假能力。
- **文档 / 幻灯片 / PDF → 单页渲染图片**。三者都支持按页栅格化：`render_page` 返回内存 PNG（直接交给多模态模型读取），`export_pages` 批量落盘。文本层（`plain_text` / `find_text` / `pdf_search`）负责搜索与定位，图片负责视觉理解；不需要 CSV 路径。

## 函数目录

### 打开与保存（lib.rs）

| 函数 | 说明 |
|---|---|
| `OfficeDocument::open(path)` | 按扩展名打开，PDF 标题取文件名 |
| `OfficeDocument::from_bytes(kind, bytes)` | 从字节打开 |
| `info() -> OfficeInfo` | 页数 / 段落数 / 表格数 / 工作表摘要 / 幻灯片摘要，打开即得，不渲染 |
| `plain_text()` | 全文阅读顺序纯文本 |
| `save_bytes()` / `save_to(path)` | 引擎保存；PDF 拒绝 |
| `page_count() -> Option<usize>` | Word 页 / 幻灯片 / PDF 页；工作簿为 `None` |
| `save_policy()` / `capabilities()` | 宿主协议策略与能力声明 |

### 理解（read.rs）

| 函数 | 说明 |
|---|---|
| `WordDocument::paragraph_entries()` | 段落索引 + 文本 + 样式 + 标题级别；索引即编辑 API 的索引 |
| `WordDocument::headings()` | 非空标题段落列表（级别 / 文本 / 索引） |
| `sheet_data(wb, sheet, range, max_cells)` | 单元格 input / display / value，矩形过滤 + 上限截断（`truncated`） |
| `workbook_data(wb, max_cells)` | 全部工作表 |
| `slide_outline(p, i)` / `slides_outline(p)` | 标题 / 正文 / 形状清单（id、geometry、rect、story id 与文本） |
| `Presentation::shape_summaries(slide)` | 单页形状清单 |
| `pdf_page_texts(doc)` | 每页尺寸与提取文本 |
| `pdf_search(doc, query, limit)` | 文本层精确搜索，返回页码 + glyph 区间 + 片段 |
| `PdfDocument::outline()` | 嵌套文档大纲书签（标题 / 目标页 / 子项） |
| `find_text(doc, query)` | 任意家族大小写不敏感搜索，命中坐标即各家族编辑 API 的坐标（`TextMatch`） |

### 编辑（re-export 的引擎方法）

- **Word**：`set_paragraph_text`、`format_paragraph`（粗体 / 斜体 / 对齐）、`paragraph_font_family` / `set_paragraph_font_family`（字体族）、`paragraph_bidi` / `set_paragraph_bidi`（段落从右到左排版）、`set_comment_resolved` / `delete_comment` / `edit_comment` / `reply_to_comment`（批注解决状态切换、删除 / 锚点清理、正文编辑与回复）、`set_paragraph_style`、`insert_paragraph`、`delete_paragraph`（至少保留一段）、`undo` / `redo` / `can_undo` / `can_redo`（最多 64 步文档快照）、`set_paragraph_spacing` / `set_paragraph_line_spacing` / `adjust_paragraph_indent`（段间距 / 行距 / 左缩进）、`paragraph_indent` / `set_paragraph_indent`（左右 / 首行 / 悬挂缩进）、`paragraph_keep_with_next` / `set_paragraph_keep_with_next`、`paragraph_keep_lines_together` / `set_paragraph_keep_lines_together`、`paragraph_widow_control` / `set_paragraph_widow_control`（与下段同页 / 段中不分页 / 孤行控制）、`paragraph_tab_stops` / `set_paragraph_tab_stops` 与 `WordTabAlignment` / `WordTabLeader`（自定义制表位）、`replace_in_paragraph` / `replace_all`（大小写不敏感替换）、`delete_table`（移除顶层 / 嵌套表格）、`merge_table_cells_right` / `merge_table_cells_down` / `split_table_cell`（合并与拆分单元格）、`set_paragraph_list` / `paragraph_list_kind`（项目符号 / 编号列表）、`paragraph_list_level` / `set_paragraph_list_level`（0–8 级列表嵌套）、`insert_hyperlink_paragraph`（超链接段落）、`page_setup` / `paper_size` / `set_page_size` / `set_page_orientation` / `set_page_margins`（纸张尺寸预设、纵向 / 横向与页边距）、`set_table_cell_shading` / `table_cell_fill`（单元格底纹）、`set_table_cell_vertical_align`（垂直对齐）、`table_cell_borders` / `set_table_cell_borders`（单元格边框预设）、`paragraph_character_spacing` / `set_paragraph_character_spacing`（字符间距）、`paragraph_alignment`（段落对齐读取）、`set_table_borders`（边框预设）、`set_table_header_row`（重复表头行）、`table_row_height` / `set_table_row_height` / `clear_table_row_height`（行高与最小 / 固定规则）、`table_row_cant_split` / `set_table_row_cant_split`（禁止跨页断行）、`table_cell_margin` / `set_table_cell_margin`（单元格统一内边距）、`table_cell_text_direction` / `set_table_cell_text_direction`（单元格横排 / 竖排方向）、`table_alignment` / `set_table_alignment`（表格左 / 居中 / 右）、`table_layout` / `set_table_layout`（自动 / 固定布局）、`table_column_widths` / `table_width` / `set_table_column_width` / `adjust_table_column_width` / `distribute_table_columns`（表格列宽读取 / 设置 / 增减 / 平均分布）、`insert_image_paragraph`（内联图片段落，自动写入 `word/media` 与关系）与 `image_count`、`header_text` / `footer_text` 与 `set_header_text` / `set_footer_text`（默认页眉 / 页脚部件与关系）、`title_page` / `set_title_page`、`first_page_header_text` / `set_first_page_header_text`、`first_page_footer_text` / `set_first_page_footer_text`（首页不同的页眉页脚）、`even_odd_headers` / `set_even_odd_headers`、`even_page_header_text` / `set_even_page_header_text`、`even_page_footer_text` / `set_even_page_footer_text`（奇偶页不同的页眉页脚）、`watermark_text` / `set_watermark_text` / `clear_watermark`（默认页眉文字水印）、`section_columns` / `set_section_columns`（1–4 栏等宽分栏）、`section_column_spacing` / `set_section_column_spacing`、`section_column_separator` / `set_section_column_separator`（栏间距与分隔线）、`set_paragraph_highlight` / `paragraph_highlight` 与 `set_paragraph_baseline` / `paragraph_baseline`（字符高亮 / 上下标）、`paragraph_caps` / `set_paragraph_caps` 与 `paragraph_hidden` / `set_paragraph_hidden`（大小写变体 / 隐藏文字）、`paragraph_styles` / `WordStyleInfo`（文档段落样式列表）、`set_paragraph_shading` / `paragraph_shading` 与 `set_paragraph_borders`（段落底纹 / 边框）、`set_page_border`（页面边框预设）、`footer_page_number` / `set_footer_page_number` / `clear_footer_page_number`（默认页脚 PAGE / NUMPAGES 自动页码域）、`notes` / `insert_footnote` / `insert_endnote` / `set_note_text` / `delete_note`（脚注与尾注引用、内容编辑与删除）、`page_number_format` / `set_page_number_format`、`page_number_start` / `set_page_number_start`、`section_vertical_alignment` / `set_section_vertical_alignment`（页码格式 / 起始编号 / 页面垂直对齐）。每次编辑保存并重新排版。
- **Sheet**：`edit_cell` / `edit_cells`（一步撤销）、`paste_tsv`、`clear_cells`、`fill_selection`（向下 / 向右平铺并翻译相对公式）、`copy_format` / `apply_copied_format` / `clear_copied_format` / `has_copied_format`（格式刷捕获与平铺应用）、`clear_formatting`（清除选区样式并恢复自动数字格式）、`sort_range` / `SortOrder`（按关键列升序 / 降序重排选区行，保留样式并翻译相对公式）、`search_text` / `search_text_case`（跨表格式化文本搜索，大小写可选）、`replace_in_cell` / `replace_in_cell_case` / `replace_all` / `replace_all_case`（文本单元格替换，跳过公式，大小写可选）、`set_hyperlink` / `remove_hyperlink` / `hyperlink_at`（单元格超链接，仅 http / https / mailto）、`add_sheet` / `rename_sheet` / `move_sheet` / `delete_sheet`（工作表管理）、`add_conditional_format` / `remove_conditional_format` / `clear_conditional_formats` / `conditional_rule_count`（cellIs 条件格式增删查）、`merge_cells` / `unmerge_cells`、行列增删、`freeze_panes`、`set_auto_filter` / `auto_filter`（自动筛选范围）、`defined_names` / `define_name` / `delete_name` / `define_range_name`（工作簿 / 工作表命名区域）、`autofit_columns`（自动列宽）、`patch_style(_range)`、`set_number_format(_range)`、引擎 `undo` / `redo`。工具栏状态读 `formatting()`。
- **Slides**：`set_story_lines`（保留各段 run 样式 / 项目符号 / 对齐）、`insert_paragraph_break` / `delete_paragraph_break`（UTF-16 偏移拆分段落 / 合并段落）、`format_story(_range)`（UTF-16 偏移，支持加粗 / 斜体 / 下划线 / 删除线 / 字号 / 颜色 / 上标与下标）、`align_story`、`replace_in_story` / `replace_all`（保留段落对齐 / 项目符号 / run 样式的大小写不敏感替换）、幻灯片增 / 删 / 复制 / 移动、`slide_layouts` / `current_layout` / `set_slide_layout`（版式切换与占位符匹配）、`add_text_box` / `add_shape` / `add_picture`、形状移动 / 缩放 / 填充 / 描边 / 层级（置顶置底与 `arrange_shape_step` 上移下移一层）/ 删除、`shape_geometry` / `shape_adjustments` / `set_shape_adjustments`（预设形状调整参数）、`search_text`（跨页形状文本搜索）、批注 `comments` / `add_slide_comment` / `reply_to_comment` / `set_comment_resolved` / `remove_comment`（主批注与回复）、表格结构 `table_dimensions` / `table_cell_story` / `table_cell_at` 与 `insert_table_row` / `delete_table_row` / `insert_table_column` / `insert_table_column_copy_width` / `delete_table_column`（保留至少一行一列，支持按原列宽复制插入列）、引擎 `undo` / `redo`。
- 格式类型一并 re-export：`StylePatch`、`NumberFormatMutation`、`BorderPatch`、`TextStylePatch` 等，宿主只需依赖本 crate。

### 按页渲染导出（render.rs）

| 函数 | 说明 |
|---|---|
| `render_word_page(doc, page, scale)` | Word 页 → PNG（scale 1.0 = 96 dpi） |
| `render_slide(p, slide, scale)` | 幻灯片 → PNG |
| `render_pdf_page(doc, page, width)` | PDF 页 → PNG（目标像素宽） |
| `render_page(doc, page, RenderOptions)` | 统一分派；`RenderOptions::scale / ::width` |
| `export_pages(doc, dir, options)` | 全部页面导出为 `page-001.png` …，返回路径列表 |

### CSV（csv.rs）与新建（create.rs）

| 函数 | 说明 |
|---|---|
| `read_csv(bytes, has_headers)` / `read_csv_path` | RFC 4180 引号、CRLF、不齐行容忍 |
| `write_csv(table)` | 正确转义的 CSV 字节 |
| `sheet_to_csv(wb, sheet)` | 工作表 used 区域 → CSV（公式已重算、数字格式已应用；> 200 万格拒绝，改用区域导出） |
| `sheet_range_to_csv(wb, sheet, rect)` | 矩形窗口 → CSV，超宽 / 超大表的理解路径 |
| `csv_to_workbook(table, name)` | CSV → 新工作簿 |
| `new_workbook(name)` / `rows_to_workbook` / `tables_to_workbook` | 从行数据新建（多表）；数字 / 布尔自动定型，`=…` 成为公式并在打开时重算，前导零（`007`）保留文本 |

## 宿主集成（danmo-work）

danmo-work 转 Rust 后按路径依赖本 crate（与现有 `danmo-ui` 依赖方式一致）：

```toml
danmo-office = { path = "../danmo-ui/crates/danmo-office" }
```

内置工具封装是宿主的事：每个工具 = 一个函数调用 + 宿主自己的参数 / 结果 JSON。建议映射：

- 文档理解 → `OfficeDocument::open` + `info` / `plain_text` / `sheet_data` / `slides_outline` / `pdf_page_texts` / `find_text`。
- 文档编辑 → `as_*_mut()` 进入引擎方法，批量编辑后 `save_bytes`；是否写回、写到哪由宿主的 SavePolicy 决定（`save_to` 原子替换）。
- 视觉理解（Word / Slides / PDF）→ `render_page` 单页 PNG 交给多模态模型，`export_pages` 批量导出。
- 表格数据（Sheet）→ `sheet_to_csv` / `sheet_range_to_csv` 读取，`read_csv` / `csv_to_workbook` 双向转换；不走渲染。

会话内连续编辑可持有 `OfficeDocument` 复用引擎 undo 栈；无状态工具调用则每次 open → edit → save，一次调用内批量提交。

## 验证

```bash
cargo test -p danmo-office        # 16 个 round-trip 测试：编辑→保存→重开断言、渲染解码、CSV 双向往返
cargo clippy -p danmo-office --all-targets -- -D warnings
```

夹具为 `assets/samples/sample.{docx,xlsx,pptx,pdf}`（`danmo_office::sample_path`）。
