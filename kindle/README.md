# Kindle Tablet · Scribe 3

**实验性软件，适配 Scribe 3 固件 5.20.1.0.2，要求设备已有 root、KMC 和 KOReader LuaJIT。** 安装前请保存笔记并备份设备。此前一次 USB 配置实验触发内核崩溃及看门狗重启，重启后需要恢复本机管理环境。当前版本校验唯一的原厂 USB 配置和 android0，使用系统脚本枚举串口。

从 Kindle 书库打开 **Kindle Tablet**。顶部显示连接状态，Clear 同步清除 Kindle 画布和电脑试笔区，Exit 关闭画板和采笔服务。笔尾用于擦除。试笔画布只保留本次会话的笔迹。

画板使用加速度计判断上沿。连续两次方向稳定后，菜单和触控区一起转向，书写时等抬笔再切换。平放时沿用上一次方向，首次平放打开时默认使用底边在左的横屏。将上沿抬起约 30° 并保持约一秒即可重新识别方向。

## Kindle 真机界面

![Kindle Scribe 3 · 100%](../docs/screenshots/kindle-100.png)

使用示例笔迹在 Kindle Scribe 3 真机上离屏渲染。

## Mac 客户端 · 压感和试笔区

桌面客户端默认跟随系统语言。可在右上角选择 English 或简体中文，客户端会记住你的选择。

![Mac 客户端 · 压感和试笔区](../docs/screenshots/macos.png)

## 顶部操作

| 按钮 | 用途 |
| --- | --- |
| Switch PC | 打开已连接电脑列表。星号表示当前目标，点 USB 或局域网地址切换，Back 返回 |
| Undo / Redo | 撤销、重做 |
| Brush / Erase | 画笔、橡皮擦 |
| [ / ] | 减小、增大笔刷，按住左右滑动可连续调整 |
| − / + / 百分比 | 缩小、放大，点百分比回到 100% 并复位平移，按住加减键左右滑动可连续调整 |
| Screen | 切到下一块显示器并使用整屏映射 |
| Clear / Exit | 清空本地和试笔画布、退出画板 |

顶部按键支持手指轻触和笔尖点按。用笔时在同一键内落笔、抬笔完成操作，移出按键可取消。手指可以在成对的笔刷键、缩放键上横向滑动调节。

### 缩放与平移

先将笔尖和笔尾移出感应范围。两指在书写区域张开或捏合，按两指间距比例连续缩放，以两指中点下方的内容为锚。两指同向移动可平移。缩放范围 25% 到 800%。顶部显示当前比例，点比例可回到初始视图。缩放后继续书写和擦除，坐标根据当前视图反算。Kindle 与当前电脑的试笔区同步视图，笔迹各自保存在本次会话中。Kindle 按采样点保留压力，缩放、平移、旋转、撤销和重做时按各段的笔宽重绘。

在 Mac 或 Windows 试笔区上方可查看百分比、点加减键或复位。按住鼠标拖动试笔画布，松手时将位置回传给 Kindle。接手的电脑收到当前视图，待机电脑保留自己的试笔数据。

“控制电脑”模式下外部应用管理自己的文档视图。捏合按距离分档发送缩放快捷键，外部应用决定缩放中心、倍率和复位动作。Kindle 的百分比表示本地视图。“快捷键”页可以为每个应用配置组合键，Mod 在 Mac 是 Command，在 Windows 是 Ctrl。

## 桌面端

打开 Kindle Tablet，先选择“试笔”查看笔迹、悬停光标、原始压力、输出压力和倾斜角。“控制电脑”模式将笔事件交给绘图软件，Kindle 隐藏本地笔迹，顶部菜单仍可操作。切回“试笔”会恢复本次会话原有的笔迹和视图。切换电脑时，Kindle 跟随当前选中的客户端模式。macOS 需在“隐私与安全性 → 辅助功能”中允许 Kindle Tablet，Windows 使用 Windows Ink。

### 屏幕映射

选择目标显示器，绿色区域表示可写范围。默认跟随 Kindle 的四向旋转，保留工具栏空间并按目标屏幕比例居中裁取。可以锁定方向、调整活动区大小及水平和垂直位置。目标屏幕断开时使用主屏，重新接入相同布局后恢复。屏幕配置按照桌面坐标识别。选择“整个桌面”可覆盖所有显示器的外接矩形。

绘图软件的纸张方向由软件管理，设备方向由画板管理。在“屏幕映射”中选定目标屏幕后，点“框选画布”，在蒙版上拖出矩形。松手后检查尺寸，可重新拖选。点“确定”或按 Enter 应用，按 Esc 保留原映射。可微调左、上、宽、高。画布视口移动或窗口重新布局后重新框选。“恢复整屏”恢复整块屏幕的绝对映射。竖版画布搭配竖放 Kindle 可利用更多板面。

### 压感与按键

