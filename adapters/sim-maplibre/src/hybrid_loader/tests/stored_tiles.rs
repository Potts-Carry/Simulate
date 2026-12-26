//! What the disk keeps of a server's answers, and how it lets go of a broken one.

use std::{
    io::{Read, Write},
    net::TcpListener,
    path::PathBuf,
    sync::{
        Arc,
        atomic::{AtomicUsize, Ordering},
    },
};

use maplibre::io::source_client::{HttpClient, HttpRequest, NetworkStatus, ResourceKind};

use super::HybridTileLoader;

type Outcome = Result<(), Box<dyn std::error::Error>>;

/// Serves `answers` in turn, the last one for good, and lets them be kept for a day. Returns
/// the server's address and the number of requests it had.
fn serve(answers: &'static [(&str, &str)]) -> std::io::Result<(String, Arc<AtomicUsize>)> {
    let listener = TcpListener::bind("127.0.0.1:0")?;
    let address = format!("http://{}", listener.local_addr()?);
    let asked = Arc::new(AtomicUsize::new(0));
    let count = Arc::clone(&asked);
    std::thread::spawn(move || {
        for stream in listener.incoming() {
            let mut stream = stream?;
            let _head = stream.read(&mut [0; 4096])?;
            let turn = count.fetch_add(1, Ordering::SeqCst).min(answers.len() - 1);
            let (status, body) = answers[turn];
            write!(
                stream,
                "HTTP/1.1 {status}\r\nCache-Control: max-age=86400\r\nContent-Length: {}\r\n\
                 Connection: close\r\n\r\n{body}",
                body.len()
            )?;
        }
        std::io::Result::Ok(())
    });
    Ok((address, asked))
}

/// A folder of its own for one test, removed at the end.
struct Folder(PathBuf);

impl Folder {
    fn new(name: &str) -> Self {
        let name = format!("simulate-{name}-{}", std::process::id());
        Self(std::env::temp_dir().join(name))
    }
}

impl Drop for Folder {
    fn drop(&mut self) {
        let _absent = std::fs::remove_dir_all(&self.0);
    }
}

fn block_on(work: impl Future<Output = Outcome>) -> Outcome {
    let runtime = tokio::runtime::Builder::new_multi_thread()
        .enable_all()
        .build()?;
    runtime.block_on(work)
}

#[test]
fn a_broken_tile_is_fetched_afresh_once_it_is_forgotten() -> Outcome {
    let (server, asked) = serve(&[("200 OK", "broken"), ("200 OK", "whole")])?;
    let folder = Folder::new("broken-tile");
    let loader = HybridTileLoader::new(None, Some(folder.0.clone()));
    let req = HttpRequest::new(format!("{server}/1/2/3.png"), ResourceKind::Tile);
    block_on(async {
        for _ in 0..2 {
            assert_eq!(loader.fetch_request(&req).await?, b"broken");
        }
        assert_eq!(asked.load(Ordering::SeqCst), 1, "the disk answers");
        loader.forget_response(&req).await;
        assert_eq!(loader.fetch_request(&req).await?, b"whole");
        assert_eq!(asked.load(Ordering::SeqCst), 2);
        Ok(())
    })
}

#[test]
fn a_missing_tile_is_asked_for_again_once_it_is_forgotten() -> Outcome {
    let (server, asked) = serve(&[("404 Not Found", ""), ("200 OK", "whole")])?;
    let loader = HybridTileLoader::new(None, None);
    let req = HttpRequest::new(format!("{server}/1/2/3.png"), ResourceKind::Tile);
    block_on(async {
        for _ in 0..2 {
            let answer = loader.fetch_request(&req).await;
            assert!(answer.is_err_and(|error| error.is_not_found()));
        }
        assert_eq!(asked.load(Ordering::SeqCst), 1, "remembered as missing");
        loader.forget_response(&req).await;
        assert_eq!(loader.fetch_request(&req).await?, b"whole");
        Ok(())
    })
}

#[test]
fn without_a_network_the_disk_still_answers() -> Outcome {
    let (server, asked) = serve(&[("200 OK", "whole")])?;
    let folder = Folder::new("offline-tile");
    let [kept, other] = ["1/2/3", "1/2/4"]
        .map(|tile| HttpRequest::new(format!("{server}/{tile}.png"), ResourceKind::Tile));
    block_on(async {
        let first = HybridTileLoader::new(None, Some(folder.0.clone()));
        assert_eq!(first.fetch_request(&kept).await?, b"whole");
        let loader = HybridTileLoader::new(None, Some(folder.0.clone()));
        let offline = NetworkStatus::Offline;
        let answer = loader.fetch_request_with_status(&kept, offline).await?;
        assert_eq!(answer, b"whole");
        let answer = loader.fetch_request_with_status(&other, offline).await;
        assert!(answer.is_err_and(|error| error.is_offline()));
        assert_eq!(asked.load(Ordering::SeqCst), 1);
        Ok(())
    })
}
