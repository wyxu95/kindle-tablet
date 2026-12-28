# Kindle Tablet 与 Wacom Intuos Pro 对齐清单

2026-12-28 · Kindle Scribe 3、固件 5.20.1.0.2 · 以 [Wacom Intuos Pro Medium 2025，PTK-670](https://estore.wacom.com/en-us/wacom-intuos-pro-medium-m-ptk670k0a.html) 和 Pro Pen 3 为硬件基准。软件功能取自 Wacom Center 和驱动帮助，具体选项按设备、笔型、平台和应用核实。下列优先级与验收方法是项目建议。

## 已验证的基础

| 项目 | 现有证据 | 适用范围 |
|---|---|---|
| 悬停、接触、抬笔 | 连续悬停 5.079 秒得到 2,437 帧。独立 AppKit 窗口另一轮收到 1,740 个零压力悬停事件 | Kindle 驱动与 Mac Wi-Fi 实测。两段记录分别测量设备报告及应用收件 |
| 压感、倾斜、橡皮 | Mac 独立原生窗口收到 44 个笔尖事件、84 个笔尾事件及两次抬笔。压力和倾斜随输入变化 | AppKit 事件层 |
| 映射、配置 | Mac 识别左侧 1512×982、主屏 1920×1200 和右侧 1200×1920。切换右侧屏、轻柔曲线、侧键橡皮后重开，配置保留 | 面板与配置持久化 |
| 连接 | Mac Wi-Fi 加密直连、退出重开自动重连。Mac 实机 USB 串口握手、连续笔输入、退出重开保留连接，Windows 10 x64 实机发现、加密握手、试笔视图回传及 Windows Ink 独立窗口测试通过 | 分别记录软件测试与设备实测 |
| 本地手写 | 原生 WetInk 跟笔、擦除、清空同步、四向菜单、启动时检查悬停驱动 | Kindle 实机 |

Wacom 的[规格表第 3 页](https://cdn-media.wacom.com/-/media/files/downloads/product-support/ipis/pen-tablets/wacom-intuos-pro-2025/ipi_en.pdf#page=3)列出 8,192 级压感和 263 × 148 mm 有效区。Scribe 的 evdev 压力范围为 0–4095，表示 4,096 个原始取值。当前 Windows 输出转换为 0–1024，Mac 输出归一化压力。有效压力精度、起笔力和延迟应分开测量。2025 款 Intuos Pro [采用笔输入，未提供触控](https://support.wacom.com/hc/en-us/articles/29420137402007-Does-the-Wacom-Intuos-Pro-2025-have-touch-functionality)，Kindle 触屏可用于扩展操作。

## P0 · 先验收生产绘画

| 要求 | Kindle Tablet 现状 | 通过条件 |
|---|---|---|
| Mac、Windows 绘图软件兼容 | CoreGraphics、Windows Synthetic Pen 两个输出后端 | 在两平台各用 Krita 和 Photoshop 测试同一套笔刷。记录系统、软件版本、输入接口、压感、倾斜、橡皮和悬停，按应用给出结果 |
| Windows 输入接口 | Windows 10 Build 19044 测试窗口收到落笔、抬笔、压力 256/768、倾斜 15°/−12°、笔尾悬停标志 2 和接触标志 6 | 先验证原生 Windows Ink；将 [WinTab](https://developer-docs.wacom.com/docs/icbt/windows/wintab/wintab-overview/) 应用单列，按目标软件覆盖情况决定是否增加适配 |
| 有线优先和恢复 | USB CDC ACM、USB 配对、局域网发现、加密 TCP 已实现 | Mac、Windows 各用真实 USB 线验证枚举、首次配对、拔线转 Wi-Fi、插线切回、退出后 MTP 文件传输；补测先插线再开画板 |
| 连续绘制与断线安全 | 固定容量发送队列、重复帧去重、退出时释放笔状态；本地加速传输 864,000 个加密报告逐帧比对通过 | 快速圆圈、轻重渐变、点按、连续书写半小时、笔尖按下时断网。检查断笔、意外连线、卡住按下、自动恢复和首笔 |
| 跟手与精度 | 已测原始采样与系统收件 | 同一台电脑、相同刷新率、笔刷、缩放和防抖设置，与 PTK-670 并排测量。分别记录 USB 与 Wi-Fi 的笔尖至画面延迟中位数和 P95、静止抖动、九点落笔偏差及慢斜线误差 |

## P1 · 让常用操作留在笔下

| Wacom 参照 | 当前能力 | 建议验收 |
|---|---|---|
| [笔键和快捷操作](https://101.wacom.com/UserHelp/en/ButtonFunctions.htm) | 原生侧键、按住擦除、精细定位、压力锁定、关闭及按应用键盘组合 | 任意键盘组合、修饰键、右键、中键、撤销、重做、抓手、平移、滚动和缩放；换应用、断线、退出均释放按键 |
| [ExpressKeys 和双拨轮](https://estore.wacom.com/en-us/wacom-intuos-pro-medium-m-ptk670k0a.html) | 顶栏含九个可映射动作、调节区域、Screen、Switch PC、Clear 和 Exit | 以可自定义触屏键和两条可切换调节条覆盖常用动作。分别调笔刷大小、缩放和旋转，验证左右手使用及掌触防误按 |
| [径向菜单与网格面板](https://101.wacom.com/UserHelp/en/OSSCreating.htm) | 桌面配置面板 | 按笔键在光标附近打开菜单，支持划选、取消、按应用换布局 |
| [Display Toggle](https://101.wacom.com/UserHelp/en/DisplayToggle_Full.htm) 和 [高级映射](https://101.wacom.com/UserHelp/en/MappingAdvanced_Full.htm) | 单屏选择、板面裁剪、比例、旋转、整桌面、两角取点及一键切屏 | 一键轮换指定屏幕、全部桌面、屏幕局部矩形。用当前三屏验证负坐标、竖屏、热插拔及抬笔切换 |
| [高级笔设置](https://101.wacom.com/UserHelp/en/AdvancedPenEraser_Con_Full.htm) | 曲线指数、落笔阈值、满压阈值、独立橡皮曲线、抬笔辅助和试笔 | 分离橡皮与笔尖参数，补充悬空按键与按键加点按、双击距离和抬笔辅助。压感锁定、精细模式按住生效，松开恢复 |

## P2 · 配置与维护

- [应用配置](https://101.wacom.com/UserHelp/en/AppSpecificSettings_Full.htm) 已支持全局与按应用保存。验收时用两个绘图软件反复切换，确认配置隔离、默认回退和笔画中途切换行为。
- [鼠标模式](https://101.wacom.com/UserHelp/en/MappingAdvanced_Full.htm) 增加相对定位、速度和加速度，验证提笔重新定位时光标保持原位。
- [备份恢复](https://101.wacom.com/UserHelp/en/WCBackupRestore.htm) 补充命名快照、导入导出、跨机迁移，单独保管配对凭据。
- [驱动诊断](https://101.wacom.com/UserHelp/en/WCSupport.htm) 补充连接质量、固件版本、授权、实时报告率、序号缺口及故障恢复，提供仅含统计数据的诊断导出。
- [多主机切换](https://support.wacom.com/hc/en-us/articles/29420449416471-How-do-I-use-the-Wacom-Intuos-Pro-2025-USB-Bluetooth-Selector) 可用 USB 与已配对局域网主机选择来实现。切换时先向原电脑发送抬笔，再让新电脑接收输入。

## P3 · 多主机与双指手势

Switch PC 已在实体 Mac（USB）与 Windows（Wi-Fi）之间双向切换。从 Windows 试笔区放大至 120%，Kindle 与切换后的 Mac 都收到 120%。Mac 端放大到 144% 并拖动后，Kindle 测试圆发生平移，直径保持 225 像素。真实双指开合回放产生 188 次视图变化，按两指中点计算的锚点误差为零。笔靠近时同一组触摸数据产生零次视图变化。WinTab 和各绘图软件按独立项目验收。

## 工程入口

[桌面事件循环](../src/bin/kindle-tablet.rs) · [坐标和压感](../src/bin/tablet/mapping.rs) · [控制面板](../src/bin/tablet/panel.rs) · [Mac 输出](../src/platform_macos.rs) · [Windows 输出](../src/platform_windows.rs) · [设备采笔](link/src/pen.rs) · [连接管理](link/src/main.rs) · [使用说明](README.md)