从轻柔、标准、硬朗中选择预设，或调节曲线指数。落笔阈值控制开始书写所需的压力，满压阈值控制达到最大线宽所需的压力，两者用 0 到 1 的比例表示。按住笔侧键可使用原生侧键、临时切换桌面橡皮擦或关闭侧键。笔尾可以同时擦除本地画布与试笔区。橡皮曲线独立调节，抬笔辅助可稳定三像素内的抬笔位置。侧键的“精细定位”在按住期间将位移缩至四分之一，“锁定压力”维持当前按压力度，松开恢复。

### 应用配置

先切换到目标绘图软件，再回到 Kindle Tablet，点“为该应用单独配置”复制全局设置。之后前台应用变化时会自动选择相应配置。其他应用沿用全局默认。配置保存在电脑本地，切换屏幕和配置会等当前笔画结束。“配置备份与恢复”把命名快照放在 .kindle-tablet/profiles 目录，以 RON 文件保存全局配置、应用配置和按键。迁移时只复制快照文件，配对在目标电脑上单独进行。

## Scribe 3 连续悬停

“试笔”将悬停位置显示为客户端画布内的圆环。“控制电脑”将悬停位置发送到操作系统。使用独立的 AppKit 验证窗口时选择“控制电脑”，将笔尖悬在画布中央上方移动，检查青色圆环与零压力读数。

### 本次开机内自动启用

在已有 root 权限的 Scribe 3 上打开书库中的 Kindle Tablet。首次打开时，将笔移离屏幕，等待原生手写服务和笔记插件就绪。此过程可能回到书库，随后画板会自动出现。这台安装了笔记插件的设备首次加载实测约 27 秒。

启动器调用同目录下的 `hover.sh on`。脚本针对固件 5.20.1.0.2、内核 6.6.77-lab126，在设备上从原厂 Wacom 模块生成副本，分别校验原件和副本的 SHA-256。修改只涉及连续悬停报告的过滤分支。加载成功后，`/var/local/kindle-tablet/hover.active` 记录开机标识、笔设备实例和模块副本摘要。再次打开时按这三项和实时设备状态确认驱动，匹配时直接复用。

驱动作用于本次开机的全系统，关闭画板、重启 Kindle 主程序后仍有效。整机重启时系统加载原厂驱动，恢复 root 环境后再次打开画板会自动检查和加载。画板等待书写服务和阅读器就绪后，比较原生键盘与书写服务的启动时间。若键盘仍属于上一轮服务，启动器会重启键盘，让手写输入框重新注册。可从 `/tmp/kindle-tablet/app.log` 查看每次启动的检查结果。

如需在本次开机中临时恢复原厂模块，先保存书写内容、退出画板并将笔移离屏幕，再从仓库根目录执行以下命令。下次打开画板时会再次启用悬停。

```sh
ssh kindle 'sh -s off' < kindle/hover.sh
```

## 连接

打开画板后再插线。启动器通过现有 MTP gadget 准备 CDC ACM 串口，并在画板会话内抑制自动进入文件传输界面。USB 与 MTP 共用固件原有配置。退出画板会停止发送笔迹，线仍接着时保留串口。退出画板后拔线，等待 USB 会话清理，再插线可恢复系统文件传输。已进入文件传输模式时，先完成文件操作并拔线，再从书库打开画板。

使用可信电脑首次插线配对。已配对电脑通过局域网 UDP 39861 发现设备，使用 TCP 39861 和 Noise NNpsk0 传输加密笔事件。电脑标识保存在本机 client-id 文件，Wi-Fi 和 USB 两条路径共用同一标识。当前电脑插线时自动切到 USB，另一台电脑插线时作为备选目标。Switch PC 选择接收笔迹和快捷键的电脑，待机端只收状态。切换时原客户端释放笔状态。桌面端使用 Mac 的 ~/.kindle-tablet 或 Windows 的 %LOCALAPPDATA%\.kindle-tablet。设备端配对密钥保存在 /var/local/kindle-tablet/pair。

### 可选的日志清理

在本机测试的固件上，系统的 `upload_log` 调用 `showlog`，在 `/tmp` 创建 `showlog_upload_XXXXXX`。这些临时文件与画板共用 128 MiB 的内存分区。

需要自动清理时，可将 [log-guard.sh](log-guard.sh) 单独安装到 Kindle 的 `/var/local/kindle-tablet-logs/log-guard.sh`，目录和脚本均由 root 持有，权限为 700。每次整机开机后首次打开画板会启动一个清理进程，退出画板后继续运行。

每 10 分钟检查一次。系统上传程序空闲时，清理超过 30 分钟、由 root 创建且已关闭的上传临时文件。画板的 `app.log` 和 `usb.log` 各自超过 256 KiB 时保留末尾 128 KiB。这些阈值在检查时生效。

### USB 调试记录

