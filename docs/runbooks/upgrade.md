# 升级、健康检查与回滚

`easynet upgrade [<tag>]` 与客户端远程升级使用同一份 `server/core/upgrade.sh`。

## 升级前

升级先做预检，失败时不会修改任何文件：

- 版本标签格式与可选的 64 位 SHA-256。
- 安装器、SHA-256 工具、回滚目录和安装目录。
- 已启用协议的当前配置：Xray 使用 `xray run -test -config`，Hysteria2 检查配置结构及证书/私钥可读性。
- 创建并校验升级快照：`/opt/easynet` 全目录、已启用的协议二进制、配置目录、metadata 和 systemd unit。已有 `.env` 的哈希必须与快照一致。

## 更新与验证

安装器只替换程序目录并保留 `.env`。随后按已启用协议逐项执行：

1. `easynet protocol <协议> install`：按新版本 pin 确保二进制与 unit 为当前版本。
2. `easynet protocol <协议> restart`：重启单个协议服务，更新运行中的二进制。
3. `easynet protocol <协议> validate`：配置结构与真实二进制校验。
4. `easynet protocol <协议> health`：用已安装二进制建立本地客户端，完成真实握手并通过代理请求探测地址（只报告 HTTP 状态与 ok/failed，不输出密钥）。
5. 输出 `protocol status` 与核心服务状态，区分脚本版本、已安装二进制版本和运行版本。

`easynet versions` 可随时查看脚本版本与各协议 `pin`、`installed`、`running`、`config`、`services`、`capabilities`。`easynet protocols` 列出全部保留协议。

## 失败与重试

安装失败、版本或 `.env` 不符、配置损坏、服务活跃但真实握手/转发失败、任一服务未运行都会触发自动回滚。回滚先把快照恢复到临时目录，再替换项目目录，并恢复快照中的协议二进制、配置、metadata 和 systemd unit，重启服务并核对 active。

若自动回滚失败，快照保留并输出：

```sh
easynet upgrade --rollback <快照目录>
```

成功回滚后显示 `已回滚: <版本>` 并删除快照；失败则保留快照供再次重试。升级过程中的日志只包含组件、动作、版本、配置/健康结果和错误类别，不包含 `.env`、密钥、订阅路径或客户端配置。升级失败不应掩盖原因，先保留当前连接并修复磁盘/恢复条件，再重试回滚。
