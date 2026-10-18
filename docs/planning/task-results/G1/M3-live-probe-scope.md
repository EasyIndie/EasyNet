# M3-live-probe — 专用 VPS 单次只读验收准备

2026-10-18；状态：**范围已审，等待私有目标清单与最终执行授权；未连接、未运行**。
本包只准备现有组件的一次真实目标验收，不实施新的 transport、supervisor 或 guardian。
R `m3_live_probe_scope_review`（gpt-6.1-sol high）接受以下有限前进路径。

## 已知条件与门槛

- 用户确认可重建专用 Ubuntu/amd64 测试 VPS、独立测试 agent/Ed25519 key、
  经独立渠道核对的 SSH 主机指纹均已准备。尚未读取、校验或绑定实际资料。
  本次状态确认**不是连接或部署授权**。
- 用户确认只有个人开发机/hosted runner，NE profile 未就绪。
  可恢复图形目标和所选系统 VPN 权限资格仍阻断 M2；不在个人机上自动运行 GUI/engine/VPN。
- [本地 SSH 组件结果](M3-ssh-transport.md)及其库内部回收限制保留。
  一次新 CLI 进程正常退出可限制该进程内残留的寿命，不是库修复、恶意认证洪泛资格、
  长驻/后台使用资格或完整 G1/MVP 资格。

## 本包固定动作

只允许一个明确指定的 ExistingServer，以独立核对的 Ed25519 host pin、一个显式测试
agent socket 和一个选定 Ed25519 公钥执行**一次**现有 CLI `ssh probe`。
唯一远端命令为 `LC_ALL=C /usr/bin/id -u`；默认操作 deadline 为 5 秒，本包不提高它。
不先运行 observe、不发现/枚举目标、不使用环境 agent、个人 key、SSH config 或 Keychain。
不重试，不变更指纹或选定 key，不运行第二个远端命令。

这是命令层面的只读探测。SSH 登录、PAM、远端策略/启动钩子可能更新认证日志、wtmp 等；
不能承诺远端文件系统零变化，也不能仅凭返回 UID 证明远端 OS/架构、sudo 或部署权限。
不部署/上传/安装，不改配置、SSH、服务、路由、防火墙或 profile。测试环境继续使用 compat，
本包不应用任何 profile；生产 balanced 与生产零变更约束保持。

## 执行前必须完成的实际绑定

代码基线 `76cff33a25f42bfa0b7e227537d66e1da38e6b1b`；重核
[已有绑定](../../task-bindings/M3-ssh-transport.json)的 19 项 hash，复用已通过的普通/race证据。
不因本次准备重复编译或重跑未变输入的本地测试。

开发 artifact：`/private/tmp/easynet-inventory.iCT6Tq/easynet-controller`，SHA256
`c67b26a779c24f923d12a2a6446db0a09cf486be32d3e24897a83631faa8bf6f`。
仍限定普通 UID 的 darwin/arm64 开发环境；无签名分发或其他平台资格。

实际 host/port/user、target ID、credentialRef、权限要求、独立 host pin、agent socket、
选定公钥指纹、预期 UID 和 timeout 全部来自**仓库外**用户指定的私有清单。
清单必须为当前 UID 所有的 0600 单链接普通文件，位于私有 0700 目录且拒绝路径符号链接；
不得含私钥、密码、token 或订阅内容，不扫描其他文件/环境/agent。
输入先有界读取（≤64KiB）并严格校验；失败只报固定码，不回显原始内容。

可用私有 JSON 工作表字段如下；这只是本次操作者输入，不新增应用导入格式：

```text
formatVersion: 1
target: 完整 Inventory-v1 Target（权限字段为要求，UID 探测不自动证明其成立）
expectedHostKeySHA256: 独立核对的规范 SHA256 指纹
agentSocket: 独立测试 agent 的绝对私有 socket 路径
agentKeySHA256: 选定 Ed25519 公钥的规范 SHA256 指纹
expectedUID: 操作者预期的 uint32 UID
timeoutSeconds: 5
```

root 取得用户指定路径后，只准备/校验这份输入，在新的自有私有目录建立专用库存与
generation 绑定；所有含真实目标的输入、库存、argv 与日志保持在仓库外。
固定清单 hash、完整 argv、artifact/source hash、stdout/stderr 位置及确切执行原语后，
再提供可复核范围并取得最终单次连接授权。输入或 artifact 改变使该绑定失效。

## 停滞、输出与停止规则

不新增运行器文件或常驻服务。最终一次性命令以 `-I -S` 启动已审本机 Python，
不加载个人 site/customize 配置，再使用标准库
`subprocess.run(argv, shell=False, close_fds=True, stdin=DEVNULL, stdout=私有普通文件,
stderr=私有普通文件, env=最小显式环境, timeout=20, check=False)`。
stdout/stderr 均为自有 0700 目录内独占新建的 0600 普通文件。
唯一父进程持有并 reap 唯一 CLI child，无额外 waiter、外部 PID 扫描或 detach。

冻结工具身份：Python **3.14.6**，路径
`/opt/homebrew/Cellar/python@3.14/3.14.6/Frameworks/Python.framework/Versions/3.14/bin/python3.14`，
SHA256 `b502cb4c5b46b8d4192ec6bcb600ce8922f1afc396fcf646e8765c6eba74a0bf`；
同版本 `lib/python3.14/subprocess.py` SHA256
`6628ffdd65c093a6c08cae01ffe82877d3ced515aac9e7be0cff16512c30a7d9`。
R 只读确认该版本超时路径 kill 并 wait 其自身 child 后抛出异常。

20 秒从 Popen 完成后的通信等待计时；进程创建、kill/wait 仍受 OS 调度影响，
它不是绝对墙钟硬时限。`TimeoutExpired` 一律记录 unknown、停止且零重试；
已写入的成功 JSON 不能覆盖超时。不得据强杀 CLI 声称远端命令已取消或库风险已修复。
所有异常只映射固定码，不打印异常、argv、`.cmd`、traceback 或原始输出。

成功要求 exit0、唯一规范成功 JSON、ID/generation 匹配及 UID 等于清单预期；
否则拒绝本次资格，保留私有记录，不自动重连/修复/提权。公开证据只写映射 ID、
generation、UID/固定错误码、退出码、耗时及必要 hash，不提交真实 endpoint、socket 或凭据。
只清理本次连接和自有资源，不停止用户 agent、不移除 key、不改远端授权。

下一强度：范围/认证与实机验收 **High**；若确需已冻结小实现则 **Medium**。
本包未编译、运行测试、连接 VPS 或使用真实 agent；没有新的 R3 额度。
