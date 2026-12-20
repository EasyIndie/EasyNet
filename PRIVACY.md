# EasyNet Connect 隐私说明

Effective date: 2026-12-20

EasyNet Connect 是本地优先的自托管服务器与连接管理工具，没有 EasyNet 中央服务。

## 我们不收集数据

- EasyNet 不包含分析、遥测、广告、崩溃上报或账号系统。
- 我们不会接收、存储或出售你的服务器信息、SSH 密钥、云厂商 API Key、Cloudflare Token、
  订阅地址、代理配置、成本记录或备份归档。
- 客户端之间不共享数据；每台设备的状态只保存在该设备本地。

## 本地保存的数据

为了完成管理功能，应用会在你的设备本地保存：

- 服务器清单、主机指纹和已拉取的代理配置；
- 你导入或生成的 SSH 私钥；
- 你填写的云厂商 API Key、Cloudflare DNS Token/配置、成本账本和备份归档；
- VPN 连接所需的临时配置与运行日志。

这些数据保存在应用沙箱/状态目录中（敏感文件权限 0600/0700）；SSH 私钥、API Key/Token、
订阅与配置等敏感文件使用平台密钥（iOS/macOS Keychain、Android Keystore）保护的密钥加密保存。
数据不会自动上传到任何 EasyNet 服务。卸载应用或清除应用数据会删除该设备上的本地状态。

## 网络连接

应用只会在你主动操作时连接：

- 你添加或创建的 VPS（SSH 与 HTTPS）；
- 你配置的云厂商/DNS 服务商 API（例如 Vultr、Cloudflare）；
- 你拉取配置后选择的 VPN 服务端。

你的设备会按你选择的协议与服务器建立 VPN 隧道；这些流量直接到达你配置的服务器，
不经过 EasyNet。第三方服务商（VPS、Cloudflare 等）按其自身隐私政策处理请求。

## 权限

- VPN 权限仅用于按你的操作建立系统 VPN 隧道；
- 网络权限用于 SSH 管理、配置拉取、云厂商/DNS API 和代理连接；
- 相机权限仅在 iOS / Android / macOS 扫描订阅二维码时使用，相机画面与扫描内容只在本机处理，
  不会保存照片或上传；
- EasyNet 不请求通讯录、位置、麦克风或广告标识符权限。

## 联系我们

如有隐私问题，请通过 GitHub 联系维护者：<https://github.com/wangzhizhou>
