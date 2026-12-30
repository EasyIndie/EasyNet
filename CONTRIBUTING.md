# 贡献指南

感谢你考虑为 EasyNet 做贡献！本项目开源，欢迎各种形式的参与——
问题报告、功能建议、文档改进、代码提交。

参与前请阅读我们的[行为准则](CODE_OF_CONDUCT.md)。

---

## 目录

- [如何提交问题](#如何提交问题)
- [缺陷修复流程](#缺陷修复流程)
- [功能开发流程](#功能开发流程)
- [开发环境搭建](#开发环境搭建)
- [运行测试](#运行测试)
- [编写测试](#编写测试)
- [代码规范](#代码规范)
- [Pull Request 流程](#pull-request-流程)
- [代码审查检查清单](#代码审查检查清单)
- [发布流程](#发布流程)

---

## 如何提交问题

任何人都可以提 Issue。创建时请选择合适的模板：

- **问题报告** — 功能表现与预期不符。请附上你的运行环境、EasyNet 版本、复现步骤和相关日志。
- **功能建议** — 新协议、部署选项或改进。描述你想解决的问题和你的方案。
- **疑问** — 对项目使用有疑问时，用普通 Issue 并打上 `question` 标签。

### 提交之后

维护者会在 **48 小时** 内分类处理。可能会打上标签（`bug`、`enhancement`、`question` 等）或要求补充信息。
如果 Issue 缺乏关键信息且 **14 天** 内没有回应，可能会被关闭。

---

## 缺陷修复流程

1. **报告** — 使用模板提交问题报告
2. **分类** — 维护者确认缺陷并评定严重程度（严重=立即修复，一般=下个补丁版本）
3. **认领** — 在 Issue 下回复「我来处理」以避免重复劳动
4. **分支** — 基于 `main` 创建分支：`git checkout -b fix/简短描述`
5. **修复与测试** — 实现修复并添加覆盖该缺陷的回归测试
6. **PR** — 提交 Pull Request，描述中**必须**包含 `Fixes #123` 关联 Issue
7. **审查** — 维护者审查修复
8. **合并** — 修复合入 `main`，随下一个补丁版本发布

### 缺陷修复 PR 要求

- PR 标题格式：`fix: 简短描述`（例如：`fix: sing-box 客户端 DNS 解析器`）
- 必须关联 Issue：PR 描述中写 `Fixes #123`
- 必须包含回归测试，证明缺陷已修复且不会复现
- 所有已有测试必须通过

---

## 功能开发流程

1. **建议** — 先提交功能建议 Issue 讨论方案，待维护者打上 `enhancement` 标签后再开始编码
2. **分支** — 基于 `main` 创建分支：`git checkout -b feature/简短描述`
3. **实现** — 编写代码、测试和文档（新增协议需包含下方列出的 6 个脚本文件）
4. **PR** — 提交 Pull Request 并关联功能建议 Issue
5. **审查与合并** — 维护者审查后合入 `main`，随下一个次版本发布

### 新增协议的 PR 必须包含

```
server/protocols/<名称>/
├── manifest.sh              # 模块声明（MANIFEST_VERSION、MODULE_ 系列变量）
├── deploy.sh                # 部署脚本
├── export.sh                # 配置导出为 metadata
├── uninstall.sh             # 卸载脚本
├── render_clash.sh          # Clash YAML 输出（推荐）
├── render_singbox.jq        # sing-box JSON 输出（推荐）
tests/test_<名称>_*.bats     # 对应的测试文件
docs/                        # 按需更新 deployment.md、clients.md 等
```

新增或修改协议后，可运行文档生成器同步协议支持表：

```bash
bash docs/generate-protocol-table.sh --update
```

非协议变更（订阅系统、Edge Gateway、CI、文档等）按变更范围自行判断需要包含的内容。

---

## 开发环境搭建

EasyNet 是纯 Bash 项目，无需编译。

### 前置依赖

```bash
# 安装测试依赖
# Debian / Ubuntu：
sudo apt-get install -y jq ripgrep

# macOS：
brew install jq ripgrep
```

### 克隆

```bash
git clone https://github.com/EasyIndie/EasyNet.git
cd EasyNet
```

### 跨平台开发环境配置

项目包含 `.gitattributes` 和 `.editorconfig`，提交代码时自动将换行符统一为 **LF**。
不同平台需额外注意以下几点：

#### Windows (WSL)

WSL 的 drvfs（`/mnt/c/` 跨文件系统）可能无法正确追踪可执行权限，
导致 `git status` 中出现大量非预期的 mode 变更（`100755 → 100644`）。

**推荐做法**：在 WSL 的 `/etc/wsl.conf` 中添加 `metadata` 选项：

```ini
[automount]
options = "metadata,umask=22,fmask=11"
```

保存后重启 WSL（`wsl --shutdown` 再重新打开），
重新克隆仓库即可正确保留可执行权限。
这是解决 Windows 下 `.sh` 文件 mode 问题的最彻底方案。

如果无法配置 `wsl.conf`，则需避免使用 `git add -A` / `git add .`，
改用显式指定文件路径的方式提交，例如：

```bash
git add server/protocols/xray-reality/deploy.sh
git add --chmod=+x server/protocols/xray-reality/deploy.sh  # 修复可执行位
```

#### macOS

macOS 原生支持 Unix 权限，通常无需额外配置。
如果遇到换行符问题，确认 `git config core.autocrlf` 为 `input`：

```bash
git config core.autocrlf input
```

#### Linux

无需额外配置。`.gitattributes` 会自动处理换行符一致性。
CI 中会检查所有 `.sh` 文件的 git mode 是否为 `100755`。

---

## 运行测试

### 日常迭代

1. 从更新后的 `main` 创建短期分支。先写能复现问题的最小测试。共享 UI 在修改前后都运行 `python3 tools/iterate.py ui`，布局变动还要验证多视口和实际设备。
2. 用 `python3 tools/iterate.py --plan` 预览，去掉 `--plan` 执行。默认从当前分支与本地 main 的共同祖先算起，包含未提交和未忽略的新文件。需要对比远端时先 fetch，再传 `--base origin/main`。已经合并的提交用显式范围或 `--base HEAD~1`。
3. 开发中按需运行 `python3 tools/iterate.py ci release`、`python3 tools/iterate.py core` 或 `EASYNET_TEST_JOBS=4 python3 tools/iterate.py server`。迭代命令默认最多并行 4 个 Bats 文件，设置 `EASYNET_TEST_JOBS=1` 可串行排查。每步打印耗时并在失败时停止。纯文档默认只查差异和版本。在 Mac 上，自动选取范围时修改 core 也会检查 macOS 宿主。仅传 core 时只检查核心库。CI 将宿主检查放在 macOS Rust 任务中，共用构建目录，单独记录步骤耗时。平台编译、真客户端、设备和 VPS 验收要按变更风险另做，不能从快速检查推断通过。
4. 提交前检查 diff、测试和用户可见变更日志。合并后按提交 SHA 查询 `gh run list --commit "$(git rev-parse HEAD)"`。运行 `python3 tools/ci_timing.py RUN_ID` 对比排队、执行与最慢步骤。重试后 `reused` 表示沿用先前结果，追加 `--attempt 1` 可查首次运行。无已完成步骤时检查 runner 注释，避免把排队失败算作编译时间。并行任务以最后完成的任务为准。
5. 只删除确认已合并且不被 worktree 占用的功能分支。日常检查不打标签、不上传、不送审。需要分发时另走[三端内测流程](docs/mobile-release.md)。

### 服务端测试

```bash
# 默认快速模式，排除 network 和 client 标签
bash tests/run_all_tests.bash

# 无 GNU parallel 或 rush 时，指定并发数可启用 Python 3 按文件并行
EASYNET_TEST_JOBS=4 bash tests/run_all_tests.bash

# 包含网络与真实客户端检查，需准备相应依赖
bash tests/run_all_tests.bash --full

# 运行单个测试文件（开发时更快）
bats tests/test_env_vars.bats

# TAP 格式输出（CI 中使用）
bats --formatter tap tests/

# 检查所有脚本语法（与 CI 一致）
find scripts tests -type f \( -name "*.sh" -o -name "*.bash" \) \
  | sort | while IFS= read -r file; do bash -n "$file"; done
```

---

## 编写测试

EasyNet 使用 [bats-core](https://github.com/bats-core/bats-core) 作为测试框架。
测试文件放在 `tests/` 目录下，以 `.bats` 为扩展名。

### 测试框架 API

```bash
# test_helper.bash 提供辅助函数
load test_helper

@test "测试描述" {
    result=$(some_function)
    [ "$result" = "期望值" ]

    # 或使用辅助断言
    assert_equals "期望值" "$result" "测试描述"
    assert_not_empty "$result" "测试描述"
}
```

bats 核心断言模式：
- `[ "$a" = "$b" ]` — 字符串相等
- `[[ "$a" == pattern ]]` — 模式匹配
- `run command` — 捕获 `$status` 和 `$output`
- 更多用法参见 `bats --help`

### 约定

- 测试文件以 `test_<主题>.bats` 命名，放在 `tests/` 目录下。
- 由 `run_all_tests.bash` 自动发现（通过 bats 运行所有 `.bats` 文件），无需注册。
- 每个测试文件必须能独立运行（`bats tests/test_foo.bats`）。
- 测试可依赖 `jq` 和 `ripgrep` 已安装。

---

## 代码规范

### Shell 风格

- 使用 `#!/bin/bash` 作为 shebang
- 条件判断优先用 `[[ ]]` 而非 `[ ]`
- 变量展开加引号：`"$var"` 而非 `$var`
- 函数作用域变量使用 `local`
- 遵循 `server/core/` 中已有函数的命名和参数模式

### 日志

使用共享日志库，避免直接 `echo`：

```bash
source "$(dirname "$0")/../core/logging.sh"

log_info "正在处理 $profile 的订阅"
log_warn "证书续期跳过"
log_error "域名解析失败：$domain"
```

### 语法检查

所有 Shell 脚本必须通过 `bash -n`：

```bash
bash -n server/my-script.sh
```

### 避免硬编码

不要在代码中硬编码密码、路径或域名。应使用 metadata 系统
（`metadata.sh`）和环境变量。

---

## Pull Request 流程

1. **基于 `main` 创建分支**，并保持分支更新。
2. **PR 聚焦** — 每个 PR 只做一个功能或修复。
3. **编写或更新测试**。
4. **运行完整测试套件**并确认通过。
5. **更新文档**（如果变更影响使用方式）。
6. **关联 Issue** — 在描述中使用 `Fixes #123` 或 `Refs #456`。
7. **等待 CI** — 测试工作流会在 PR 上自动运行。
8. **处理审查反馈** — 修改后推送到同一分支，CI 自动重新运行。

---

## 代码审查检查清单

审查者会检查以下项目。提交前可自行预检：

- [ ] 遵循已有项目结构和模式
- [ ] 所有 Shell 文件通过 `bash -n`（语法检查）
- [ ] 核心逻辑有对应的测试覆盖
- [ ] 完整测试套件通过（`bash tests/run_all_tests.bash`）
- [ ] 无硬编码的密钥、路径或域名
- [ ] 使用共享日志函数（`log_info` / `log_error`）而非裸 `echo`
- [ ] 文档按需更新（`docs/`、README）
- [ ] 缺陷修复包含回归测试
- [ ] PR 描述关联了 Issue（`Fixes #123`）

---

## 发布流程

发布遵循[语义化版本](https://semver.org/)：

| 版本号位 | 适用场景 | 示例 |
|---------|----------|------|
| PATCH   | 缺陷修复、小调整 | 0.3.0 → 0.3.1 |
| MINOR   | 新功能（向后兼容） | 0.2.0 → 0.3.0 |
| MAJOR   | 不兼容的重大变更 | 1.0.0 → 2.0.0 |

### 维护者发布检查清单

```bash
# 0. 本地预检（macOS 开发者必读）：BSD grep 不支持 --include/-P，
#    下面的多字节 lint 在本地会**静默通过**，只有 CI 的 GNU grep 能拦到。
#    提交前手动跑一遍：
LC_ALL=C grep -rnE '\$[A-Za-z_][A-Za-z0-9_]*[^ -~]' server/ || echo OK

# 1. 确认 main 分支就绪（全量 bats + shellcheck + 真客户端校验通过）
# 2. 更新 CHANGELOG.md（按 Added / Fixed / Changed 分类）
# 3. 提交
bash server/audit_runtime.sh   # 发版前在测试 VPS 跑一次运行时体检（可选但推荐）
git add CHANGELOG.md
git commit -m "Release X.Y.Z"
# 4. 推送
# 5. 打标签（严格的 semver 格式，无 v 前缀）
# 6. GitHub Actions 自动创建 Release
```

### 发布后的收尾（不可省）

```bash
# 7. 确认 Release 已创建且资产齐全（easynet.tar.gz / .sha256 / easynet-install.sh）
gh release view X.Y.Z

# 8. 生产收敛：release 安装的机器升级到新版本并验证
easynet upgrade X.Y.Z          # 或 sudo EASYNET_VERSION=X.Y.Z bash install.sh
cat /opt/easynet/VERSION       # 应为 X.Y.Z
systemctl is-active xray hysteria-server nginx fail2ban
bash /opt/easynet/scripts/audit_runtime.sh   # 退出码 0
```

### tag 打错了怎么收（CI 失败时）

若 CI 在 tag 上失败（例如 lint 在 Linux 才拦到的问题）：

```bash
git commit -m "fix: ..."      # 修复后新 commit
git push origin main
git push --delete origin X.Y.Z   # 删掉旧 tag（release job 未建成时安全）
git tag -f X.Y.Z && git push origin X.Y.Z
```

> 只有 release job 已经跑成、产物已发布时，删除 tag 才需要手动清理 Release；
> 测试失败导致 release 被跳过的场景，直接删 tag 重打即可。

[测试与发布工作流](.github/workflows/tests.yml) 会：
1. 运行全量测试 + ShellCheck
2. 从 CHANGELOG.md 提取发布说明
3. 创建 GitHub Release

---

## 有疑问？

如果你对贡献有疑问，欢迎发起 Discussion 或打上 `question` 标签的 Issue。

## 更新三端 libbox

日常构建使用仓库固定的预编译版本。可在仓库根目录提前执行
`python3 tools/libbox.py android`、`python3 tools/libbox.py ios` 或
`python3 tools/libbox.py macos`。校验通过后可离线复用，下载或校验失败时停止。
旧包保存在对应 vendor 目录下的 `.previous-*`，确认新包可用后可以移除。
Android 和 macOS 显式指定其他库路径时，由调用方校验自定义产物。

仅升级引擎或修改编译参数时需要运行独立工作流。

1. 核对 server/core/pins.sh 中的版本、libbox.yml 中的上游提交和工具链、tools/spikes/nsh-embed 下三端的构建参数。确保上游提交对应目标版本。
2. 执行 `gh workflow run libbox.yml --ref <分支>`（默认 `macos-26-intel` 构建 universal iOS/macOS 产物；可用 `-f macos_runner=...` 覆盖）。下载成功任务的产物到空目录，使用 `gh run download <运行编号> --pattern 'libbox-*' --merge`。工作流只有读权限，不会发布应用。
3. 核对三份文件的 SHA-256 与构建日志，检查 AAR 中的 classes.jar 和 arm64 库、两个框架的架构与符号链接。在空目录分别解压 Apple 包，用仓库根目录下的命令 `PYTHONPATH=tools python3 -c 'from libbox import fingerprint, Path; import sys; print(fingerprint(Path(sys.argv[1])))' /path/to/Libbox.xcframework` 获取目录指纹。
4. 将三份依赖、相应源码和校验清单放入单独的 GitHub 预发布，使用新的 libbox-vX.Y.Z-rN 标签，保留旧版本，关闭 Latest。更新 tools/libbox.py 的 TAG、SHA 和 INSTALLED，测试干净安装和重复安装后再合入。回滚时恢复之前的固定值。

## 按变更运行 CI

Core 的范围由 `tools/ci_scope.py` 计算。PR 对比共同祖先与分支最新提交，main 对比整次推送的前后版本。重命名同时计入原路径和新路径。取不到基线、修改 Core 工作流、范围规则或 VERSION 时执行全量检查。PR 更新会取消旧检查，main 的不同推送独立完成。

| 改动 | Core 检查 |
| --- | --- |
| app/ui | NSH 检查、测试、发布模式打包 |
| Android 或 iOS 宿主 | 对应平台编译 |
| macOS 宿主 | Mac 上的 Rust 宿主检查 |
| app/shared/apple | iOS 模拟器与 macOS Rust 宿主 |
| Android JNI 或 iOS FFI | 两个系统的 Rust 测试和对应移动端编译 |
| 共享核心或移动桥 | 两个系统的 Rust 测试、macOS 宿主、两个移动端 |
| Cargo.toml 或 Cargo.lock | 另外审计相应工作区，每周复查两个工作区 |

按需执行 `gh workflow run core.yml --ref main -f scope=linux`。scope 可选 all（默认）、linux、macos、macos-arm64、android、ios、ui、audit。macos 仅在 `macos-26-intel` 运行宿主 cargo check；macos-arm64 在 `macos-26` 运行完整 Rust core 回归（fmt/clippy/tests）与宿主检查。签名、扩展打包和真机验收仍需单独验证。Rust 依赖缓存按任务、目标和工具链区分，仅 main 的可信运行写入。用 `python3 tools/ci_timing.py <运行编号>` 对比排队和执行耗时。

Tests 仍检查两个 Ubuntu 版本，配置生成集成测试在各自的测试环境中执行。ShellCheck 和脚本权限只检查一次。真实客户端校验和密钥历史扫描仍是发布前置条件。

### macOS runner 策略

| 标签 | 架构 / 镜像 | 用途 |
| --- | --- | --- |
| `macos-26-intel` | Intel x64，macOS 26 | 日常 PR/push 的 Rust Core 检查和 macOS 宿主 `cargo check`；独立 Intel 池，避免 arm64 排队 |
| `xcode-27` | arm64，macOS 27 + Xcode 27 | iOS 模拟器编译和 iOS 发布默认值；NSH 0.10.0 iOS 框架由 Swift 6.4 编译，不能降级到 Xcode 26 |
| `macos-26` | arm64，macOS 26 | 每周 schedule / 手动 `scope=macos-arm64` 的完整 ARM64 回归；macOS 发布、App Store、notarize preview 默认值 |
| `macos-26-intel`（覆盖） | Intel x64 | 手动 `libbox.yml` universal 构建默认值；macOS 发布可在确认并记录架构变化时通过 `runner` 输入切换 |

- Core 的 PR 范围不变；`macos` 手动 scope 只跑 `macos-26-intel` 宿主检查，`macos-arm64` 在 `macos-26` 上跑完整 Rust workspace 回归（fmt/clippy/tests）和宿主检查。每周一 schedule 同时运行 Linux、`macos-26` ARM64、UI 和两个依赖审计。
- iOS 模拟器编译（`ios-compile`）和 iOS 发布保留 `xcode-27`；`workflow_dispatch` 可覆盖 `ios_runner` / `runner`，但必须提供 Xcode 27 / Swift 6.4。
- macOS 发布、App Store、notarize preview 的 `workflow_dispatch` 支持 `runner` 输入，默认 `macos-26`（arm64）；切换 Intel 会改变签名产物架构，日志会记录 runner、架构与 Xcode 版本。
- macOS 15 镜像计划 2027-08-02 开始弃用、2027-11-29 退役；工作流已迁移到显式 `macos-26` / `macos-26-intel`，不使用 `macos-latest`。容量判断与回退见 [ADR-010](docs/adr/ADR-010-ci-macos-runners.md)。
- 如果 `macos-26-intel` 出现工具链故障，把 `tools/ci_scope.py` 的日常 Intel 标签改回 `macos-26` 并保留 ARM64 回归同时修复；不要跳过 macOS 检查。

iOS 模拟器保留 Xcode 27。main 的 Core 推送或手动运行发生失败时，只有所有未通过且未跳过的任务均为 Apple 任务、没有获得运行器且 GitHub 注明分配失败，才自动重试失败任务一次。编译失败、用户取消、PR 和签名发布不参与自动重试。

Android 检查与发布共用 `tools/prepare_android_ci.sh`，仅供 Ubuntu CI 使用。复用现有命令行工具与运行器预装的 NDK（优先 28.1.13356709，否则使用 27.3.13750724），缺失时再按需安装 Android 36、Build Tools 36.0.0 和 NDK 28.1.13356709；下载依赖与安装 SDK 并行，GitHub 下载使用仓库令牌避免匿名限流。第三方包均校验 SHA-256，任一子任务失败会阻止构建。
