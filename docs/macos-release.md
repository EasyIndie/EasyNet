# macOS 发布与 PKG 安装包

正式发布采用签名并公证的 `.pkg` 安装包。用户双击安装包并完成一次管理员授权即可：
`postinstall` 会自动把内置的 `easynet-tunnel-helper`、`sing-box`、LaunchDaemon plist、
host requirement 文件和 socket 安装好，不需要打开终端手动执行 `install-helper.sh`。

## 产物

- `app/dist/EasyNet.app`：Developer ID Application + hardened runtime 签名；
- `dist/EasyNet-<VERSION>.pkg`：Developer ID Installer 签名，包含 `/Applications/EasyNet.app`
  与 `postinstall`；
- `dist/EasyNet-<VERSION>.pkg.sha256`；
- 可选：`dist/EasyNet-<VERSION>-notarized.zip`（公证并 staple 的 app 备份）。

`postinstall` 调用 app 内的 `Contents/Resources/install-helper.sh`：

- 安装 `/Library/PrivilegedHelperTools/com.easynet.tunnelhelper` 与 `com.easynet.singbox`；
- 从已安装的 `/Applications/EasyNet.app` 读取 Developer ID designated requirement，
  写入 root-only 的 `com.easynet.tunnelhelper.require`；
- 写入并启动 `/Library/LaunchDaemons/com.easynet.tunnelhelper.plist`；
- socket 所有者优先使用安装时已登录的控制台用户（也可用 `EASYNET_SOCKET_UID` 覆盖）；
- 等待 `/var/run/easynet-helper.sock` 就绪后结束安装。

升级 `.pkg` 时会覆盖 app 并重新运行 `postinstall`，因此 helper 二进制和 requirement 也会同步更新。

## 本地构建

要求已安装 Rust、NSH 0.10.0、sing-box 校验缓存（或 `--sing-box`）、Developer ID 证书：

```sh
cd app/macos
./package.sh --identity "Developer ID Application: ... (TEAMID)"

cd ../..
app/macos/build-pkg.sh \
  --app app/dist/EasyNet.app \
  --identity "Developer ID Installer: ... (TEAMID)" \
  --version "$(cat VERSION)" \
  --out dist
```

不带 `--identity` 时会生成未签名 `.pkg`，仅用于本地检查包结构，不能用于发布。

## CI：`macos-release.yml`

workflow：`.github/workflows/macos-release.yml`

- 支持 `workflow_dispatch`（`ref`、`version`、`release_tag`）和版本 tag 触发。
- 导入 Developer ID Application 与 Developer ID Installer 证书；
- 构建并签名 app 与 pkg；
- 先对 app 公证并 staple，再对 pkg 公证并 staple，校验 `spctl`、`pkgutil --check-signature`；
- 上传 pkg、sha256、公证结果及公证后的 app zip；
- tag 触发或指定 `release_tag` 时，将 `EasyNet-<VERSION>.pkg` 与 `.pkg.sha256` 附加到 GitHub Release。

需要的仓库 Secrets：

| Secret | 用途 |
|---|---|
| `APPLE_CERTIFICATE_P12_BASE64` / `APPLE_CERTIFICATE_P12_PASSWORD` | Developer ID Application 证书及私钥（base64 p12），用于签名 app 内二进制 |
| `APPLE_INSTALLER_CERTIFICATE_P12_BASE64` / `APPLE_INSTALLER_CERTIFICATE_P12_PASSWORD` | **新增**：Developer ID Installer 证书及私钥（base64 p12），用于 `productsign` 签名 pkg |
| `APPLE_ASC_API_KEY` / `APPLE_ASC_API_KEY_ID` / `APPLE_ASC_ISSUER_ID` | Apple notarytool 公证凭据 |

在 Apple Developer 后台 Certificates 中创建 `Developer ID Installer` 证书，导入 Keychain 后导出
含私钥的 `.p12`，再写入仓库 Secrets（密码由 `gh` 交互读取）：

```sh
base64 < DeveloperIDInstaller.p12 | gh secret set APPLE_INSTALLER_CERTIFICATE_P12_BASE64 --repo EasyIndie/EasyNet
gh secret set APPLE_INSTALLER_CERTIFICATE_P12_PASSWORD --repo EasyIndie/EasyNet
```

`notarize-preview.yml` 仍只构建/公证 app zip 预览，不发布安装包；正式发布使用本 workflow。

## 安装包验证

```sh
shasum -a 256 -c EasyNet-<VERSION>.pkg.sha256
pkgutil --check-signature EasyNet-<VERSION>.pkg
spctl -a -vv --type install EasyNet-<VERSION>.pkg
sudo installer -pkg EasyNet-<VERSION>.pkg -target /
launchctl print system/com.easynet.tunnelhelper
```

安装后应用启动不再需要手动执行 `install-helper.sh`；开发调试的 ad-hoc `.app` 签名会变化，
仍按 `docs/hot-reload.md`/本地验收流程手动重装 helper。
