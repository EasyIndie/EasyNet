# 移动端打包、TestFlight 与 Google Play 发布

本文记录 iOS / Android 正式发布所需的构建命令、CI workflow、签名材料和商店前置条件。
凭据只通过本地环境变量或 GitHub Secrets 提供，禁止写入仓库或提交到 git。

## 当前分发范围（2026-12-24）

保留个人开发者账号，仅做真实内测。暂停正式上架、外部 Beta 送审和收费。以下正式发布步骤仅供后续参考。内测通过不代表满足 VPN 正式分发资格，见[账号要求](store-pro.md)。

| 平台 | 内测渠道 | 当前证据与限制 |
| --- | --- | --- |
| iOS、macOS | [TestFlight 内部测试](https://developer.apple.com/help/app-store-connect/test-a-beta-version/testflight-overview/) | 0.13.6 的 [iOS 29](https://github.com/EasyIndie/EasyNet/actions/runs/52010410700) 和 [macOS 30](https://github.com/EasyIndie/EasyNet/actions/runs/52012402439) 已通过 EasyRelease `apple-ios-export` / `apple-upload` 上传，[ASC 回读](https://github.com/EasyIndie/EasyNet/actions/runs/52016569981)均为 VALID。尚未核实测试组归属和真机安装。仅限有适当权限的团队成员，最多 100 人，单个构建最多 90 天。 |
| Android | [Google Play 内部测试](https://support.google.com/googleplay/android-developer/answer/9845334) | 已发布 0.13.6（1306）；[0.13.7（1307）](https://github.com/EasyIndie/EasyNet/actions/runs/52009831483) 已通过 EasyRelease `play-version` 查询和 fastlane 上传到 Play internal track 草稿，需在 Play Console 确认/开始发布后由测试者安装。最多 100 人。维护受邀账号清单。正式版地区设置不会限制内部测试。 |

### libbox 1.14.12 候选内测（2026-12-30）

- iOS：0.13.6 (31) 已通过 [run 52614384017](https://github.com/EasyIndie/EasyNet/actions/runs/52614384017) 上传 TestFlight；ASC 初期回读为 `PROCESSING`。未做真机安装；上一构建 0.13.6 (29) 仍保留作回退。
- macOS：0.13.6 (31) 已通过 [run 52614395227](https://github.com/EasyIndie/EasyNet/actions/runs/52614395227) 上传 App Store Connect，ASC 回读 `VALID`。未做真机安装；上一构建 0.13.6 (30) 仍保留作回退。
- Android：0.13.8 (1308) 已通过 [run 52614374890](https://github.com/EasyIndie/EasyNet/actions/runs/52614374890) 的 EasyRelease `play-version` 查询和 fastlane 上传到 Play internal track（versionCode 1308 exists=false，上传成功）。未做真机安装；Play 内部轨道上一构建保留作回退。
- 预编译依赖 `libbox-v1.14.12-r1` 已发布；Android/macOS 由 CI 构建，iOS 因 runner 排队取消后用同仓库固定源码脚本本地构建并校验指纹。


- 禁止将 TestFlight 邀请作为付费权益。按 [Apple 2.2](https://developer.apple.com/app-store/review/guidelines/#beta-testing) 保留公开发布目标，测试也需符合审核指南。不要为普通用户授予后台权限。
- 上传新 Apple 构建前检查测试组自动分发配置。当前 iOS 上传命令是常规上传，不保证构建标记为 TestFlight Internal Only。不要将上传、分组、邀请与送审混为一步。
- macOS Developer ID 公证/PKG 链路已通过 [run 52018693396](https://github.com/EasyIndie/EasyNet/actions/runs/52018693396) 验证（app/pkg 均 Accepted，Gatekeeper 通过）。
- 无浏览器查询 Apple 构建可执行 `gh workflow run apple-store-metadata.yml --ref main -f action=builds`。Play 只读查询见[商店检查](store-pro.md)。不要使用版本标签触发内测。

### 三端内测命令

在仓库根目录先运行 `git fetch origin main`，核对版本和提交。以下命令默认只打印计划。构建号 29 仅作示例，执行前查询 ASC，选择两端均未占用的递增编号。

```sh
python3 tools/internal_beta.py ios macos android --build 29
python3 tools/internal_beta.py ios macos --build 29 --upload-testflight
python3 tools/internal_beta.py android
```

确认后在所选命令末尾加 `--dispatch` 才会启动 CI。只为 Apple 上传设置 `--upload-testflight`。Android 的 `build_only` 保护进入远端 main 前，工具拒绝执行包含 Android 的计划。此模式生成签名 APK/AAB，不访问 Play、不覆盖内测轨道。Android 的独立发布流程仍按原有设置运行。

各平台独立启动。若中途失败，先查已启动的任务，仅重试缺失的平台。工作流结束后再查询 ASC 构建列表，分别检查平台、版本、构建号、处理结果与过期时间。VALID 不代表已邀请测试人员。切勿用 attach-build 检查 TestFlight，它会修改正式版关联。

## 版本与构建号

- iOS：`VERSION_NAME`（`MARKETING_VERSION`）与 `BUILD_NUMBER`（`CURRENT_PROJECT_VERSION`）
  通过环境变量传给 `app/ios/build-ios.sh` / `release-ios.sh`；同一版本每次上传 TestFlight
  必须使用递增的 build number。当前项目版本见 `VERSION`。
- Android：`VERSION_NAME` 与 `VERSION_CODE` 控制 APK/AAB manifest；项目版本见 `VERSION`，
  versionCode 由构建脚本和 workflow 统一按 `major*10000 + minor*100 + patch` 计算
  （`0.9.0` → `900`，`0.10.0` → `1000`），确保本地与 CI 产物一致。
- tag 触发时使用 tag 名（去掉前导 `v`）作为版本名。

## iOS：archive → IPA → TestFlight

### 本地构建

要求：macOS + Xcode、`xcodegen`、NSH `0.10.0` CLI、Rust `aarch64-apple-ios` target、
Go `1.26.10`（首次构建 libbox 时使用）；vendor 目录可复用已有
`tools/spikes/nsh-embed/.vendor/ios/`（NSH embed 与 `Libbox.xcframework`）。

```sh
# 生成 EasyNet.xcarchive 并导出 Distribution 签名 IPA
VERSION_NAME=0.10.0 BUILD_NUMBER=1 app/ios/release-ios.sh --build

# 只重新导出已有 archive
app/ios/release-ios.sh --export

# 使用 App Store Connect API Key 上传 TestFlight
ASC_API_KEY_PATH="$HOME/.appstoreconnect/private_keys/AuthKey_<KEY_ID>.p8" \
ASC_API_KEY_ID="<KEY_ID>" \
ASC_ISSUER_ID="<ISSUER_ID>" \
app/ios/release-ios.sh --upload
```

产物：

- `app/ios/build-release/EasyNet.xcarchive`
- `app/ios/build-release/export/EasyNet.ipa`（Apple Distribution 签名，含 VPN Extension）

说明：
- `release-ios.sh --export` 会把 `PATH` 限制为系统工具，避免 Xcode 27 的 openrsync
  与 Homebrew rsync 冲突导致 `Copy failed`。
- App 图标来自 `app/macos/AppIcon.icns` 生成的 1024 无 alpha PNG；主 app 与 VPN Extension
  都包含 `PrivacyInfo.xcprivacy`；`Info.plist` 使用版本变量并按标准加密声明
  `ITSAppUsesNonExemptEncryption=false`（分发前请按适用地区法规确认出口合规）。
- 中国大陆 iOS 设备首次安装新 bundle id 并访问网络时，系统会弹出「允许 EasyNet 使用无线数据？」
  权限框；需要选择「无线局域网与蜂窝网络」（否则应用网络请求会显示离线/无路由）。切换 bundle id
  后首次真机验收需手动确认一次。

### GitHub Actions：`iOS release`

workflow：`.github/workflows/ios-release.yml`

- 归档由 `app/ios/build-ios.sh --archive` 完成；IPA 导出调用 EasyRelease `apple-ios-export@apple-v0.8.1`（manual profiles）；上传调用 EasyRelease `apple-upload@apple-v0.7.0`
- `workflow_dispatch` 输入：`ref`、`version`、`build_number`、`upload_testflight`、`release_tag`、`runner`（默认 `xcode-27`，必须提供 Xcode 27 / Swift 6.4）
- 推送版本 tag（如 `0.10.0`）时自动构建 IPA 并附加到 GitHub Release，默认不上传 TestFlight
- 构建过程会下载并校验 NSH embed iOS zip，必要时从 sing-box `v1.14.12` 构建并缓存
  `Libbox.xcframework`；导入 Apple Distribution 证书与预生成的描述文件，使用 manual signing 导出，不会触发 Xcode 自动创建证书。

需要的仓库 Secrets（已复用的 Apple secrets 可直接使用）：

| Secret | 用途 |
|---|---|
| `APPLE_CERTIFICATE_P12_BASE64` / `APPLE_CERTIFICATE_P12_PASSWORD` | 已有 Apple 签名证书（当前仓库该证书为 Developer ID Application，**不包含** iOS 分发身份） |
| `APPLE_DISTRIBUTION_P12_BASE64` / `APPLE_DISTRIBUTION_P12_PASSWORD` | **iOS workflow 需要**：从 Keychain Access 导出 `Apple Distribution: ... (2N62934Y28)` 证书及私钥的 p12（base64）和密码 |
| `APPLE_ASC_API_KEY` / `APPLE_ASC_API_KEY_ID` / `APPLE_ASC_ISSUER_ID` | App Store Connect API Key（自动签名和 TestFlight 上传） |
| `APPLE_PROFILE_APP_BASE64` / `APPLE_PROFILE_TUNNEL_BASE64` | 主 app / VPN Extension 的 `IOS_APP_STORE` provisioning profiles（由 `.github/workflows/apple-profiles.yml` 通过 EasyRelease `apple-profiles@apple-v0.9.0` 与 `release/apple-bundles.json` 生成，base64 `.provisionprofile`；CI 自动安装后导出 IPA） |
| `APPLE_TEAM_ID` | 可选，默认 `2N62934Y28` |

iOS workflow 默认使用 `xcode-27` runner（NSH 框架使用 Xcode 27 Swift 6.4 构建；可在手动触发时通过 `runner` 覆盖为等价的 Xcode 27 标签）；CI 需要上述
App Store profiles 才能自动导出 Distribution IPA，否则 Xcode 会尝试申请云端分发证书并报权限错误。

导出 Apple Distribution 证书并写入仓库 Secrets：

```sh
base64 < AppleDistribution.p12 | gh secret set APPLE_DISTRIBUTION_P12_BASE64 --repo EasyIndie/EasyNet
gh secret set APPLE_DISTRIBUTION_P12_PASSWORD --repo EasyIndie/EasyNet
```

（密码由 `gh` 交互读取，不要写入 shell 历史或仓库。）

### App Store Connect 前置条件

1. 在 App Store Connect 创建/使用统一的 EasyNet App 记录（Bundle ID `com.easynet.app`，
   同时启用 iOS 与 macOS 平台；VPN Extension 为 `com.easynet.app.tunnel` 已包含在 IPA 中）。
2. 同意协议、填写税务/银行信息（如需上架销售或 TestFlight 外部测试）。
3. 在 App Store Connect → TestFlight 填写测试信息、出口合规；内部测试员可先安装构建。
4. 准备 App 图标（已内置）及 iPhone 截图、隐私政策 URL（可发布 `PRIVACY.md`）。
5. 上传后等待 App Store Connect 处理完成，再添加测试员/提交审核。

## Android：APK / AAB → Google Play

### 包名迁移与互操作

Android 主应用改用 `com.easynet.app`。0.13.1 及更早的 GitHub 正式包为 `com.easynet.android`。同一签名也不能跨包名原地升级。新旧应用可以共存，图标相同，可在系统应用信息中核对包名。

1. 保留旧应用，先确认订阅地址、服务器资料、SSH 密钥和备份恢复途径可用。不要先清除旧数据。服务器备份不能代替手机本地凭据。
2. 从可信来源安装新应用，重新导入订阅、配置服务器与授权。Android Keystore、偏好设置、按 App 分流列表和 VPN 授权不会随新包自动迁移。
3. 先断开旧 VPN，检查始终开启 VPN 和阻止无 VPN 流量设置，再授权新应用。重加快捷磁贴、桌面快捷方式，外部自动化改用 `com.easynet.app.action.CONNECT`、`DISCONNECT`、`TOGGLE`（后两项使用同一前缀）。验证连接与断开后再考虑卸载旧应用。
4. Play App Signing 的应用签名证书可能不同于本地上传证书。包名相同但证书不兼容时不能覆盖安装。正式内测请优先从 Play 安装，避免在有数据的设备上直接卸载。

Apple 主应用 ID 不变，扩展继续用 `com.easynet.app.tunnel`。同名不共享账号、密钥、权限或沙盒。跨端传递配置仍需显式导入。若以后启用 App Links、OAuth 或推送，按平台分别登记包名与签名证书、Apple Team ID 与 Bundle ID，后台按平台、环境和应用 ID 区分客户端。

### 本地构建

要求：Android SDK platform 36、build-tools 36.0.0、NDK `28.1.13356709`、JDK 17、Rust
`aarch64-linux-android`；`--aab` 还需要 bundletool 1.18.3 jar（默认
`$HOME/.easynet/bundletool-all-1.18.3.jar`，可用 `BUNDLETOOL_JAR` 覆盖）。

```sh
set -a
source "$HOME/.easynet/android-release/credentials.env"
source "$HOME/.easynet/android-release/play-upload/credentials.env"  # --aab
set +a
BUNDLETOOL_JAR=/path/to/bundletool-all-1.18.3.jar \
  app/android/build-android.sh --release --aab
```

产物：

- `app/android/EasyNetAndroid-<VERSION_NAME>.apk`
- `app/android/EasyNetAndroid-<VERSION_NAME>.aab`（jarsigner 上传密钥签名，bundletool validate 通过）

### GitHub Actions：`Android release`

workflow：`.github/workflows/android-release.yml`

- 构建并上传签名 APK + AAB + SHA-256；tag 构建自动附加到 GitHub Release。
- 构建后调用 EasyRelease `android@android-v0.4.0` 复核包名、版本、ABI、targetSdk、debug 钩子及 APK/AAB 两把证书指纹，并上传 `android-manifest.json`。
- 若配置了 `GOOGLE_PLAY_SERVICE_ACCOUNT_JSON` secret，会先用 EasyRelease
  `play-version@android-v0.5.0` 只读查询 versionCode，再用 fastlane supply 上传 AAB
  到 Google Play `internal` track，并创建 draft release（不自动提交审核）。
- Play Console 前置：核对已创建应用的包名 `com.easynet.app` 和 Play App Signing 配置、
  为服务账号授予该应用只读和测试发布权限，将 JSON Key 保存到 GitHub secret。
- 商店资料：512×512 高分辨率图标、1024×500 Feature Graphic、手机截图、Data safety、
  隐私政策 URL（可发布 `PRIVACY.md`）。

### Android 双渠道签名

按 [ADR-009](adr/ADR-009-android-signing.md) 配置。发布脚本分别验证 APK 和 AAB 的签名证书。仅构建 APK 时不需要上传密钥。缺少独立密钥、复用 APK 密钥库或指纹不匹配时，双产物构建失败。

| 用途 | 本地配置 | GitHub Actions Secrets |
| --- | --- | --- |
| GitHub APK | 保留原有 `credentials.env` 和 `release.keystore` | 保留 `ANDROID_KEYSTORE_BASE64`、`ANDROID_KEYSTORE_PASSWORD`、`ANDROID_KEY_ALIAS`、`ANDROID_KEY_PASSWORD` |
| Play AAB | `play-upload/credentials.env` 提供 `ANDROID_UPLOAD_KEYSTORE` 和 `ANDROID_UPLOAD_STORE_PASSWORD`。PKCS12 别名为 `easynet-upload`，私钥和库共用口令 | `ANDROID_UPLOAD_KEYSTORE_BASE64`（PKCS12 的 Base64）及 `ANDROID_UPLOAD_STORE_PASSWORD` |

分别离线备份密钥库和口令。上传密钥重置时同步更新本地文件、两项上传 Secrets、脚本中的 `UPLOAD_CERT_SHA256` 与 ADR。不要改动 APK 签名设置。首次发布步骤如下。

1. 核实 Play 应用为 `com.easynet.app`。验证现有应用签名库 `~/.easynet/android-release/release.keystore` 和口令均有可恢复的离线备份，证书指纹与 ADR 一致。不要将私钥、口令或导出包提交到仓库。
2. 用有管理员权限的账号打开应用。根据 [Google 签名帮助](https://support.google.com/googleplay/android-developer/answer/9842756?hl=zh-Hans)，从「由 Google Play 提供保护」进入「Play 商店保护 → 管理 Google Play 应用签名」或「Play 商店分发 → 前往 Play 应用签名」。也可在[首次创建发布版本](https://support.google.com/googleplay/android-developer/answer/9859348?hl=zh-Hans)时，从「测试和发布 → 测试 → 内部测试 → 创建新的发布版本」进入草稿，在草稿的「应用完整性」区域查找「更改应用签名密钥」。新应用可能已默认使用 Google 生成的混合签名。先检查当前状态和证书，不要直接发布。Google 允许在开放式测试或正式发布前更改默认选择，变更可能要求重新上传构建和重新安装测试应用。
3. 若后台仍允许选择，按 ADR-009 选择提供自己的应用签名密钥副本。仅在页面要求时按当前应用的说明使用 PEPK，确认授权后提交加密副本。不要上传原始密钥库或口令。独立 AAB 上传证书只用于核对或按需登记，不替代应用签名密钥。若已启用混合签名，分别核实 Android 17 及以上和旧系统的证书及更新兼容性，不能仅凭一枚传统证书判断。无法确认时暂停发布。
4. 针对 ADR-009 的单一传统密钥方案，验证 Play 后台的应用签名证书及 Play 下发的 APK 均与 ADR 一致。用 `apksigner verify --print-certs FILE.apk` 检查 APK，用 `keytool -printcert -jarfile FILE.aab` 对照上传证书。比较时忽略冒号和大小写。证书不符时停止分发。
5. 同一版本两渠道用同一提交与 versionCode，不同版本全局递增。用有测试资格的账号在同一设备上完成 GitHub APK N → Play 内部测试 N+1 → GitHub APK N+2。全程不卸载、不清数据，每步确认包名、签名、版本、测试配置保留和 VPN 重连。记录系统的更新确认提示。仅在测试设备使用虚拟数据。

[跨商店更新条件](https://developer.android.com/google/play/app-updates)包括设备兼容性和 Play 分发资格。不要用 [Internal App Sharing](https://support.google.com/googleplay/android-developer/answer/9844679) 代替内部测试轨道，它会重新签名。

## 真机调试自动化（仅 Debug 构建）

Debug 构建包含设备冒烟入口；Release 构建会通过字符串断言拒绝任何自动化/开发服务器符号。

- iOS（`app/ios/build-ios.sh --device --debug` 安装到 `EASYNET_DEVICE_ID`）：
  - 基础连接：`--easynet-autotest --easynet-server <id> --easynet-host <host>`
  - 订阅导入/连接/清理：`--easynet-subscription-url <https-subscription-url>`
  - 日志关键字：`EASYNET_AUTOTEST`、`EASYNET_SUB_AUTOTEST`
- Android（`build-android.sh` 默认 debug APK；自动化 Kotlin 位于 `src-debug`）：
  - 基础连接：`am start -n com.easynet.app/.MainActivity --ez easynet_autotest true --es easynet_server <id> --es easynet_host <host> [--es easynet_ssh_key_base64 <b64>]`
  - 订阅导入/连接/清理：追加 `--ez easynet_profile_autotest true --es easynet_subscription_url <url>`
  - 日志关键字：`adb logcat -s EasyNetAndroid`（`EASYNET_AUTOTEST` / `EASYNET_SUB_AUTOTEST`）

订阅自动化不会把 URL、配置或节点密钥写入日志；验证完成后会删除临时导入的订阅。

## 发布前检查清单

- [ ] 本地 `nsh check` / `nsh test` 通过
- [ ] `cd core && cargo test --workspace --locked`、`cargo clippy --workspace --all-targets --locked -- -D warnings` 通过
- [ ] `cd app/ui && nsh check && nsh test` 通过
- [ ] `bash server/check_version_consistency.sh` 通过
- [ ] `bash tests/run_all_tests.bash` 通过
- [ ] 发布产物经过 cosign 签名校验（见 [release-signing.md](./release-signing.md)）
- [ ] 真机升级验证：Keychain/Keystore 主密钥创建、旧明文状态迁移、SSH 连接/订阅/云账户读取正常
- [ ] iOS 真机/模拟器安装、启动、VPN 连接与断开正常
- [ ] Android 真机/模拟器安装、启动、VPN 连接与断开正常
- [ ] iOS/Android 新 UI 运维入口（云厂商、DNS、成本、备份）在设备上完整走通
- [ ] 版本号/build number 递增，签名证书/keystore 已备份
- [ ] 隐私政策 URL、商店截图/文案、出口合规与 Data safety 已填写
