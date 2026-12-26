# EasyNet Pro 买断方案（待验证）

已确定免费基础版与一次性购买。当前 0.13.6 没有内购，以下功能与价格均为提案，不用于当前商店宣传。

## 上架前提

个人开发者与商店账号资格需要分别核对。当前 Android 使用 VpnService，[Google 账号要求](https://support.google.com/googleplay/android-developer/answer/13634885)将获准使用它的应用列为组织账号必选项。[Apple 审核指南 5.4](https://developer.apple.com/app-store/review/guidelines/#vpn-apps)对提供 VPN 服务的应用要求组织注册。自备节点的客户端应向 Apple 核实适用性，同时检查首次使用或购买前的数据披露。未获得确认前，不假定个人账号可以发布现有版本。仅管理服务器的版本需要真实移除隧道能力并重新评估，不能仅改文案。个人身份也不能代替交易者声明。

## 功能边界

- 免费保留已有连接、订阅、扫码、分流、测速、服务器管理、单机部署与回滚、手动备份恢复、日志导出和费用查看。已创建的数据始终可读取、导出、删除。安全更新不收费。
- Pro 第一项新增能力建议为多机巡检。用户选择服务器，预览只读检查范围，一次检查版本、服务状态和证书有效期，按异常优先排序，导出脱敏报告。免费可单机检查并预览示例报告。首次选择多机执行时说明权益及价格。先验证价值，再考虑配置模板、跨机器费用比较。批量写入不在首版内。
- 不出售节点、流量、带宽或第三方云资源。购买范围建议限定于原商店对应应用，跨端互通和 GitHub 分发另行设计。若用户普遍只管理一台服务器，应先验证单机配置差异和恢复预检的需求。
- Apple 非消耗型内购、Play 一次性非消耗商品。价格取自商店。购买、恢复、待处理、退款、撤销和离线场景都需测试。待付款不解锁，核验后再授权并按商店要求完成交易。断网不影响已建立的连接。平台负责商店交互，共享核心负责功能权限，不能只隐藏按钮或信任本地布尔值。新增后端核验前复核隐私披露。当前 AGPL 源码可用，收费价值应来自便利、维护和官方分发。

## 价格实验

[Shadowrocket 美区](https://apps.apple.com/us/app/shadowrocket/id932747118) 为 $2.99，[ServerCat 美区](https://apps.apple.com/us/app/servercat-ssh-terminal-vps/id1501532023) 终身版 $18.99。两者面向不同需求，不能由其价格推算本项目购买率。

以 $9.99 为研究基准，比较 $6.99、$14.99。先邀请单机及多机用户分别演示上次排障过程，记录耗时和替代工具；比较逐台操作和巡检原型。每位参与者只看一个随机价位，明确告知概念测试、不收款。记录各组人数、实际完成数、愿意以该价购买的人数和拒绝理由。封测 12 人只适合发现问题。沙盒购买只证明流程可用。

正式上线后按地区、渠道、用户类型分别比较每位看到报价用户的净收入、退款和支持工时。样本不足时不宣布胜出。假设 1000 人看到报价，$9.99 有 30 单，则毛收入 $299.70；$6.99 需 43 单，$14.99 需 20 单才可达到同等毛收入。未扣平台费用、税费、退款及未来维护成本。

## 不送审时的自动化

- Play 用 ruby tools/play_version_exists.rb com.easynet.app 1306 "$PLAY_JSON" 查询版本（CI 的 `store-readiness.yml` 使用 EasyRelease `play-version@android-v0.5.0` 同一只读逻辑）。一次性商品用 [list](https://developers.google.com/android-publisher/api-ref/rest/v3/monetization.onetimeproducts/list) 读取。HTTP 204 记录为无返回内容。禁止将错误视为不存在。
- ASC 可用 gh workflow run asc-metadata.yml --ref main -f task=check-store。检查每一项输出，脚本容许部分命令失败。避免用公开 CI 输出含私人审核资料的原始响应。只读草稿检查工作流 `store-readiness.yml` 使用 EasyRelease `apple-store@apple-v0.9.0`（只输出缺项字段名）。
- 商店素材在本地校验。Play 的 [edits.commit](https://developers.google.com/android-publisher/api-ref/rest/v3/edits/commit) 不能保证只存草稿。不要在有人编辑 Console 时并发创建 edit。当前禁止提交、发布、激活商品、创建标签或运行上传工作流。

### 只读检查与本地导出

从仓库根目录运行。默认不联网。导出目录必须尚不存在，文件按 fastlane supply 元数据布局组织，不运行 supply。

```sh
python3 tools/store_readiness.py
python3 tools/store_readiness.py --export "$HOME/Downloads/EasyNet-store-$(cat VERSION)"
python3 tools/store_readiness.py --play   # PLAY_JSON 指向服务账号 JSON
python3 tools/store_readiness.py --apple  # ASC_KEY_PATH、ASC_KEY_ID、ASC_ISSUER_ID
python3 tools/test_store_readiness.py
```

- 本地检查文案长度、PNG 文件头、尺寸、体积及截图数量，不检查图片内容。优先修正文案源文件，不直接维护导出副本。
- Play 只查询 VERSION 对应的 generatedApks，不能据此判断轨道、审核或 Console 草稿状态。没有创建 edit 或执行 commit。
- Apple 读取 EasyNet 的 iOS 和 macOS 待提交版本，检查关联构建、审核联系人字段、描述与支持链接。仅报告缺失字段名。无待提交版本也会提示缺项，不代表现有发布异常。
- 退出码 0 表示所选检查通过，1 表示远端缺项，2 表示检查失败。通过也不代表账号资格和合规声明已完成。
- 工作流进入 main 后手动运行 `gh workflow run store-readiness.yml --ref main`。Linux 任务沿用现有 Secrets。没有发布步骤。不要用发布工作流代替这一检查。
