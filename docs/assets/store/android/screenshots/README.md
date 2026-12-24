# Android 商店截图采集

将真实设备或模拟器安装 `EasyNetAndroid-0.9.0.apk` 后，在清洁应用状态下采集 4 张
竖屏截图（建议 1080×1920 或 1080×2340；不要出现真实域名、IP、Token、订阅地址、
服务器列表或任何个人信息）：

1. `01-connect.png` — 连接首页（新手三步 + 自有 VPS 入口 + 导入订阅/二维码入口）
2. `02-profiles.png` — 展开「导入的配置 / 订阅」（订阅 URL、导入订阅、扫描二维码）
3. `03-servers.png` — 服务器页（添加服务器/已有 VPS 说明，干净状态）
4. `04-settings.png` — 设置页（云服务商/域名解析/费用与账单/SSH 密钥/关于）

模拟器（Linux/macOS 均可）示例：

```sh
emulator -avd <avd> -no-window -no-audio -gpu swiftshader_indirect &
adb wait-for-device
adb install -r EasyNetAndroid-0.9.0.apk
adb shell pm clear com.easynet.app
adb shell am start -n com.easynet.app/.MainActivity
adb exec-out screencap -p > 01-connect.png
# 需要先清除相机权限以展示运行时权限请求时：
# adb shell pm revoke com.easynet.app android.permission.CAMERA
```

中文界面截图已保存在 `zh-CN/` 同名四张（`0.13.5 / 1305`，1080×2400，RGB PNG，无 alpha）。

如果模拟器 headless 截图空白，请使用带窗口的模拟器、真机或 Play Console 的
“Capture screenshots”功能；不要使用设计稿或伪造界面代替真实截图。
