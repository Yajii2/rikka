use std::collections::HashMap;
use std::path::Path;
use std::sync::Arc;

use rikka_net::{CancelToken, Client};
use sha2::{Digest, Sha256};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpListener;
use wine_install::{Error, Installer, Package};

async fn serve(files: HashMap<String, Vec<u8>>) -> String {
    let listener = TcpListener::bind("127.0.0.1:0")
        .await
        .expect("a port is free");
    let address = listener.local_addr().expect("the socket has an address");
    let files = Arc::new(files);
    tokio::spawn(async move {
        while let Ok((mut stream, _)) = listener.accept().await {
            let files = Arc::clone(&files);
            tokio::spawn(async move {
                let mut head = Vec::new();
                let mut byte = [0_u8; 1];
                while !head.ends_with(b"\r\n\r\n") {
                    match stream.read(&mut byte).await {
                        Ok(1) => head.push(byte[0]),
                        _ => return,
                    }
                }
                let text = String::from_utf8_lossy(&head).into_owned();
                let path = text.split_whitespace().nth(1).unwrap_or_default();
                let (status, body) = match files.get(path) {
                    Some(body) => ("200 OK", body.clone()),
                    None => ("404 Not Found", Vec::new()),
                };
                let header = format!(
                    "HTTP/1.1 {status}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                    body.len()
                );
                let _ = stream.write_all(header.as_bytes()).await;
                let _ = stream.write_all(&body).await;
                let _ = stream.flush().await;
            });
        }
    });
    format!("http://{address}")
}

fn tool_archive(version: &str) -> Vec<u8> {
    let encoder = flate2::write::GzEncoder::new(Vec::new(), flate2::Compression::fast());
    let mut builder = tar::Builder::new(encoder);
    let mut file = tar::Header::new_gnu();
    file.set_entry_type(tar::EntryType::Regular);
    file.set_mode(0o755);
    file.set_size(version.len() as u64);
    builder
        .append_data(&mut file, "Tool-1/proton", version.as_bytes())
        .unwrap();
    let mut link = tar::Header::new_gnu();
    link.set_entry_type(tar::EntryType::Symlink);
    link.set_mode(0o777);
    link.set_size(0);
    builder
        .append_link(
            &mut link,
            "Tool-1/files/share/default_pfx/dosdevices/z:",
            "/",
        )
        .unwrap();
    builder.into_inner().unwrap().finish().unwrap()
}

fn package(base: &str, name: &str, bytes: &[u8]) -> Package {
    Package {
        url: format!("{base}/{name}"),
        file_name: name.to_owned(),
        sha256: rikka_types::hex::encode(Sha256::digest(bytes)),
    }
}

fn holds_proton(root: &Path) -> bool {
    root.join("proton").is_file()
}

#[tokio::test]
async fn installs_verbatim_tree_and_replaces_previous_one() {
    let first = tool_archive("first");
    let second = tool_archive("second");
    let base = serve(HashMap::from([
        ("/first.tar.gz".to_owned(), first.clone()),
        ("/second.tar.gz".to_owned(), second.clone()),
    ]))
    .await;
    let folder = tempfile::tempdir().unwrap();
    let downloads = folder.path().join("downloads");
    let into = folder.path().join("runners").join("Tool-1");
    let installer = Installer::new(Client::new(), &downloads);

    for (name, bytes, content) in [
        ("first.tar.gz", &first, "first"),
        ("second.tar.gz", &second, "second"),
    ] {
        installer
            .install(
                &package(&base, name, bytes),
                &into,
                holds_proton,
                CancelToken::new(),
                |_| {},
            )
            .await
            .unwrap();
        assert_eq!(
            std::fs::read_to_string(into.join("proton")).unwrap(),
            content
        );
    }
    assert_eq!(
        std::fs::read_link(into.join("files/share/default_pfx/dosdevices/z:")).unwrap(),
        Path::new("/")
    );
    let leftovers: Vec<_> = std::fs::read_dir(folder.path().join("runners"))
        .unwrap()
        .map(|entry| entry.unwrap().file_name())
        .collect();
    assert_eq!(leftovers, ["Tool-1"]);
    assert_eq!(std::fs::read_dir(&downloads).unwrap().count(), 0);
}

#[tokio::test]
async fn failed_installs_keep_the_installed_tree() {
    let good = tool_archive("good");
    let base = serve(HashMap::from([("/good.tar.gz".to_owned(), good.clone())])).await;
    let folder = tempfile::tempdir().unwrap();
    let into = folder.path().join("Tool-1");
    let installer = Installer::new(Client::new(), folder.path().join("downloads"));
    installer
        .install(
            &package(&base, "good.tar.gz", &good),
            &into,
            holds_proton,
            CancelToken::new(),
            |_| {},
        )
        .await
        .unwrap();

    let mut corrupt = package(&base, "good.tar.gz", &good);
    corrupt.sha256 = rikka_types::hex::encode(Sha256::digest(b"other"));
    let result = installer
        .install(&corrupt, &into, holds_proton, CancelToken::new(), |_| {})
        .await;
    assert!(matches!(result, Err(Error::Download { .. })), "{result:?}");

    let result = installer
        .install(
            &package(&base, "good.tar.gz", &good),
            &into,
            |_| false,
            CancelToken::new(),
            |_| {},
        )
        .await;
    assert!(matches!(result, Err(Error::Layout { .. })), "{result:?}");

    assert_eq!(
        std::fs::read_to_string(into.join("proton")).unwrap(),
        "good"
    );
}
