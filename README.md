# Thread Atlas

[简体中文](README.md) · [English](README.en.md)

Thread Atlas 是一个面向 [OpenIDEA](https://github.com/l0ng-ai/openidea) 的 LangGraph 工作流探索器。它把 Python 中的 LangGraph 构图代码解析成一张可交互的“流程线路图”，并提供状态透镜、静态路线演练、结构检查和代码跳转。

- **开发者**：[xgd16](https://github.com/xgd16)
- **界面语言**：简体中文 / English
- **许可证**：MIT

## 主要能力

- **中英文双语**：插件清单、命令菜单、状态栏、说明文档和工具窗口都支持中英文；默认跟随 OpenIDEA 语言，也可在工具窗口右上角即时切换 `EN / 中文`。
- **实时发现工作流**：分析当前 Python 编辑器内容，包括尚未保存的修改和条件分支。
- **跨文件解析**：沿 `from workers import node_fn` 等导入关系读取项目内 Python 文件，定位真正的节点与路由函数。
- **图谱类型**：支持 `StateGraph`、`MessageGraph` 和 `Graph`。
- **构图 API**：识别 `add_node`、`add_edge`、`add_conditional_edges`、`set_entry_point`、`set_finish_point`、`add_sequence` 和 `compile`。
- **循环批量构图**：展开遍历字面量列表、元组或字典 `.items()`（以及 `enumerate`）的 `for` 循环，将循环体内的 `add_node` / `add_edge` 识别为独立节点和边。
- **条件分支**：支持 `path_map` 字典、目标列表、`Send`/`Command(goto=...)`，也可以从 `Literal[...]` 返回类型或 `return "node"` 推断目标。
- **状态 Schema**：解析 `TypedDict`、`dataclass`、`MessagesState` 和 Pydantic 风格模型，包括继承、默认值、`Annotated[type, reducer]`。
- **状态读写分析**：对解析到的节点函数执行轻量的静态访问分析，识别 `state["field"]`、`state.get("field")`、`state.field` 以及返回值/更新字典中的字段。
- **交互式画布**：拖拽节点、平移/缩放、分层自动布局、聚焦模式、节点类型筛选和搜索。
- **状态透镜**：选择一个状态字段后，只突出读取或写入该字段的节点与相关边。
- **路线演练**：不执行 Python，只按图结构从 Start 手动选择条件分支并前进/后退，用于检查可达路径和回环。
- **结构检查**：报告不可达节点、死路、缺少入口、未知目标、动态分支、外部 callable 和闲置状态字段。
- **焦点剖面**：查看节点 callable、docstring、定义文件/行号、邻接关系、状态读写和备注。
- **导出**：保存为 SVG、2× PNG 或可移植分析 JSON。
- **主题适配**：自动跟随 OpenIDEA 的浅色/深色主题，支持键盘焦点和 `prefers-reduced-motion`。

## 截图与视觉方向

![Thread Atlas 浅色界面](media/preview-light.png)

![Thread Atlas 深色界面](media/preview-dark.png)

界面采用“蓝图制图室 / 线路图”的视觉概念：

- 冷雾色底，青绿主线，琥珀条件分支，玫红回环；
- 横向或纵向自适应布局，节点是带编号、类型图形和状态读写摘要的“站牌”；
- 条件边使用带分支标签的虚线弧，回边从侧边绕行；
- 右侧为焦点/状态/检查三页剖面，底部为路线演练；
- 浅色与深色均使用独立调色板。

## 安装与开发

### 环境

- OpenIDEA `0.1.63`（插件 API `1.26`）
- Rust `1.101.0`（项目内 `rust-toolchain.toml` 已固定）
- `wasm32-wasip2` target
- `openidea-plugin 0.1.63`

### 获取源码

```sh
git clone https://github.com/xgd16/thread-atlas.git
cd thread-atlas
```

### 安装插件工具

```sh
cargo install --locked --git https://github.com/l0ng-ai/openidea \
  --tag v0.1.63 ide-host --bin openidea-plugin
```

如果本机已经安装 `0.1.63`，可以跳过。

### 构建、测试与链接

```sh
cargo test
openidea-plugin build
openidea-plugin check
openidea-plugin link
```

`openidea-plugin link` 会把当前目录写入 OpenIDEA 的链接插件列表。然后：

1. 打开 **设置 › 插件**；
2. 在“为开发而链接”中找到 **Thread Atlas**；
3. 点击 **查看权限…** 并允许 `editor.read`、`project.read`；
4. 打开 `samples/support_studio.py`；
5. 执行 **用 Thread Atlas 查看 LangGraph 工作流图谱**，或点击状态栏的 **LangGraph 图谱**。

每次修改后运行 `openidea-plugin build`，再从磁盘重新加载插件。

### 直接从源码目录安装

在 OpenIDEA 的 **设置 › 插件** 齿轮菜单中选择 **从磁盘安装插件…**，选择本目录即可。也可以先打包：

```sh
openidea-plugin pack . --out dist/xgd16.thread-atlas-0.1.2.oiplugin
```

`dist/` 下的构建产物（`plugin.wasm`、`.oiplugin` 包）不会提交到仓库，已在 `.gitignore` 中忽略。

也可以直接下载 GitHub Releases 中的 `.oiplugin` 附件安装。

### 自动发布

仓库包含 [`.github/workflows/release.yml`](.github/workflows/release.yml)。在 GitHub 上发布 Release（Publish release）时，它会自动：

1. 检出对应 tag，安装 Rust 工具链与 `openidea-plugin 0.1.63`；
2. 运行 `cargo test`、`node --check`、`openidea-plugin build` 与 `openidea-plugin check`；
3. 校验 tag 与 `plugin.toml` 中的版本一致（tag 为 `v<version>`，例如 `v0.1.2`）；
4. 使用仓库 Secret `OPENIDEA_SIGNING_KEY` 中的发布者密钥为插件包签名（写入 `SIGNATURE.json`）；
5. 生成 `<id>-<version>.oiplugin` 与 `SHA256SUMS`，并上传到该 Release。

也可以在 Actions 页手动运行 **Release** 工作流并填写已存在的 tag，为旧版本补打包。

## 使用

### 打开探索器

- 状态栏：点击右下角的 **LangGraph 图谱**；
- 命令面板：执行 **用 Thread Atlas 查看 LangGraph 工作流图谱**；
- Python 编辑器右键菜单：**用 Thread Atlas 查看 LangGraph 工作流图谱**；
- 项目视图右键 Python 文件：**用 Thread Atlas 查看 LangGraph 工作流图谱**；
- 默认快捷键：macOS `⌘⌥G`，Windows/Linux `Ctrl+Alt+G`。

探索器会轮询当前窗口的活动编辑器，所以切换 Python 标签页或继续输入时会自动更新。同一张图的结构不变时，缩放、平移、手动拖拽位置和当前选中节点会被保留。

### 画布

| 操作 | 效果 |
|---|---|
| 拖拽节点 | 手动调整节点位置 |
| 拖拽空白 | 平移画布 |
| 滚轮 | 围绕指针缩放 |
| 重排 | 重新计算分层布局 |
| 适配 | 把全图放回视口 |
| 聚焦 | 只保留所选节点和一跳邻居 |
| 点击节点 | 打开焦点剖面 |
| 双击节点 / “跳到函数定义” | 在 OpenIDEA 中打开对应文件与行 |
| `⌘F` / `Ctrl+F` | 聚焦搜索框 |
| `Enter`（搜索框） | 跳到下一个匹配节点 |
| `Esc` | 清除搜索、菜单或选择 |

### 状态透镜

打开 **状态** 页签，点击任意字段的 **状态透镜**：

- 读取该字段的节点使用靛蓝描边；
- 写入该字段的节点使用琥珀描边；
- 其余节点和相关边会淡化；
- 再次点击或按 **清除状态透镜** 恢复全图。

该功能基于静态源码扫描，适合快速定位状态读写位置；它不会替代 Python 运行时分析。

### 路线演练

底部“路线演练”是一个不执行代码的图遍历工具：

1. 点击 **开始**；
2. 只有一条出边时点击 **前进一步**；
3. 有多条条件边时，从按钮中选择一个分支；
4. 用 **后退** 或点击路线节点回到任意前一步；
5. 点击 **重置** 回到入口。

演练路线会用玫红色高亮，但它只表示“如果选择这条分支”，不代表真实运行时判断。

### 导出

- **SVG**：可缩放的矢量图，适合文档；
- **PNG**：2× 画布，适合分享；
- **JSON**：完整的静态分析结果，适合调试解析器或二次处理。

导出通过 OpenIDEA 的 `saveFile` 对话框完成，插件不会自行决定保存路径。

## 支持的 LangGraph 模式

### 图与节点

```python
graph = StateGraph(State)
graph.add_node("agent", agent_node)
graph.add_node("tools", ToolNode(tools))
graph.add_node("helper", action=helper_node)
```

也支持：

- `MessageGraph()`
- `Graph(state_schema=State)`
- `add_sequence([first, second, ("third", third_fn)])`
- 只有 callable 的 `add_node(my_node)`，节点名取 callable 的尾名

### 直接边与起止点

```python
graph.add_edge(START, "agent")
graph.add_edge("tools", "agent")
graph.add_edge("agent", END)
graph.set_entry_point("agent")
graph.set_finish_point("agent")
```

`"__start__"` / `"__end__"` 也会映射到 Start / End。

### 条件边

```python
graph.add_conditional_edges(
    "agent",
    should_continue,
    {
        "continue": "tools",
        "finish": END,
    },
)
```

省略 `path_map` 时，Thread Atlas 会尝试：

- 从 router 的返回类型中读取 `Literal["tool", "done"]`；
- 从 router 函数体的 `return "tool"` / `return "done"` 中推断；
- 若仍无法确定，就显示一个标有 `runtime target` 的动态节点。

### 状态

```python
class State(TypedDict):
    messages: Annotated[list[BaseMessage], add_messages]
    query: str
```

支持继承已有状态类，以及：

```python
@dataclass
class Draft:
    topic: str
    score: int = 0
```

`class State(MessagesState)` 和 `MessageGraph()` 会带内建的 `messages` 字段与 `add_messages` reducer。

### 循环批量添加节点与边

解析器会展开遍历字面量集合的 `for` 循环，把循环体中的构图调用还原为逐个节点与边：

```python
for name, fn in [("seed", seed), ("revise", revise), ("drop", drop)]:
    b.add_node(name, fn)
```

也支持元组列表、集合、`{"seed": seed, "revise": revise}.items()`、`enumerate(...)`，以及循环内调用 `add_edge(source, target)` 或 `add_conditional_edges`。模块顶层定义的常量列表或字典也会被解析。

### 多文件解析

```python
from workers import researcher, writer

graph = StateGraph(State)
graph.add_node("researcher", researcher)
graph.add_node("writer", writer)
```

解析器会在项目根目录和当前文件目录下查找 `workers.py` 或 `workers/__init__.py`，并递归解析包内 re-export。节点源码位置与函数体会绑定到实际文件。

## 权限

Thread Atlas 只申请两个低风险能力：

| 能力 | 用途 |
|---|---|
| `editor.read` | 读取当前编辑器的未保存文本、路径和语言 |
| `project.read` | 读取打开项目中的 Python 导入目标，并允许跳转到项目文件 |

没有：

- `process:*`：不执行 Python 或外部程序；
- `net:*`：不访问网络；
- `project.write` / `fs.write:*`：不修改项目文件；
- `clipboard`：不读写剪贴板；
- `secrets`：不保存任何凭据。

## 诊断准确性边界

Thread Atlas 的解析器是面向 LangGraph 构图代码的轻量结构化解析器，不依赖 Python 运行时：

- 支持常见字面量、函数调用、导入、继承、简单局部变量引用；
- 对动态拼接的节点名、运行时生成的路由图、变量重绑定等情况可能只能给出动态节点或提示；
- 节点读写字段分析基于源码模式匹配，可能把同名键误判为状态写入；
- “路线演练”是静态图遍历，不解释 router 函数条件，也不执行 LangGraph。

这些边界会在界面中以备注或结构检查项呈现，而不是假装成运行时结果。

## 项目结构

```text
thread-atlas/
├─ plugin.toml                  # OpenIDEA 清单、权限、贡献点
├─ locales/zh-CN.json           # 清单命令、状态栏与权限说明的中文翻译
├─ Cargo.toml / Cargo.lock      # WASM 插件项目
├─ rust-toolchain.toml          # 固定 Rust 1.101.0 与 wasm32-wasip2
├─ src/
│  ├─ lib.rs                    # 插件命令、视图消息、代码跳转、MockHost 测试
│  ├─ model.rs                  # 序列化给网页的分析模型
│  └─ parser.rs                 # LangGraph 静态解析器、跨文件解析、诊断
├─ web/
│  ├─ index.html                # 工具窗口结构与无障碍标注
│  ├─ i18n.js                   # 工具窗口的中英文词典与语言规范化
│  ├─ app.css                   # 蓝图主题、浅深色、响应式
│  └─ app.js                    # 布局、交互、语言切换、搜索、状态透镜、演练、导出
├─ icons/                       # 插件图标与命令/视图图标
├─ media/                       # 浅色/深色界面预览
├─ samples/                     # 原创 LangGraph 示例
├─ examples/dump_analysis.rs    # 本地调试解析器输出的工具
└─ dist/                        # 构建产物（已忽略，运行 openidea-plugin build 生成）
```

## 测试

```sh
cargo test
node --check web/i18n.js
node --check web/app.js
openidea-plugin check
```

当前测试覆盖：

- 状态字段、reducer、默认值与继承；
- 节点、直接边、条件边和 `compile()`；
- `Literal[...]` 路由推断；
- `MessageGraph`、`set_entry_point`、`set_finish_point`；
- `dataclass` + `add_sequence`；
- 多文件 import 解析与源码位置；
- 字面量 `for` 循环展开（节点、边与字典 `.items()`）；
- 中英文界面、节点说明、诊断消息与宿主语言切换；
- MockHost 下的视图消息分析与项目文件跳转边界。

调试解析器输出：

```sh
cargo run --example dump_analysis -- samples/support_studio.py
cargo run --example dump_analysis -- samples/multi_file/main.py samples/multi_file
```

## 发布到 OpenIDEA 市场

插件以发布者 `xgd16` 发布，清单中的插件 id 为 `xgd16.thread-atlas`。发布流程遵循 OpenIDEA 的[打包与签名](https://openidea.sh/zh/plugins/publishing/packaging)与[发布到市场](https://openidea.sh/zh/plugins/publishing/marketplace)文档：

1. **发布者密钥**：密钥文件 `xgd16.key` 由 `openidea-plugin keygen` 生成，只保存在本地和 GitHub 仓库的 `OPENIDEA_SIGNING_KEY` Secret 中，绝不提交到仓库。公钥记录在社区登记仓库的 `publishers/xgd16.toml` 中。
2. **构建与签名**：

   ```sh
   openidea-plugin build
   openidea-plugin pack . --key xgd16.key --publisher xgd16
   shasum -a 256 xgd16.thread-atlas-0.1.2.oiplugin
   ```

3. **自动发布**：发布 `v<version>` 的 GitHub Release 后，`.github/workflows/release.yml` 会自动构建、使用 `OPENIDEA_SIGNING_KEY` 签名，并上传 `xgd16.thread-atlas-<version>.oiplugin` 与 `SHA256SUMS`。
4. **上架登记**：向 [`l0ng-ai/openidea-plugins`](https://github.com/l0ng-ai/openidea-plugins) 提交 Pull Request，包含 `publishers/xgd16.toml`（首次）和 `plugins/xgd16.thread-atlas.toml`：

   ```toml
   repository = "https://github.com/xgd16/thread-atlas"

   [[versions]]
   version = "0.1.2"
   package = "https://github.com/xgd16/thread-atlas/releases/download/v0.1.2/xgd16.thread-atlas-0.1.2.oiplugin"
   sha256 = "<sha-256 of the package file>"
   ```

   发布新版本时在 `[[versions]]` 中追加新版本并重新提交 PR。

## 后续路线

- 导入 LangGraph Platform 导出的运行轨迹，与静态图叠加；
- 读取 `flywheel`/平台 API 的 checkpoint，展示状态快照；
- 支持更多动态路由模式，如自定义 reducer 与运行时注册节点；
- 多图引用、子图折叠和跨文件 graph composition；
- 可选的运行时调试桥（仍将通过显式 `process:` 授权并保持默认关闭）。

## License

[MIT](LICENSE)
