# WhichKey: 配置驱动的序列快捷键

## Context

现在 jj-bond 的按键绑定散落在各视图的 `.on_key(...)` / `.on_key_with(...)` 闭包里，而 `templates/keymap.toml` 里的 16 个页签（`global`、`log-history`、…）只用于帮助页展示，两处容易漂移。同时没有多键序列（yazi 的 `g g`），用户也无法改键。

目标：一张配置表（`config.toml` 的 `[keymap.<mode>]`）+ 一个 `WhichKey` 状态机 + 前缀浮层；命令名用已有的 `usage-rs` 解析，运行期校验。

本轮范围（已确认）：

- 做：机制 + 命令表（一次登记全部动作）+ 全局键与少量序列的迁移。
- 不做：各视图单键的大迁移；帮助页仍读 `templates/keymap.toml`。
- ratzgo 不改。

## 已确认的决策

| 项 | 结论 |
|---|---|
| 拦截点 | 根节点包一层 `WhichKeyLayer`（仿 `FilterKey`） |
| 序列键 | 只有 `KeyEventKind::Press` 参与匹配 |
| 前缀提示 | yazi 风格浮层，按模式分组；出现时吞掉所在区域点击并取消序列 |
| 取消 | 无超时；不匹配的键或 `<Esc>` 清空 |
| 冲突 | 加载期校验（同 `on` 在不同模式间必须唯一）+ 运行期按位序兜底 |
| 配置 | 并进 `config.toml`；用户写了的模式整块覆盖，其余用内置默认 |
| run | 单一字符串（`run = "scroll history -3"`），shlex 分词 |
| 校验时机 | 运行期（按下才校验），不做启动自检 |
| 步长 | 带符号整数（`allow_negative_numbers`） |
| 位置 | 全部在 jj-bond |

## Approach

### 1. 状态机：`src/keymap/mod.rs`

```rust
#[bitflags]
#[derive(Debug, Copy, Clone, PartialEq, Eq)]
#[repr(u16)]
pub enum Mode { Global = 1 << 0, LogHistory = 1 << 1, /* …共 16 个 */ }

pub struct Keymap { pub on: Vec<KeyEvent>, pub run: String, pub desc: String }

pub struct WhichKey<const N: usize> {
    current: Vec<KeyEvent>,        // 已按下的前缀
    maps: [Vec<Keymap>; N],        // 位序 → 该模式的表，N 由调用方给（= `Mode::COUNT`）
    active: BitFlags<Mode>,        // 每帧由 view() 重算
}

/// 具体化：模式数量不进类型签名里的魔法数字。
pub type WhichKeyState = WhichKey<{ Mode::COUNT }>;

pub enum Fed {
    Ignored,                       // 与前缀无关，透传给组件树
    Advance,                       // 前缀命中
    Matched(Command),              // 全序列命中（已 shlex + usage 解析）
    Rejected(String),              // 命中了前缀但这一键走不通（或 Esc），带提示文本
}
```

`Mode::COUNT` 是 `Mode` 的位数（`u16` 的 16 位），模式在位图里的位置即 `maps` 的下标；`maps` 用 `std::array::from_fn(|_| Vec::new())` 构造（`[Vec::new(); N]` 要求 `Copy`，不能直接用）。`WhichKey` 本身不依赖 16 这个数字。

`feed(key)` 的判定顺序：只接受 `Press`；把 `key` 接到 `current` 上，在**激活模式**的 `on` 里找：全等 → `Matched`（清空）；前缀命中 → `Advance`（push）；都不中且 `current` 为空 → `Ignored`；都不中且 `current` 非空 → `Rejected`（清空）。同一条 `run` 命中多个模式时按位序取第一个（加载期已保证不重复）。

配一个 `format_key(&KeyEvent) -> String`（`<Esc>` / `<C-d>` / `G`）用于浮层与错误提示，和解析器互为逆运算。

### 2. 配置：`src/config.rs`

```toml
[[keymap.global]]
on = "1"
run = "tab select log"
desc = "select Log tab"

[[keymap.global]]
on = ["g", "g"]
run = "scroll history -1000"
desc = "Go to top"
```

