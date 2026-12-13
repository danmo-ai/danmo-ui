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
| `sheet_data(wb, sheet, range, max_cells)` | 单元格 input / display / value，矩形过滤 + 上限截断（`truncated`） |
| `workbook_data(wb, max_cells)` | 全部工作表 |
| `slide_outline(p, i)` / `slides_outline(p)` | 标题 / 正文 / 形状清单（id、geometry、rect、story id 与文本） |
| `Presentation::shape_summaries(slide)` | 单页形状清单 |
| `pdf_page_texts(doc)` | 每页尺寸与提取文本 |
| `pdf_search(doc, query, limit)` | 文本层精确搜索，返回页码 + glyph 区间 + 片段 |
| `find_text(doc, query)` | 任意家族大小写不敏感搜索，命中坐标即各家族编辑 API 的坐标（`TextMatch`） |

### 编辑（re-export 的引擎方法）

- **Word**：`set_paragraph_text`、`format_paragraph`（粗体 / 斜体 / 对齐）、`set_paragraph_style`、`insert_paragraph`、`delete_paragraph`（至少保留一段）。每次编辑保存并重新排版。
- **Sheet**：`edit_cell` / `edit_cells`（一步撤销）、`paste_tsv`、`clear_cells`、`merge_cells` / `unmerge_cells`、行列增删、`freeze_panes`、`patch_style(_range)`、`set_number_format(_range)`、引擎 `undo` / `redo`。工具栏状态读 `formatting()`。
- **Slides**：`set_story_lines`、`format_story(_range)`（UTF-16 偏移）、`align_story`、幻灯片增 / 删 / 复制 / 移动、`add_text_box` / `add_shape` / `add_picture`、形状移动 / 缩放 / 填充 / 描边 / 层级 / 删除、引擎 `undo` / `redo`。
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