从仓库根目录执行 `sh kindle/usb-watch.sh`，Mac 端在 dist/usb-diagnostics 下建立带时间的目录，最多十分钟采集 Kindle 内核 USB 日志、MTP 状态、连接变化与 Mac 枚举信息。Kindle 端的会话记录位于 /var/local/kindle-tablet/usb.log，上一轮系统内核日志位于 /var/local/printklogs/00.log。启动前会核对固件内核、唯一 mtpgadget 和 android0；检查失败时继续使用 Wi-Fi。

## 实现

桌面程序入口位于 src/bin/kindle-tablet.rs，复用 ratablet 的 macOS 和 Windows 输出模块。Kindle 的独立采集线程读取 32 位 evdev 事件。每次 SYN_REPORT 生成 16 字节小端快照，依次包含 X、Y、压力、倾斜 X、倾斜 Y、按键位图、消息类型和序号，每项 16 位。类型 0 表示笔事件，类型 1 表示清空试笔区，类型 2 在首字节传输当前顺时针旋转的四分之一圈数。类型 3 为单次快捷动作，4 和 5 是待机和活动心跳，6 为本地选机，7 用于电脑标识握手，8 以小端浮点数传输缩放比例及沿物理 X、Y 方向的平移量，字节 13 为物理方向。类型 9 由电脑发送，首字节 1 表示控制电脑，0 表示试笔。笔事件的第 11 字节（从 0 开始）用第 2 位标记方向有效，低两位携带同一方向。按键最低五位依次表示接触、笔尖工具、橡皮工具、侧键一、侧键二。空闲时每 200 毫秒发送状态心跳，客户端按序号和内容去重。

本机显示使用固件 5.20.1.0.2 的 Kindle StrokeRendering 接口。启动器校验 libKindleHWRCanvasShared.so 的版本摘要，画板用独立的 KindleTablet 名称注册 WetInkHandler。X11 窗口负责工具栏及画布。安装器使用现有 KMC 和 KOReader LuaJIT，备份 appreg.db 到应用目录并注册独立的 .ktablet 文件类型。

## Mac 签名与授权

本机打包脚本使用固定的应用标识 `org.kindletablet.desktop` 和登录钥匙串中的专用代码签名身份 `Kindle Tablet Local Signing`。首次运行时，在“系统设置 → 隐私与安全性 → 辅助功能”中允许 Kindle Tablet。升级时沿用同一张证书和私钥，保持应用标识及安装位置一致。可用以下命令核对签名要求中的应用标识与证书指纹。

```sh
codesign --verify --strict "dist/Kindle Tablet.app"
codesign -d -r- "dist/Kindle Tablet.app"
```

## 从仓库根目录构建

```sh
rustup target add armv7-unknown-linux-musleabihf
CARGO_TARGET_ARMV7_UNKNOWN_LINUX_MUSLEABIHF_LINKER=rust-lld cargo build --locked --release --manifest-path kindle/link/Cargo.toml --target armv7-unknown-linux-musleabihf
sh kindle/install.sh kindle
cargo build --locked --release --bin kindle-tablet
sh kindle/package.sh
```

最后一行用于 macOS 打包。Windows 原生构建时直接使用 target/release/kindle-tablet.exe。使用 --test-pad 启动试笔模式。

```sh
cargo test --locked --bin kindle-tablet
cargo test --locked --manifest-path kindle/link/Cargo.toml
```

## Kindle 橡皮擦回归验证

在原生手写模式下用笔尖画一条长线，翻转笔，用笔尾横穿长线。首次接触画布时，画板调用 DryInkManager 的 clearFrontBufferStateAll 释放原生临时墨迹，再用宽 64 像素的白色轨迹擦除画布。检查抬笔及再次落笔后交叉处保持空白，两侧线段保持完整。对比 X11 窗口和 /dev/fb0 的擦除区域。用真笔验证原生图层合成，用历史输入回放验证轨迹几何。

## Mac 独立输入验证

在默认的横向、主屏、全尺寸映射下选择“控制电脑”。从仓库根目录运行 `swift kindle/PenCheck.swift`，在白色画布内交替轻压、重压，再用笔尾擦除。测试窗口读取 AppKit 的数位笔事件，按主屏与 Kindle 横屏宽度的比例换算笔宽，并在相邻采样点之间插值。按 Esc 关闭，窗口也会在 100 秒后自动退出。


## 笔宽回归测试

从仓库根目录执行 `luajit kindle/tests/pressure.lua`，依次验证轻重轻连续笔画、200% 放大、50% 缩小、复位与笔尾擦除。

## Windows Ink 验证

在 Windows 交互桌面中运行 `cargo test --release --bin kindle-tablet -- --ignored windows_ink_roundtrip --nocapture`。测试创建独立窗口，每次投递都确认坐标仍在测试窗口内，并从 Windows 的指针消息中读回压力、倾斜与笔尾标志。笔尾靠近时设置倒置，接触后加上橡皮擦标志。