- `on` 接受字符串或字符串数组（单键可简写）。
- `Config` 增字段 `keymap: Keymaps`；`Default` 从 `include_str!("../templates/keymaps.toml")` 解析。
- 合并规则：用户 `keymap` 里出现的模式**整块替换**默认，未出现的沿用默认。
- 加载后做一次冲突校验（同 `on` 出现在两个可同时激活的模式 → `ratzgo::log::error` 并保留先出现的）。

### 3. run 解析：`src/keymap/run.rs`（usage-rs）

```rust
#[derive(Debug, usage_rs::Cli)]
#[usage(bin = "run")]
pub struct Run { #[usage(subcommand)] pub cmd: Command }

#[derive(Debug, usage_rs::Subcommands)]
pub enum Command { Quit, Help, Tab(TabArgs), Scroll(ScrollArgs), /* … */ }

#[derive(Debug, usage_rs::Cli)]
pub struct ScrollArgs {
    #[usage(value_enum)] pub pane: Pane,
    #[usage(allow_negative_numbers)] pub n: i16,
}

#[derive(Debug, usage_rs::ValueEnum)]
pub enum Pane { History, Show, Diff, HDiff, FileList, FileTree, /* … */ }
```

`Command::parse(run: &str) -> Result<Command, String>`：`shlex::split` 分词 → `Run::parse_from` → 错误转成人话（带原始 `run` 文本）。

### 4. 接线：`src/ui/view/root.rs` + 新组件

- `State` 增 `which_key: ThinCell<WhichKeyState>`（`thin_cell::unsync::ThinCell`，与 `hint::State` 的 `fetching`/`pushing` 同一套：克隆即共享，`borrow()` 直接拿到 `&mut T`）。组件树每帧重建，状态必须挂在这里；根节点的 `handle_terminal_event` 对每个按键都会重建，所以浮层不用额外消息也能重绘。
- `src/ui/components/which_key.rs`：
    - `WhichKeyLayer<'a, Message>`：`Component` 包装器，仿 `FilterKey`（`ratzgo/src/component/filter_key.rs`）转发 `activity/area/set_area/handle_mouse/handle_paste/adapt`；`handle_key` 里 `which_key.borrow_mut().feed(key)`：`Ignored` → 交给 inner，其余 → 返回 `Message::WhichKey(...)`。
    - `which_key_popup`：`activity() = false`，从共享状态读 `current` 与候选，渲染带分组标题的边框列表，宽度取最长行、高度取行数，定位在底栏上方（左下角）。
- `root::view`：先算模式位（`nav_tab` + `log_layout` + `log_focus` + 各 modal 是否为 `Some`），写进共享状态；`stack!` 末尾追加浮层；整棵树外面套 `WhichKeyLayer`（`.filter_key(|k| !k.is_release())` 保留在其内层）。
- `root::update` 增分支：`Run(cmd)` → `keymap::run::dispatch(cmd, &state.main)` → `ctx.queue().push(msg)`；`Invalid { run, error }` → `ratzgo::log::error("keymap", …)`（走现有通知栏）；`Advance` / `Rejected` 只更新提示。
- `dispatch` 需要状态的动作（`change edit`、`change abandon`、`confirm yes` 等）在这里读 `log_history_state.hovered()`、当前 modal 等；取不到就返回 `None`。

## 命令清单（一次登记，本轮只绑一小部分键）

