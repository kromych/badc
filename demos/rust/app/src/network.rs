//! A server and one client for each station. A message is its length in four bytes and the
//! compressed lines of JSON; the answer is its hash in Base64.

use std::io::{BufRead, BufReader, Read, Write};
use std::sync::Arc;

use anyhow::{Context, Result, ensure};
use base64::Engine;
use base64::engine::general_purpose::STANDARD_NO_PAD;
use dashmap::DashMap;
use flate2::Compression;
use flate2::read::GzDecoder;
use flate2::write::GzEncoder;
use sha2::{Digest, Sha256};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::{TcpListener, TcpStream};
use tokio::sync::mpsc;

use crate::config::Config;
use crate::measure::Reading;

/// The readings in one message.
const BATCH: usize = 64;

/// What the server has received.
pub struct Received {
    pub readings: Vec<Reading>,
    /// The messages and bytes of each station.
    pub traffic: DashMap<String, (u32, usize)>,
}

fn pack(readings: &[Reading]) -> Result<Vec<u8>> {
    let mut encoder = GzEncoder::new(Vec::new(), Compression::best());
    for reading in readings {
        serde_json::to_writer(&mut encoder, reading)?;
        encoder.write_all(b"\n")?;
    }
    Ok(encoder.finish()?)
}

fn unpack(message: &[u8]) -> Result<Vec<Reading>> {
    let mut decoder = GzDecoder::new(message);
    let lines = BufReader::new(decoder.by_ref()).lines();
    lines
        .map(|line| serde_json::from_str(&line?).context("a line is not a reading"))
        .collect()
}

fn receipt(message: &[u8]) -> String {
    STANDARD_NO_PAD.encode(Sha256::digest(message))
}

async fn serve(
    mut stream: TcpStream,
    to: mpsc::Sender<Vec<Reading>>,
    traffic: Arc<DashMap<String, (u32, usize)>>,
) -> Result<()> {
    loop {
        let len = stream.read_u32().await? as usize;
        if len == 0 {
            return Ok(());
        }
        let mut message = vec![0; len];
        stream.read_exact(&mut message).await?;
        stream.write_all(receipt(&message).as_bytes()).await?;
        let readings = unpack(&message)?;
        if let Some(first) = readings.first() {
            let mut entry = traffic.entry(first.station.clone()).or_default();
            entry.0 += 1;
            entry.1 += readings.len();
        }
        to.send(readings).await?;
    }
}

async fn send(address: std::net::SocketAddr, readings: Vec<Reading>) -> Result<()> {
    let mut stream = TcpStream::connect(address).await?;
    for batch in readings.chunks(BATCH) {
        let message = pack(batch)?;
        stream.write_u32(message.len().try_into()?).await?;
        stream.write_all(&message).await?;
        let expected = receipt(&message);
        let mut answer = vec![0; expected.len()];
        stream.read_exact(&mut answer).await?;
        ensure!(answer == expected.as_bytes(), "the server has read something else");
    }
    stream.write_u32(0).await?;
    Ok(())
}

/// Sends what the stations have made through the network of this machine.
pub async fn exchange(config: &Config, made: Vec<Vec<Reading>>) -> Result<Received> {
    let accepted = config.stations.values().zip(made).filter_map(|(station, readings)| {
        config.protocol.matches(&station.version).then_some(readings)
    });
    let accepted: Vec<_> = accepted.collect();
    let listener = TcpListener::bind(("127.0.0.1", 0)).await?;
    let address = listener.local_addr()?;
    let traffic = Arc::new(DashMap::new());
    let (to, mut from) = mpsc::channel(4);
    let count = accepted.len();
    let server = tokio::spawn({
        let traffic = Arc::clone(&traffic);
        async move {
            let mut connections = Vec::new();
            for _ in 0..count {
                let (stream, _) = listener.accept().await?;
                connections.push(tokio::spawn(serve(stream, to.clone(), Arc::clone(&traffic))));
            }
            drop(to);
            for connection in connections {
                connection.await??;
            }
            anyhow::Ok(())
        }
    });
    let clients: Vec<_> = (accepted.into_iter()).map(|r| tokio::spawn(send(address, r))).collect();
    let mut readings = Vec::new();
    while let Some(batch) = from.recv().await {
        readings.extend(batch);
    }
    for client in clients {
        client.await??;
    }
    server.await??;
    let traffic = Arc::into_inner(traffic).context("a connection is still open")?;
    // The connections deliver in any order.
    readings.sort_by(|a, b| (a.at, &a.station).cmp(&(b.at, &b.station)));
    Ok(Received { readings, traffic })
}
