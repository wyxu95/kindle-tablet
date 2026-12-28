#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Language {
    #[default]
    System,
    English,
    Chinese,
}
impl Language {
    pub fn from_saved(value: Option<&str>) -> Self {
        match value {
            Some("zh-CN") => Self::Chinese,
            Some("en") => Self::English,
            _ => Self::System,
        }
    }
    pub fn resolve(self, locale: &str) -> Self {
        if self != Self::System {
            return self;
        }
        let primary = locale.split(['-', '_', '.']).next().unwrap_or_default();
        if primary.eq_ignore_ascii_case("zh") {
            Self::Chinese
        } else {
            Self::English
        }
    }
    pub fn code(self) -> &'static str {
        match self {
            Self::System => "system",
            Self::English => "en",
            Self::Chinese => "zh-CN",
        }
    }
    pub fn name(self, lang: Self) -> &'static str {
        match self {
            Self::System => lang.text("System"),
            Self::English => "English",
            Self::Chinese => "简体中文",
        }
    }
    pub fn text(self, english: &str) -> &str {
        if self != Self::Chinese {
            return english;
        }
        match english {
            "System" => "跟随系统",
            "Invalid computer ID" => "电脑标识损坏",
            "USB handshake failed" => "USB 握手失败",
            "Connect by USB to pair for the first time." => "首次连接请插入 USB 数据线",
            "Reconnect by USB to pair again." => "请重新插线配对",
            "Open Kindle Tablet in your Kindle library." => "请打开 Kindle 书库中的 Kindle Tablet",
            "Waiting for the tablet" => "等待设备响应",
            "USB connected" => "USB 已连接",
            "Wi-Fi connected" => "Wi-Fi 已连接",
            "Connecting…" => "正在连接",
            "Undo" => "撤销",
            "Redo" => "重做",
            "Brush" => "画笔",
            "Eraser" => "橡皮擦",
            "Brush smaller" => "减小笔刷",
            "Brush larger" => "增大笔刷",
            "Zoom out" => "缩小",
            "Zoom in" => "放大",
            "Reset zoom" => "重置缩放",
            "Could not create keyboard events" => "创建按键事件失败",
            "Mapping or pressure settings are out of range." => "映射或压感参数超出范围",
            "Backup & restore" => "配置备份与恢复",
            "Use letters, numbers, hyphens or underscores." => "名称可包含文字、数字、横线或下划线",
            "Export" => "导出快照",
            "Backup saved" => "已导出",
            "Import & restore" => "导入并恢复",
            "Backup restored" => "已恢复",
            "Application profile" => "应用配置",
            "Global defaults" => "全局默认",
            "Remove profile" => "删除此应用配置",
            "Mapping" => "屏幕映射",
            "Pen & buttons" => "压感与按键",
            "Shortcuts" => "快捷键",
            "Mod is Command on Mac and Ctrl on Windows. Leave a field blank to disable it." => {
                "Mod 对应 Mac 的 ⌘、Windows 的 Ctrl。空白表示关闭。"
            }
            "Reset shortcuts" => "恢复快捷键",
            "Combine Mod, Shift, Alt or Ctrl with a letter, digit, [ ] - =, Space, Tab or Esc." => {
                "支持 Mod、Shift、Alt、Ctrl 加字母、数字、[ ] - =、Space、Tab、Esc。"
            }
            "Display" => "目标显示器",
            "Main" => "主屏",
            "Left" => "左侧",
            "Right" => "右侧",
            "Above" => "上方",
            "Below" => "下方",
            "All displays" => "整个桌面",
            "Select canvas" => "框选画布",
            "Drag to select the canvas" => "拖动鼠标框选画布",
            "Minimum size is 30 × 30" => "最小范围为 30 × 30",
            "Apply (Enter)" => "确定 (Enter)",
            "Cancel (Esc)" => "取消 (Esc)",
            "Full display" => "恢复整屏",
            "Left / Top" => "左 / 上",
            "Width / Height" => "宽 / 高",
            "Rotation" => "方向",
            "Follow Kindle" => "跟随 Kindle",
            "Keep aspect ratio" => "保持宽高比",
            "Area size" => "区域大小",
            "Horizontal" => "水平位置",
            "Vertical" => "垂直位置",
            "Soft" => "轻柔",
            "Standard" => "标准",
            "Firm" => "硬朗",
            "Gamma" => "曲线指数",
            "Threshold" => "落笔阈值",
            "Max pressure" => "满压阈值",
            "Eraser curve" => "橡皮曲线",
            "Tip-up assist (3 px)" => "抬笔辅助（3 像素内）",
            "Hold the pen button" => "按住笔侧键",
            "Native" => "原生侧键",
            "Off" => "关闭",
            "Precision ¼" => "精细定位 ¼",
            "Pressure hold" => "锁定压力",
            "Reset profile" => "恢复本配置默认值",
            "Allow Accessibility" => "授权辅助功能",
            "Test pad" => "试笔",
            "Control computer" => "控制电脑",
            "Clear pad" => "清空试笔区",
            "Side button" => "侧键",
            "Drawing" => "书写",
            "Hovering" => "悬停",
            "Idle" => "待机",
            "Pen input is active. Switch to your drawing app to start drawing." => {
                "已选择系统笔输入。切换到绘图软件后可直接书写。"
            }
            "Allow Kindle Tablet in System Settings → Privacy & Security → Accessibility." => {
                "请在系统设置中允许 Kindle Tablet 使用辅助功能。"
            }
            "Reset" => "复位",
            "Add profile for" => "添加应用配置",
            "Report rate" => "最近报告率",
            "Dropped frames" => "本次连接缺帧",
            "Pressure" => "压力",
            "Tilt" => "倾斜",
            "Drag to pan" => "拖动画布",
            "Brush size" => "笔刷",
            "USB standby" => "USB 待切换",
            "Wi-Fi standby" => "Wi-Fi 待切换",
            _ => english,
        }
    }
}

#[test]
fn default_and_saved_language() {
    let default = Language::from_saved(None);
    assert_eq!(default, Language::System);
    assert_eq!(Language::from_saved(Some("unknown")), default);
    for locale in ["zh-Hans-CN", "ZH_TW", "zh"] {
        assert_eq!(default.resolve(locale).text("Test pad"), "试笔");
    }
    for locale in ["en-CN", "de-DE", ""] {
        assert_eq!(default.resolve(locale), Language::English);
    }
    for lang in [Language::System, Language::English, Language::Chinese] {
        assert_eq!(Language::from_saved(Some(lang.code())), lang);
    }
    assert_eq!(Language::English.resolve("zh-CN"), Language::English);
    assert_eq!(Language::Chinese.resolve("en-US"), Language::Chinese);
}
