//! Persistent, integrity-checked model downloads. Network failures keep the prefix.
use reqwest::{Client, StatusCode};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::{
    fs,
    path::{Path, PathBuf},
};
use tokio::{
    fs::File,
    io::{AsyncReadExt, AsyncWriteExt},
};

#[derive(Default, Serialize, Deserialize)]
struct Checkpoint {
    sha256: String,
    total: Option<u64>,
}

pub fn partial_path(path: &Path) -> PathBuf {
    path.with_extension("gguf.part")
}
fn metadata_path(path: &Path) -> PathBuf {
    path.with_extension("gguf.part.json")
}
fn checkpoint(path: &Path) -> Option<Checkpoint> {
    serde_json::from_slice(&fs::read(metadata_path(path)).ok()?).ok()
}
pub fn saved_progress(path: &Path) -> (u64, Option<u64>) {
    (
        fs::metadata(partial_path(path))
            .map(|m| m.len())
            .unwrap_or(0),
        checkpoint(path).and_then(|m| m.total),
    )
}
pub fn remove_partial(path: &Path) -> Result<(), String> {
    for file in [partial_path(path), metadata_path(path)] {
        match fs::remove_file(file) {
            Ok(()) => {}
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
            Err(e) => return Err(e.to_string()),
        }
    }
    Ok(())
}

fn sha_header(headers: &reqwest::header::HeaderMap, name: &str) -> Option<String> {
    let s = headers
        .get(name)?
        .to_str()
        .ok()?
        .trim_matches('"')
        .to_ascii_lowercase();
    (s.len() == 64 && s.bytes().all(|c| c.is_ascii_hexdigit())).then_some(s)
}

pub async fn response(
    client: &Client,
    source: &str,
    offset: u64,
) -> Result<(reqwest::Response, String), String> {
    let mut url = reqwest::Url::parse(source).map_err(|e| e.to_string())?;
    let scheme = url.scheme().to_string();
    let mut hash = None;
    for hop in 0..10 {
        let mut request = client
            .get(url.clone())
            .header("Accept-Encoding", "identity");
        // The resolve SHA-256 identifies content, unlike a CDN's transient ETag.
        // Check it before appending; If-Range would unnecessarily reset on CDN changes.
        if offset > 0 {
            request = request.header("Range", format!("bytes={offset}-"));
        }
        let result = request
            .send()
            .await
            .map_err(|_| "无法连接模型下载源，请重试。")?;
        if hash.is_none() {
            hash = sha_header(result.headers(), "x-linked-etag").or_else(|| {
                if hop == 0 {
                    sha_header(result.headers(), "etag")
                } else {
                    None
                }
            });
        }
        if result.status().is_redirection() {
            let target = result
                .headers()
                .get("location")
                .and_then(|v| v.to_str().ok())
                .ok_or("模型下载缺少跳转地址。")?;
            url = url.join(target).map_err(|_| "模型下载跳转地址无效。")?;
            if url.scheme() != scheme {
                return Err("模型下载拒绝降低连接安全性。".into());
            }
            continue;
        }
        if !matches!(
            result.status(),
            StatusCode::OK | StatusCode::PARTIAL_CONTENT | StatusCode::RANGE_NOT_SATISFIABLE
        ) {
            return Err(format!(
                "模型下载源暂时不可用（HTTP {}），请重试。",
                result.status().as_u16()
            ));
        }
        return Ok((
            result,
            hash.ok_or("下载源未提供文件 SHA-256，无法验证模型。")?,
        ));
    }
    Err("模型下载跳转次数过多。".into())
}

fn range(value: &str) -> Option<(u64, u64, u64)> {
    let (span, total) = value.strip_prefix("bytes ")?.split_once('/')?;
    let (start, end) = span.split_once('-')?;
    let (start, end, total) = (start.parse().ok()?, end.parse().ok()?, total.parse().ok()?);
    (start <= end && end < total).then_some((start, end, total))
}

async fn verify(path: &Path, expected: &str) -> Result<bool, String> {
    let mut file = File::open(path).await.map_err(|e| e.to_string())?;
    let mut digest = Sha256::new();
    let mut buffer = vec![0; 1024 * 1024];
    let mut first = true;
    loop {
        let size = file.read(&mut buffer).await.map_err(|e| e.to_string())?;
        if first {
            if size < 4 || &buffer[..4] != b"GGUF" {
                return Ok(false);
            }
            first = false;
        }
        if size == 0 {
            break;
        }
        digest.update(&buffer[..size]);
    }
    Ok(format!("{:x}", digest.finalize()) == expected)
}

