use notify_rust::Notification;

pub fn notify_error(title: &str, body: &str) {
    eprintln!("[VoxL ERROR] {title}: {body}");
    let _ = Notification::new()
        .appname("VoxL")
        .summary(title)
        .body(body)
        .icon("dialog-error")
        .timeout(6000)
        .show();
}

pub fn notify_warning(title: &str, body: &str) {
    eprintln!("[VoxL WARN] {title}: {body}");
    let _ = Notification::new()
        .appname("VoxL")
        .summary(title)
        .body(body)
        .icon("dialog-warning")
        .timeout(5000)
        .show();
}
