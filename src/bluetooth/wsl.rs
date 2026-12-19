use base64::{Engine, engine::general_purpose::STANDARD};
fn script(path: &str, name: &str) -> String {
    include_str!("bridge.ps1")
        .replace("__BRIDGE__", &STANDARD.encode(path))
        .replace("__NAME__", &STANDARD.encode(name))
}
#[cfg_attr(test, allow(dead_code))]
pub async fn command(name: &str) -> anyhow::Result<tokio::process::Command> {
    use tokio::process::Command;
    let path = Command::new("wslpath")
        .arg("-w")
        .arg(std::env::current_dir()?.join("bridge.cs"))
        .output()
        .await?;
    anyhow::ensure!(path.status.success(), "Cannot locate bridge.cs");
    let ps = script(String::from_utf8(path.stdout)?.trim(), name);
    let encoded = STANDARD.encode(
        ps.encode_utf16()
            .flat_map(u16::to_le_bytes)
            .collect::<Vec<_>>(),
    );
    let mut cmd = Command::new("/mnt/c/Windows/System32/WindowsPowerShell/v1.0/powershell.exe");
    cmd.current_dir("/mnt/c")
        .args(["-NoProfile", "-MTA", "-EncodedCommand", &encoded]);
    Ok(cmd)
}
#[test]
fn escapes_device() {
    let device = "a’); calc; ('b";
    let ps = script("bridge.cs", device);
    assert!(!ps.contains("calc"));
    assert!(ps.contains(&STANDARD.encode(device)));
}
