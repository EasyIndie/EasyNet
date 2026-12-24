# ADR-009 Android 双渠道签名

2026-12-24 · 本地与 CI 已拆分，待 Play Console 配置和跨渠道实测

目标是让 `com.easynet.app` 可以从 GitHub 和 Google Play 双向覆盖升级，保留应用数据。GitHub APK 继续用现有 Release 应用签名密钥。首次配置 Play App Signing 时选择导入这把密钥的加密副本，保留独立发布 APK 的能力。Google 将持有应用签名密钥副本。若无法接受该托管条件，暂停首次发布并重新评估。

应用签名证书 SHA-256（公开指纹）：

```text
78:D8:D1:02:73:A9:85:CC:6A:10:1B:A1:49:EF:E9:69:70:7C:6A:25:A3:B2:0C:6A:9B:24:43:6D:9F:A1:B0:F4
```

Play AAB 上传证书 SHA-256（公开指纹）：

```text
CF:72:B7:A4:78:45:9F:32:36:67:CD:3F:84:0C:E9:0F:C4:C3:FF:33:E5:25:0C:2C:DE:CD:F9:05:C1:68:42:F0
```

独立上传密钥仅签署 Play AAB。上传密钥可单独重置。保持两渠道的应用签名证书一致，任何应用签名密钥升级都须先评估签名谱系和不同 Android 版本的双向更新。旧包 `com.easynet.android` 不在覆盖升级范围内。

[发布与验收流程](../mobile-release.md#android-双渠道签名) · [Android 签名说明](https://developer.android.com/studio/publish/app-signing)
