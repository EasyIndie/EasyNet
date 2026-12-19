# 开发热重载（iOS 真机）

共享 UI 位于 `app/ui`，使用 NSH 开发服务器热重载，只改 TSX 时无需重新构建/安装 Rust 与 Swift。

## 首次或原生代码变更后

```sh
app/ios/dev-hot.sh --build
```

`--build` 会通过 `app/ios/build-ios.sh --device --dev` 安装带 `NativeShellDev.xcframework`
的宿主（仅开发时需要；正式包仍链接 `NativeShell.xcframework`）。

## 日常 UI 迭代

```sh
app/ios/dev-hot.sh
```

脚本会：

1. 在 `app/ui` 启动 `nsh dev --server-only --host 0.0.0.0 --port 8790 --auto-reload`
2. 使用 Mac 局域网 IP 生成 `ws://<mac-ip>:8790/ws`
3. 以 `--easynet-dev-server` 启动已安装的 EasyNet 宿主，连接开发服务器
4. 修改 `app/ui/*.tsx` 后自动推送到手机

要求 Mac 和 iPhone 在同一局域网；可用 `EASYNET_DEV_HOST` / `EASYNET_DEV_PORT` 覆盖。
首次连接如果出现本地网络权限弹窗请选择允许；macOS 防火墙需允许 `nsh` 接受传入连接
（或暂时允许局域网访问 8790 端口）。开发服务器首次连接可能需要几秒，界面会显示
`Connecting to ws://...`，连接成功后变为正常 UI。

## 适用范围

- **热重载**：`app/ui/*.tsx`、样式、文案、纯 UI 状态（秒级）。
- **需要重建**：Rust 核心/桥接方法、Swift 宿主、原生扩展、权限/资源文件。
- UI 测试仍使用 `cd app/ui && nsh check && nsh test`；正式发布仍使用
  `app/ios/release-ios.sh --build`。