| 命令 | 参数 | 落地 |
|---|---|---|
| `quit` | — | `Message::Exit` |
| `help` | — | `Message::Help(HelpMsg::Open)` |
| `tab select <log/bookmarks/tags/operations>` | ValueEnum | `NavMsg::TabSelect` |
| `tab prev` / `tab next` | — | `NavMsg::TabPrev/TabNext` |
| `layout <history/files/diff/history-files/files-diff>` | ValueEnum → `LogLayout` | `LogMsg::Layout` |
| `reset-mode` | — | `LogMsg::ResetMode` |
| `files view <list/tree>` | ValueEnum | `LogMsg::FilesViewSelect` |
| `files tree <open/close>` | ValueEnum | `LogMsg::FileTreeOpen/FileTreeClose` |
| `scroll <pane> <n>` | pane ValueEnum + `i16` | `ScrollHistory/Show/Diff/HDiff/FileList/FileTree/TagList/BookmarkList/RebaseList/Remotes/Unsync`、`OpMsg::Scroll`、`HelpMsg::Scroll` |
| `change <new/edit/desc/abandon/squash/split/duplicate/rebase/yank>` | ValueEnum，id 取当前 hover | `LogMsg::*` |
| `undo` / `redo` / `fetch` / `push` / `paste` / `unyank` | — | `LogMsg::*` |
| `list <tag/bookmark/rebase> <open/close/create/back/select>` | 两个 ValueEnum | `LogMsg::*List*` |
| `confirm <yes/no>` | ValueEnum | 当前 modal 的 `*Confirm(bool)` |
| `bookmark <open/close/view-history/track/untrack/delete>` | ValueEnum | `BookmarksMsg::*` |
| `tag <open/close/view-history/track/untrack/delete/push>` | ValueEnum | `TagsMsg::*` |
| `remotes scroll <n>` | `i16` | `ScrollRemotes`（bookmarks / tags） |
| `help-page <scroll/select/close>` | ValueEnum | `HelpMsg::*` |

写 `dispatch` 时对着 `src/ui/message.rs` 逐个补齐，`match` 穷尽即可保证不漏。

## 内置默认键位（本轮迁移范围）

`templates/keymaps.toml` 只写 `global` 与几条序列：

```toml
[[global]]
on = "1"
run = "tab select log"
desc = "select Log tab"
# … 2/3/4、H、L、q、?

[[global]]
on = ["g", "h"]
run = "layout history"
desc = "layout: history"

[[global]]
on = ["g", "d"]
run = "layout files-diff"
desc = "layout: files | diff"

[[global]]
on = ["g", "g"]
run = "scroll history -1000"
desc = "log history: top"
```

`root.rs` 里对应那 7 条 `.on_key(...)` 随之删除（其余视图的 `on_key` 一律保留）。

## Files to modify

| 文件 | 改动 |
|---|---|
| `Cargo.toml` | `+ shlex = "2"`（已在 `Cargo.lock` 里，只是提升为直接依赖） |
| `src/lib.rs` | 注册 `pub mod keymap;`、`components` 加 `mod which_key;` |
| `src/keymap/mod.rs`（新） | `Mode` / `Keymap` / `WhichKey` / `Fed` / `format_key` |
| `src/keymap/run.rs`（新） | usage-rs 的 `Run` / `Command` / 参数结构 / `dispatch` |
| `src/config.rs` | `keymap: Keymaps` 字段、TOML 形状、`Default` 走内置默认、按模式替换、冲突校验 |
| `templates/keymaps.toml`（新） | 内置默认键位 |
| `src/ui/state.rs` | `State.which_key: ThinCell<WhichKeyState>` |
| `src/ui/message.rs` | `Message::WhichKey(WhichKeyMsg)`、`WhichKeyMsg::{Advance, Run, Invalid, Rejected}` |
| `src/ui/components/which_key.rs`（新） | `WhichKeyLayer` + 浮层 |
| `src/ui/view/root.rs` | 模式位、套层、浮层、`update` 分支、删掉 7 条全局 `on_key` |

## Reuse

- `usage-rs` 已是依赖：`src/cli.rs:14` 的 `#[derive(usage_rs::Cli)]` 就是同一套 derive（`Cli` / `Subcommands` / `ValueEnum`）。
- `enumflags2` 位图范式：`src/ui/view/log/layout.rs:5` 的 `LogLayout(BitFlags<LogLayoutFlag>)`。
- 包层范式：`ratzgo/src/component/filter_key.rs`（`FilterKey` 已在 `root.rs` 用）。
- 共享可变状态范式：`thin_cell::unsync::ThinCell`（`hint::State` 的 `fetching`/`pushing`；`ThinCell::new` + `Clone` 共享 + `borrow()` 拿 `&mut T`，不做运行期借用计数）、`Rc<Cell<Rect>>` 区域。
- 错误呈现：`ratzgo::log::error(target, text)` → `src/ui/view/notification.rs` 的浮窗。
- 浮层布局与样式：`ratzgo::component::{block, paragraph}`、`BorderType::Rounded`（与 `components/modal.rs` 一致）。

