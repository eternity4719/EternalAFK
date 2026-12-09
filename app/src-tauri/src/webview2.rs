//! 界面靠 WebView2 运行时显示:Win11 自带,Win10 大多随 Edge 装好了,Windows Server 和精简系统通常没有。
//! 启动前用 wry 的 `webview_version()` 查(Tauri 判断装没装用的也是它)。做法照炉大师:只弹窗提示,程序自己不联网下载。

#[cfg(windows)]
pub fn available() -> bool {
    wry::webview_version().is_ok()
}

#[cfg(not(windows))]
pub fn available() -> bool {
    true
}

/// 缺 WebView2:提示去装,点"确定"用浏览器打开微软官方的在线安装程序下载地址
#[cfg(windows)]
pub fn prompt_install() {
    use windows::Win32::UI::Shell::ShellExecuteW;
    use windows::Win32::UI::WindowsAndMessaging::{IDOK, MB_ICONWARNING, MB_OKCANCEL, MessageBoxW, SW_SHOWNORMAL};
    use windows::core::w;

    let answer = unsafe {
        MessageBoxW(
            None,
            w!(
                "这台电脑缺少 Microsoft Edge WebView2 运行时,永恒挂机需要它来显示界面。Windows Server 和精简版系统通常不带。\n\n点“确定”下载微软官方的 WebView2 安装程序(约 2 MB),装好后再打开永恒挂机。"
            ),
            w!("永恒挂机"),
            MB_OKCANCEL | MB_ICONWARNING,
        )
    };
    if answer != IDOK {
        return;
    }
    unsafe {
        ShellExecuteW(
            None,
            w!("open"),
            w!("https://go.microsoft.com/fwlink/p/?LinkId=2124703"),
            None,
            None,
            SW_SHOWNORMAL,
        );
    }
}

#[cfg(not(windows))]
pub fn prompt_install() {}

/// 其它启动失败:把错误原样弹出来(发布版没有控制台,不能无声闪退)
#[cfg(windows)]
pub fn report_startup_error(error: &str) {
    use windows::Win32::UI::WindowsAndMessaging::{MB_ICONERROR, MB_OK, MessageBoxW};
    use windows::core::{HSTRING, w};

    let text = HSTRING::from(format!("永恒挂机启动失败:\n\n{error}"));
    unsafe {
        MessageBoxW(None, &text, w!("永恒挂机"), MB_OK | MB_ICONERROR);
    }
}

#[cfg(not(windows))]
pub fn report_startup_error(error: &str) {
    eprintln!("永恒挂机启动失败:{error}");
}