pub async fn download(
    client: &Client,
    source: &str,
    destination: &Path,
    mut progress: impl FnMut(u64, Option<u64>, bool),
) -> Result<(), String> {
    if destination.is_file()
        && fs::metadata(destination)
            .map(|m| m.len() >= 4)
            .unwrap_or(false)
    {
        return Ok(());
    }
    let partial = partial_path(destination);
    let saved = checkpoint(destination);
    let mut offset = if saved.is_some() {
        saved_progress(destination).0
    } else {
        0
    };
    progress(offset, saved.as_ref().and_then(|m| m.total), false);
    for _ in 0..2 {
        let (mut result, expected) = response(client, source, offset).await?;
        if offset > 0 && saved.as_ref().map_or(true, |m| m.sha256 != expected) {
            offset = 0;
            continue;
        }
        let content_range = result
            .headers()
            .get("content-range")
            .and_then(|v| v.to_str().ok())
            .unwrap_or("");
        let total;
        if result.status() == StatusCode::RANGE_NOT_SATISFIABLE {
            total = content_range
                .strip_prefix("bytes */")
                .and_then(|v| v.parse::<u64>().ok());
            if offset == 0 || total != Some(offset) {
                offset = 0;
                continue;
            }
        } else {
            if result.status() == StatusCode::PARTIAL_CONTENT {
                let (start, end, size) =
                    range(content_range).ok_or("下载范围无效，已保留进度，请重试。")?;
                if start != offset
                    || result
                        .content_length()
                        .is_some_and(|n| n != end - start + 1)
                {
                    return Err("下载范围与已有进度不一致，已保留进度，请重试。".into());
                }
                total = Some(size);
            } else {
                // Server ignored Range: overwrite, never append a full response.
                offset = 0;
                total = result.content_length();
            }
            // Truncate before publishing metadata for a new file identity.
            let mut file = tokio::fs::OpenOptions::new()
                .create(true)
                .write(true)
                .append(offset > 0)
                .truncate(offset == 0)
                .open(&partial)
                .await
                .map_err(|e| e.to_string())?;
            fs::write(
                metadata_path(destination),
                serde_json::to_vec(&Checkpoint {
                    sha256: expected.clone(),
                    total,
                })
                .map_err(|e| e.to_string())?,
            )
            .map_err(|e| e.to_string())?;
            progress(offset, total, false);
            let received = async {
                while let Some(bytes) = result
                    .chunk()
                    .await
                    .map_err(|_| "网络中断，已保留下载进度，点击重试即可继续。")?
                {
                    if total.is_some_and(|n| offset + bytes.len() as u64 > n) {
                        return Err("下载数据超过声明长度，请重试。".to_string());
                    }
                    file.write_all(&bytes)
                        .await
                        .map_err(|e| format!("无法写入模型：{e}"))?;
                    offset += bytes.len() as u64;
                    progress(offset, total, false);
                }
                Ok::<(), String>(())
            }
            .await;
            // Flush even on stream failure so the next request starts at durable bytes.
            file.flush().await.map_err(|e| e.to_string())?;
            file.sync_all().await.map_err(|e| e.to_string())?;
            drop(file);
            received?;
            if total.is_some_and(|n| n != offset) {
                return Err("下载未完成，已保留进度，点击重试即可继续。".into());
            }
        }
        if !verify(&partial, &expected).await? {
            remove_partial(destination)?;
            return Err("模型校验失败，损坏数据已清除，请重新下载。".into());
        }
        tokio::fs::rename(&partial, destination)
            .await
            .map_err(|e| e.to_string())?;
        let _ = fs::remove_file(metadata_path(destination));
        progress(offset, total, true);
        return Ok(());
    }
    Err("下载源的文件已变化，请重试。已保存的模型不受影响。".into())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::{Read, Write};
    fn server(
        responses: Vec<(u16, String, Vec<u8>)>,
    ) -> (String, std::thread::JoinHandle<Vec<String>>) {
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let url = format!("http://{}/model", listener.local_addr().unwrap());
        let thread = std::thread::spawn(move || {
            let mut requests = vec![];
            for (code, headers, body) in responses {
                let (mut socket, _) = listener.accept().unwrap();
                socket
                    .set_read_timeout(Some(std::time::Duration::from_secs(5)))
                    .unwrap();
                let mut data = vec![];
                while !data.ends_with(b"\r\n\r\n") {
                    let mut b = [0; 1];
                    socket.read_exact(&mut b).unwrap();
                    data.extend(b);
                }
                requests.push(String::from_utf8(data).unwrap().to_lowercase());
                write!(
                    socket,
                    "HTTP/1.1 {code} Test\r\n{headers}Connection: close\r\n\r\n"
                )
                .unwrap();
                socket.write_all(&body).unwrap();
                socket.flush().unwrap();
                // Ensure the client receives a prefix before the connection drops.
                std::thread::sleep(std::time::Duration::from_millis(80));
            }
            requests
        });
        (url, thread)
    }
    fn client() -> Client {
        Client::builder()
            .no_proxy()
            .redirect(reqwest::redirect::Policy::none())
            .read_timeout(std::time::Duration::from_secs(3))
            .build()
            .unwrap()
    }
    fn data() -> Vec<u8> {
        [b"GGUF".as_slice(), &[42; 100]].concat()
    }
    fn headers(bytes: &[u8], length: usize) -> String {
        format!(
            "ETag: \"{:x}\"\r\nContent-Length: {length}\r\n",
            Sha256::digest(bytes)
        )
    }
    fn seed(path: &Path, bytes: &[u8], prefix: usize) {
        fs::write(partial_path(path), &bytes[..prefix]).unwrap();
        fs::write(
            metadata_path(path),
            serde_json::to_vec(&Checkpoint {
                sha256: format!("{:x}", Sha256::digest(bytes)),
                total: Some(bytes.len() as u64),
            })
            .unwrap(),
        )
        .unwrap();
    }
    #[test]
    fn retries_after_multiple_disconnects_continue_exactly_at_saved_bytes() {
        let bytes = data();
        let dir = tempfile::tempdir().unwrap();
        let dest = dir.path().join("model.gguf");
        let (url, thread) = server(vec![
            (200, headers(&bytes, 104), bytes[..20].to_vec()),
            (
                206,
                format!("{}Content-Range: bytes 20-103/104\r\n", headers(&bytes, 84)),
                bytes[20..48].to_vec(),
            ),
            (
                206,
                format!("{}Content-Range: bytes 48-103/104\r\n", headers(&bytes, 56)),
                bytes[48..].to_vec(),
            ),
        ]);
        crate::host::async_runtime::block_on(async {
            for expected in [20, 48] {
                assert!(download(&client(), &url, &dest, |_, _, _| {})
                    .await
                    .is_err());
                assert_eq!(saved_progress(&dest), (expected, Some(104)));
                assert!(!dest.exists());
            }
            // A new client and a fresh function call use only persisted state.
            download(&client(), &url, &dest, |_, _, _| {})
                .await
                .unwrap();
        });
        assert_eq!(fs::read(&dest).unwrap(), bytes);
        assert!(!metadata_path(&dest).exists());
        let requests = thread.join().unwrap();
        assert!(!requests[0].contains("range:"));
        assert!(requests[1].contains("range: bytes=20-"));
        assert!(requests[2].contains("range: bytes=48-"));
    }
    #[test]
    fn changed_file_restarts_and_ignored_range_never_duplicates_bytes() {
        for changed in [false, true] {
            let bytes = data();
            let dir = tempfile::tempdir().unwrap();
            let dest = dir.path().join("model.gguf");
            let old = if changed {
                [b"GGUF".as_slice(), &[1; 100]].concat()
            } else {
                bytes.clone()
            };
            seed(&dest, &old, 20);
            let mut responses = vec![(200, headers(&bytes, 104), bytes.clone())];
            if changed {
                responses.push((200, headers(&bytes, 104), bytes.clone()));
            }
            let (url, thread) = server(responses);
            crate::host::async_runtime::block_on(download(&client(), &url, &dest, |_, _, _| {}))
                .unwrap();
            assert_eq!(fs::read(dest).unwrap(), bytes);
            let requests = thread.join().unwrap();
            assert!(requests[0].contains("range: bytes=20-"));
            if changed {
                assert!(!requests[1].contains("range:"));
            }
        }
    }
    #[test]
    fn complete_partial_is_verified_on_416() {
        let bytes = data();
        let dir = tempfile::tempdir().unwrap();
        let dest = dir.path().join("model.gguf");
        seed(&dest, &bytes, 104);
        let (url, thread) = server(vec![(
            416,
            format!("{}Content-Range: bytes */104\r\n", headers(&bytes, 0)),
            vec![],
        )]);
        crate::host::async_runtime::block_on(download(&client(), &url, &dest, |_, _, _| {}))
            .unwrap();
        assert_eq!(fs::read(dest).unwrap(), bytes);
        thread.join().unwrap();
    }
    #[test]
    fn bad_range_and_http_errors_preserve_existing_prefix() {
        for code in [206, 503] {
            let bytes = data();
            let dir = tempfile::tempdir().unwrap();
            let dest = dir.path().join("model.gguf");
            seed(&dest, &bytes, 20);
            let (url, thread) = server(vec![(
                code,
                format!("{}Content-Range: bytes 19-103/104\r\n", headers(&bytes, 85)),
                bytes[19..].to_vec(),
            )]);
            assert!(crate::host::async_runtime::block_on(download(
                &client(),
                &url,
                &dest,
                |_, _, _| {}
            ))
            .is_err());
            assert_eq!(fs::read(partial_path(&dest)).unwrap(), bytes[..20]);
            thread.join().unwrap();
        }
    }
    #[test]
    fn checksum_failure_discards_bad_prefix_instead_of_retrying_it_forever() {
        let bytes = data();
        let dir = tempfile::tempdir().unwrap();
        let dest = dir.path().join("model.gguf");
        seed(&dest, &bytes, 20);
        let (url, thread) = server(vec![(
            206,
            format!("{}Content-Range: bytes 20-103/104\r\n", headers(&bytes, 84)),
            vec![0; 84],
        )]);
        assert!(crate::host::async_runtime::block_on(download(
            &client(),
            &url,
            &dest,
            |_, _, _| {}
        ))
        .is_err());
        assert!(!dest.exists());
        assert!(!partial_path(&dest).exists());
        thread.join().unwrap();
    }
}
