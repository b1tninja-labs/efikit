//! `efikit-cli`: dump a signature list file or a variable store file as JSON.
//!
//! ```text
//! efikit-cli sigs  <file>    # a db, dbx, KEK or PK payload, with or without an authentication descriptor
//! efikit-cli store <file>    # an NVRAM file or volume holding an EDK II variable store
//! ```
//!
//! The file is read whole (at most 64 MiB), never written, and nothing is verified: no hash, no signature, no
//! certificate parse. Hash entries are printed as hex; certificates and other large entries are printed as lengths only.
//! Exit codes: 0 ok, 2 the input is not valid, 4 usage or I/O error.

use std::fmt::Write as _;
use std::process::ExitCode;

use efikit::auth::AuthV2;
use efikit::sig::{Database, SignatureList, SignatureType};
use efikit::varstore::{self, Store, StoreKind};
use efikit::{Error, Guid};

const MAX_FILE: u64 = 64 * 1024 * 1024;
/// Entries up to this many bytes are printed as hex (every hash type fits).
const HEX_LIMIT: usize = 64;

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let [command, path] = args.as_slice() else {
        eprintln!("usage: efikit-cli sigs <file> | efikit-cli store <file>");
        return ExitCode::from(4);
    };
    let bytes = match read_file(path) {
        Ok(b) => b,
        Err(e) => {
            eprintln!("efikit-cli: {path}: {e}");
            return ExitCode::from(4);
        }
    };
    let result = match command.as_str() {
        "sigs" => sigs(&bytes),
        "store" => store(&bytes),
        _ => {
            eprintln!("usage: efikit-cli sigs <file> | efikit-cli store <file>");
            return ExitCode::from(4);
        }
    };
    match result {
        Ok(json) => {
            println!("{json}");
            ExitCode::SUCCESS
        }
        Err(e) => {
            eprintln!("efikit-cli: invalid input: {e}");
            ExitCode::from(2)
        }
    }
}

fn read_file(path: &str) -> std::io::Result<Vec<u8>> {
    let len = std::fs::metadata(path)?.len();
    if len > MAX_FILE {
        return Err(std::io::Error::other(format!(
            "larger than {MAX_FILE} bytes"
        )));
    }
    std::fs::read(path)
}

fn hex(b: &[u8]) -> String {
    b.iter().fold(String::new(), |mut s, x| {
        let _ = write!(s, "{x:02x}");
        s
    })
}

fn json_str(s: &str) -> String {
    let mut out = String::from("\"");
    for c in s.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            c if (c as u32) < 0x20 => {
                let _ = write!(out, "\\u{:04x}", c as u32);
            }
            c => out.push(c),
        }
    }
    out.push('"');
    out
}

fn type_name(kind: SignatureType) -> String {
    match kind {
        SignatureType::Unknown(_) => "Unknown".to_string(),
        other => format!("{other:?}"),
    }
}

/// A signature file is a database, optionally behind an `EFI_VARIABLE_AUTHENTICATION_2` descriptor.
fn sigs(bytes: &[u8]) -> Result<String, Error> {
    let mut auth = String::from("null");
    let mut body = bytes;
    if let Ok((a, value)) = AuthV2::parse(bytes) {
        let t = a.timestamp;
        auth = format!(
            "{{\"timestamp\":\"{:04}-{:02}-{:02}T{:02}:{:02}:{:02}Z\",\"pkcs7_len\":{}}}",
            t.year,
            t.month,
            t.day,
            t.hour,
            t.minute,
            t.second,
            a.pkcs7.len()
        );
        body = value;
    }
    let lists = Database::new(body).collect::<Result<Vec<_>, _>>()?;
    let lists: Vec<String> = lists.iter().map(list_json).collect();
    Ok(format!(
        "{{\"authentication\":{auth},\"lists\":[{}]}}",
        lists.join(",")
    ))
}

fn list_json(l: &SignatureList<'_>) -> String {
    let entries: Vec<String> = l
        .signatures()
        .map(|s| {
            let data = if s.data.len() <= HEX_LIMIT {
                format!(",\"data\":\"{}\"", hex(s.data))
            } else {
                String::new()
            };
            format!(
                "{{\"owner\":\"{}\",\"data_len\":{}{data}}}",
                s.owner,
                s.data.len()
            )
        })
        .collect();
    format!(
        "{{\"type\":{},\"type_guid\":\"{}\",\"signature_size\":{},\"header_len\":{},\"entries\":[{}]}}",
        json_str(&type_name(l.kind())),
        l.kind().guid(),
        l.signature_size(),
        l.header().len(),
        entries.join(",")
    )
}

fn store(bytes: &[u8]) -> Result<String, Error> {
    let at = varstore::locate(bytes, 0).ok_or(Error::Invalid("no variable store found"))?;
    let store = Store::parse(&bytes[at..])?;
    let vars = store.variables().collect::<Result<Vec<_>, _>>()?;
    let vars: Vec<String> = vars
        .iter()
        .map(|v| {
            let name: String = v.name.chars().collect();
            let auth = v.auth.map_or_else(String::new, |a| {
                format!(
                    ",\"monotonic_count\":{},\"pub_key_index\":{},\"timestamp_year\":{}",
                    a.monotonic_count, a.pub_key_index, a.timestamp.year
                )
            });
            format!(
                "{{\"name\":{},\"vendor\":\"{}\",\"attributes\":{},\"state\":{},\"added\":{},\"data_len\":{}{auth}}}",
                json_str(&name),
                Guid::to_string(&v.vendor),
                v.attributes.0,
                v.state,
                v.is_added(),
                v.data.len()
            )
        })
        .collect();
    let kind = match store.kind {
        StoreKind::Plain => "plain",
        StoreKind::Authenticated => "authenticated",
    };
    Ok(format!(
        "{{\"offset\":{at},\"kind\":\"{kind}\",\"healthy\":{},\"variables\":[{}]}}",
        store.healthy,
        vars.join(",")
    ))
}