## Steps

- [x] 1. `Cargo.toml` 加 `shlex`；`src/lib.rs` 注册新模块（先放空壳，保证 `cargo check` 通过）。
- [x] 2. `src/keymap/mod.rs`：`Mode` 位 + `Mode::COUNT`、`Keymap`、`WhichKey<const N>`（配 `WhichKeyState` 别名）与 `feed`、`format_key`；配单测（全等 / 前缀 / 落空 / Esc / 多模式位序）。
- [x] 3. `src/config.rs`：`[[keymap.<mode>]]` 反序列化、`Default` 读 `templates/keymaps.toml`、按模式替换、冲突校验；先只填 `global`，确保能加载。
- [x] 4. `src/ui/message.rs` + `src/ui/state.rs`：`WhichKeyMsg`、`State.which_key: ThinCell<WhichKeyState>`。
- [ ] 5. `src/ui/components/which_key.rs`：`WhichKeyLayer`（先只有 `Ignored` 透传，行为等价于现状），接入 `root::view`；跑一遍现有交互确认无回归。
- [x] 6. `src/keymap/run.rs`：`Run`/`Command`/参数结构，`Command::parse`；单测覆盖 `scroll history -3`、`tab select log`、未知命令、参数越界。
- [x] 7. `dispatch(cmd, &MainState)`：按命令清单逐条落地（可分批提交，`match` 穷尽靠编译器兜底）。
- [x] 8. 浮层：候选分组、边框、定位、空序列时隐藏；点击 → 清空序列。
- [x] 9. `templates/keymaps.toml` 填入 `global` 7 条 + `g h`/`g d`/`g g`；删掉 `root.rs` 对应的 `on_key`。
- [x] 10. 收尾：`cargo fmt`、`cargo clippy --all-targets`、`cargo check --all-targets`；按下面的手测清单过一遍。

## Verification

单测（`cargo test --lib keymap`）：

- `feed` 状态机：`g` → `Advance`；`g`+`g` → `Matched`；`g`+`x` → `Rejected`；空序列按 `q` → `Ignored`；`Esc` 清空；两个模式都绑了同键 → 按位序取前者。
- `Command::parse`：合法（`scroll history -3`、`tab select log`、`quit`）与非法（`scroll hsitory 3`、空串、多余参数）各一例，错误文本应包含原始 `run`。
- 配置合并：用户只写 `global` 时其余模式等于默认；写了 `log-history` 则被整块替换。

手测（`cargo run`）：

1. 按 `1`–`4` / `H` / `L` / `q` / `?`：与改动前行为一致（现在由 keymap 派发）。
2. 按 `g` → 左下浮层列出 `g h` / `g d` / `g g`；再按 `h` → 布局切到 history，浮层消失。
3. 按 `g` 后按 `Esc` → 浮层消失、无其它动作；按 `g` 后按 `j` → 浮层消失且 `j` 不落到面板。
4. 浮层打开时点它盖住的地方 → 浮层消失、下面的面板不响应。
5. 在 `~/.config/jj-bond/config.toml` 写一条 `run = "scroll hsitory -3"` 绑到 `z`，按 `z` → 通知栏出现解析错误；其余键不受影响。
6. 删掉配置里的 `keymap` → 全部回落到内置默认。

## Notes / risks

- 组件树每帧重建（`root::view` 返回新树），所以 `WhichKey` 必须挂在 `State`；`handle_terminal_event` 对按键总是重建，浮层不必依赖消息才能刷新。
- `stack!` 的鼠标语义是「最上层且区域命中的组件独占」，浮层因此会吞掉点击——已确认接受，并顺手用它取消序列。
- `usage-rs` 的 `parse_from` 是否需要把 `bin` 名当 `argv[0]` 尚未验证；写第 6 步前先看 crate 的 conformance 用例，必要时补一个 `"run"` 前缀。
- `Command` 进入 `Message` 需要 `Debug`：derive 时确认 `usage_rs` 是否已生成，没有就手写。
- 帮助页本轮不迁移；`templates/keymap.toml` 原样保留，等单键全部搬完再合并成一份。
