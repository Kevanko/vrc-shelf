// SPDX-License-Identifier: MPL-2.0
//! Route local activations to the running window. Never execute incoming commands.
use super::*;
use std::sync::mpsc::{Receiver, sync_channel};
const LIMIT: usize = 16384;
pub fn argument(args: impl Iterator<Item = std::ffi::OsString>) -> String {
    let mut args = args;
    let Some(first) = args.next() else {
        return String::new();
    };
    let arg = if first == "link" {
        args.next().unwrap_or_default()
    } else {
        first
    };
    if args.next().is_some() {
        return String::new();
    }
    arg.into_string()
        .ok()
        .filter(|s| s.len() <= LIMIT)
        .unwrap_or_default()
}
pub fn parse(input: &str) -> Option<Value> {
    if input.len() > LIMIT || input.chars().any(|c| c.is_control()) {
        return None;
    }
    let path = Path::new(input);
    if path.is_absolute() && !input.starts_with(r"\") && !input.starts_with("//") {
        let ext = path.extension()?.to_str()?;
        if ext.eq_ignore_ascii_case("alcomtemplate") {
            return Some(json!({"op":"vpm_template_save","source":path}));
        }
        if ext.eq_ignore_ascii_case("alcomrepositories") || ext.eq_ignore_ascii_case("alcomrepos") {
            return Some(json!({"op":"vpm_preview_repos","path":path}));
        }
        return None;
    }
    let mut u = url::Url::parse(input).ok()?;
    if !matches!(u.scheme(), "vcc" | "alcom")
        || u.host_str() != Some("vpm")
        || u.path() != "/addRepo"
        || !u.username().is_empty()
        || u.password().is_some()
        || u.port().is_some()
        || u.fragment().is_some()
    {
        return None;
    }
    if u.query_pairs().any(|(k, v)| {
        !matches!(k.as_ref(), "url" | "headers[]") || v.chars().any(|c| c.is_control())
    }) {
        return None;
    }
    let mut urls = u.query_pairs().filter(|(k, _)| k == "url");
    let remote = url::Url::parse(&urls.next()?.1).ok()?;
    if urls.next().is_some()
        || remote.scheme() != "https"
        || !remote.username().is_empty()
        || remote.password().is_some()
        || remote.fragment().is_some()
    {
        return None;
    }
    u.set_scheme("vcc").ok()?;
    Some(json!({"op":"vpm_preview_repos","link":u.as_str()}))
}
pub fn listen(ctx: egui::Context, first: String) -> Receiver<String> {
    let (tx, rx) = sync_channel(16);
    if !first.is_empty() {
        let _ = tx.try_send(first);
    }
    #[cfg(windows)]
    std::thread::spawn(move || {
        let Ok(rt) = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
        else {
            return;
        };
        rt.block_on(async {
            let Ok(mut pipe) = server(&address()) else {
                return;
            };
            loop {
                if pipe.connect().await.is_err() {
                    break;
                }
                if let Ok(Ok(s)) =
                    tokio::time::timeout(std::time::Duration::from_secs(2), receive(&mut pipe))
                        .await
                {
                    if tx.try_send(s).is_ok() {
                        ctx.request_repaint();
                    }
                }
                if pipe.disconnect().is_err() {
                    break;
                }
            }
        })
    });
    rx
}
#[cfg(windows)]
use tokio::net::windows::named_pipe::{ClientOptions, NamedPipeServer, ServerOptions};
#[cfg(windows)]
fn address() -> String {
    use sha2::{Digest, Sha256};
    let hash = Sha256::digest(
        std::env::var_os("LOCALAPPDATA")
            .unwrap_or_default()
            .as_encoded_bytes(),
    );
    format!(r"\\.\pipe\VRCShelf-{}", hex::encode(&hash[..12]))
}
#[cfg(windows)]
fn server(name: &str) -> std::io::Result<NamedPipeServer> {
    ServerOptions::new()
        .first_pipe_instance(true)
        .reject_remote_clients(true)
        .create(name)
}
#[cfg(windows)]
async fn receive(pipe: &mut NamedPipeServer) -> std::io::Result<String> {
    use tokio::io::{AsyncReadExt, AsyncWriteExt};
    let n = pipe.read_u32().await? as usize;
    if n > LIMIT {
        return Err(std::io::ErrorKind::InvalidInput.into());
    }
    let mut bytes = vec![0; n];
    pipe.read_exact(&mut bytes).await?;
    let msg = String::from_utf8(bytes).map_err(|_| std::io::ErrorKind::InvalidData)?;
    pipe.write_u8(1).await?;
    let _ = pipe.read_u8().await;
    Ok(msg)
}
#[cfg(windows)]
async fn deliver(name: &str, msg: &str) -> std::io::Result<()> {
    use std::os::windows::io::AsRawHandle;
    use sysinfo::{Pid, ProcessRefreshKind, ProcessesToUpdate, System, UpdateKind};
    use tokio::io::{AsyncReadExt, AsyncWriteExt};
    use windows::Win32::{Foundation::HANDLE, System::Pipes::GetNamedPipeServerProcessId};
    let mut pipe = ClientOptions::new().open(name)?;
    let mut pid = 0;
    unsafe {
        GetNamedPipeServerProcessId(HANDLE(pipe.as_raw_handle()), &mut pid)?;
    }
    let pid = Pid::from_u32(pid);
    let mut sys = System::new().map_err(std::io::Error::other)?;
    let _ = sys.refresh_processes_specifics(
        ProcessesToUpdate::Some(&[pid]),
        false,
        ProcessRefreshKind::nothing().with_exe(UpdateKind::Always),
    );
    if sys.process(pid).and_then(|p| p.exe()) != Some(std::env::current_exe()?.as_path()) {
        return Err(std::io::ErrorKind::PermissionDenied.into());
    }
    pipe.write_u32(msg.len() as u32).await?;
    pipe.write_all(msg.as_bytes()).await?;
    pipe.read_u8().await?;
    pipe.write_u8(1).await?;
    Ok(())
}
#[cfg(windows)]
pub fn forward(msg: &str) {
    let Ok(rt) = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
    else {
        return;
    };
    rt.block_on(async {
        let _ = tokio::time::timeout(std::time::Duration::from_secs(4), async {
            for _ in 0..40 {
                match deliver(&address(), msg).await {
                    Ok(()) => break,
                    Err(e)
                        if e.kind() == std::io::ErrorKind::NotFound
                            || e.raw_os_error() == Some(231) =>
                    {
                        tokio::time::sleep(std::time::Duration::from_millis(75)).await
                    }
                    _ => break,
                }
            }
        })
        .await;
    })
}
#[cfg(windows)]
pub fn register() -> std::io::Result<()> {
    use winreg::{RegKey, enums::HKEY_CURRENT_USER};
    let user = RegKey::predef(HKEY_CURRENT_USER);
    let exe = std::env::current_exe()?;
    let (prog, _) = user.create_subkey(r"Software\Classes\VRCShelfPlus.URL")?;
    prog.set_value("", &"VRC Shelf")?;
    prog.set_value("URL Protocol", &"")?;
    prog.create_subkey(r"shell\open\command")?
        .0
        .set_value("", &format!(r#""{}" link "%1""#, exe.display()))?;
    let path = r"Software\VRCShelfPlus\Capabilities";
    let (caps, _) = user.create_subkey(path)?;
    caps.set_value("ApplicationName", &"VRC Shelf")?;
    caps.set_value("ApplicationDescription", &"VRC Shelf - VPM")?;
    for scheme in ["vcc", "alcom"] {
        caps.create_subkey("URLAssociations")?
            .0
            .set_value(scheme, &"VRCShelfPlus.URL")?;
    }
    let (file, _) =
        user.create_subkey(r"Software\Classes\VRCShelfPlus.Import\shell\open\command")?;
    file.set_value("", &format!(r#""{}" "%1""#, exe.display()))?;
    for ext in [".alcomrepositories", ".alcomtemplate"] {
        caps.create_subkey("FileAssociations")?
            .0
            .set_value(ext, &"VRCShelfPlus.Import")?;
    }
    user.create_subkey(r"Software\RegisteredApplications")?
        .0
        .set_value("VRC Shelf", &path)
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn activation_filters() {
        for scheme in ["alcom", "vcc"] {
            let s = format!("{scheme}://vpm/addRepo?url=https%3A%2F%2Fexample.org%2Findex.json");
            assert!(
                parse(&s).unwrap()["link"]
                    .as_str()
                    .unwrap()
                    .starts_with("vcc://")
            );
        }
        for s in [
            "https://example.org",
            "vcc://vpm/remove",
            "vcc://u@vpm/addRepo",
            "vcc://vpm/addRepo?url=x%0ay",
            "x.exe",
        ] {
            assert!(parse(s).is_none());
        }
        let path = std::env::temp_dir().join("Test [1].alcomrepositories");
        assert_eq!(parse(path.to_str().unwrap()).unwrap()["path"], json!(path));
    }
    #[cfg(windows)]
    #[test]
    fn local_handoff() {
        let rt = tokio::runtime::Builder::new_multi_thread()
            .worker_threads(2)
            .enable_all()
            .build()
            .unwrap();
        rt.block_on(async {
            let name = format!("{}-{}", address(), uuid::Uuid::new_v4());
            let mut pipe = server(&name).unwrap();
            let receiver = tokio::spawn(async move {
                pipe.connect().await.unwrap();
                receive(&mut pipe).await.unwrap()
            });
            let msg = "vcc://vpm/addRepo?url=https://example.org/repo";
            tokio::time::timeout(std::time::Duration::from_secs(4), deliver(&name, msg))
                .await
                .unwrap()
                .unwrap();
            assert_eq!(receiver.await.unwrap(), msg);
        });
    }
}

#[cfg(all(test, windows))]
#[test]
fn second_process() {
    let rt = tokio::runtime::Builder::new_multi_thread()
        .worker_threads(2)
        .enable_all()
        .build()
        .unwrap();
    let msg = "vcc://vpm/addRepo?url=https://example.org/repo";
    if let Ok(name) = std::env::var("SHELF_TEST_PIPE") {
        assert!(name.starts_with(&address()) && name.len() > address().len());
        rt.block_on(async {
            tokio::time::timeout(std::time::Duration::from_secs(5), deliver(&name, msg))
                .await
                .unwrap()
                .unwrap()
        });
        return;
    }
    rt.block_on(async {
        let name = format!("{}-{}", address(), uuid::Uuid::new_v4());
        let mut pipe = server(&name).unwrap();
        let mut p = std::process::Command::new(std::env::current_exe().unwrap())
            .args(["--exact", "links::second_process"])
            .env("SHELF_TEST_PIPE", &name)
            .spawn()
            .unwrap();
        let result = tokio::time::timeout(std::time::Duration::from_secs(8), async {
            pipe.connect().await.unwrap();
            receive(&mut pipe).await.unwrap()
        })
        .await;
        assert!(p.wait().unwrap().success());
        assert_eq!(result.unwrap(), msg);
    });
}
