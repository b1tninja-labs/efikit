//! End-to-end tests of the `efikit-cli` binary on hand-built files (written to the temp directory, never into the
//! repository). No real image or dump is used.

use std::path::PathBuf;
use std::process::{Command, Output};

fn run(args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_efikit-cli"))
        .args(args)
        .output()
        .unwrap()
}

fn temp(name: &str, bytes: &[u8]) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("efikit-cli-test-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join(name);
    std::fs::write(&path, bytes).unwrap();
    path
}

fn stdout(o: &Output) -> String {
    String::from_utf8(o.stdout.clone()).unwrap()
}

const SHA256_TYPE: [u8; 16] = [
    0x26, 0x16, 0xc4, 0xc1, 0x4c, 0x50, 0x92, 0x40, 0xac, 0xa9, 0x41, 0xf9, 0x36, 0x93, 0x43, 0x28,
];
const X509_TYPE: [u8; 16] = [
    0xa1, 0x59, 0xc0, 0xa5, 0xe4, 0x94, 0xa7, 0x4a, 0x87, 0xb5, 0xab, 0x15, 0x5c, 0x2b, 0xf0, 0x72,
];

fn list(kind: [u8; 16], sig_size: u32, entries: &[Vec<u8>]) -> Vec<u8> {
    let total = 28 + entries.iter().map(Vec::len).sum::<usize>();
    let mut v = kind.to_vec();
    v.extend_from_slice(&u32::try_from(total).unwrap().to_le_bytes());
    v.extend_from_slice(&0u32.to_le_bytes());
    v.extend_from_slice(&sig_size.to_le_bytes());
    for e in entries {
        v.extend_from_slice(e);
    }
    v
}

fn entry(owner: u8, data: &[u8]) -> Vec<u8> {
    let mut v = vec![owner; 16];
    v.extend_from_slice(data);
    v
}

fn database() -> Vec<u8> {
    let mut db = list(
        SHA256_TYPE,
        48,
        &[entry(0xa1, &[0xab; 32]), entry(0xb2, &[0x01; 32])],
    );
    db.extend_from_slice(&list(X509_TYPE, 16 + 100, &[entry(0xc3, &[0x30; 100])]));
    db
}

#[test]
fn sigs_prints_every_list_and_entry() {
    let p = temp("db.bin", &database());
    let o = run(&["sigs", p.to_str().unwrap()]);
    assert_eq!(o.status.code(), Some(0));
    let out = stdout(&o);
    assert!(out.contains("\"authentication\":null"), "{out}");
    assert!(out.contains("\"type\":\"Sha256\""), "{out}");
    assert!(
        out.contains("\"type_guid\":\"c1c41626-504c-4092-aca9-41f936934328\""),
        "{out}"
    );
    assert!(
        out.contains(&format!("\"data\":\"{}\"", "ab".repeat(32))),
        "{out}"
    );
    assert!(
        out.contains("\"owner\":\"a1a1a1a1-a1a1-a1a1-a1a1-a1a1a1a1a1a1\""),
        "{out}"
    );
    assert!(out.contains("\"type\":\"X509\""), "{out}");
    // A 100-byte certificate is a length only, never bytes.
    assert!(out.contains("\"data_len\":100}"), "{out}");
    assert!(!out.contains(&"30".repeat(100)), "{out}");
    assert_eq!(out.matches('\n').count(), 1);
}

#[test]
fn sigs_reads_an_authentication_descriptor() {
    let mut file = vec![0u8; 16];
    file[..2].copy_from_slice(&2010u16.to_le_bytes());
    file[2] = 3;
    file[3] = 6;
    let mut cert = vec![0u8; 8 + 16 + 3];
    cert[..4].copy_from_slice(&27u32.to_le_bytes());
    cert[4..6].copy_from_slice(&0x0200u16.to_le_bytes());
    cert[6..8].copy_from_slice(&0x0ef1u16.to_le_bytes());
    cert[8..24].copy_from_slice(&[
        0x9d, 0xd2, 0xaf, 0x4a, 0xdf, 0x68, 0xee, 0x49, 0x8a, 0xa9, 0x34, 0x7d, 0x37, 0x56, 0x65,
        0xa7,
    ]);
    file.extend_from_slice(&cert);
    file.extend_from_slice(&database());
    let p = temp("update.bin", &file);
    let o = run(&["sigs", p.to_str().unwrap()]);
    assert_eq!(o.status.code(), Some(0));
    let out = stdout(&o);
    assert!(
        out.contains("\"timestamp\":\"2010-03-06T00:00:00Z\",\"pkcs7_len\":3"),
        "{out}"
    );
    assert!(out.contains("\"type\":\"Sha256\""), "{out}");
}

fn variable(name: &str, data: &[u8]) -> Vec<u8> {
    let mut n: Vec<u8> = name.encode_utf16().flat_map(u16::to_le_bytes).collect();
    n.extend_from_slice(&[0, 0]);
    let mut v = vec![0xAA, 0x55, 0x3f, 0];
    v.extend_from_slice(&7u32.to_le_bytes());
    v.extend_from_slice(&u32::try_from(n.len()).unwrap().to_le_bytes());
    v.extend_from_slice(&u32::try_from(data.len()).unwrap().to_le_bytes());
    v.extend_from_slice(&[0x11; 16]);
    v.extend_from_slice(&n);
    v.extend_from_slice(data);
    while v.len() % 4 != 0 {
        v.push(0xff);
    }
    v
}

fn store_file() -> Vec<u8> {
    let body = [
        variable("Boot0001", &[1, 2, 3]),
        variable("odd\"name\\", &[]),
    ]
    .concat();
    let mut v = vec![0xffu8; 0x20]; // stands in for a volume header
    let mut header = vec![
        0x16, 0x36, 0xcf, 0xdd, 0x75, 0x32, 0x64, 0x41, 0x98, 0xb6, 0xfe, 0x85, 0x70, 0x7f, 0xfe,
        0x7d,
    ];
    header.extend_from_slice(&u32::try_from(28 + body.len() + 16).unwrap().to_le_bytes());
    header.extend_from_slice(&[0x5a, 0xfe, 0, 0, 0, 0, 0, 0]);
    v.extend_from_slice(&header);
    v.extend_from_slice(&body);
    v.extend_from_slice(&[0xff; 16]);
    v
}

#[test]
fn store_lists_the_variables() {
    let p = temp("nvram.fd", &store_file());
    let o = run(&["store", p.to_str().unwrap()]);
    assert_eq!(
        o.status.code(),
        Some(0),
        "{}",
        String::from_utf8_lossy(&o.stderr)
    );
    let out = stdout(&o);
    assert!(
        out.starts_with("{\"offset\":32,\"kind\":\"plain\",\"healthy\":true,"),
        "{out}"
    );
    assert!(out.contains("\"name\":\"Boot0001\""), "{out}");
    assert!(
        out.contains("\"vendor\":\"11111111-1111-1111-1111-111111111111\""),
        "{out}"
    );
    assert!(
        out.contains("\"attributes\":7,\"state\":63,\"added\":true,\"data_len\":3"),
        "{out}"
    );
    // Quote and backslash in a name are escaped.
    assert!(out.contains("\"name\":\"odd\\\"name\\\\\""), "{out}");
}

#[test]
fn invalid_input_exits_2_and_usage_or_io_errors_exit_4() {
    let bad = temp(
        "bad.bin",
        &[
            1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15, 16, 17, 18, 19, 20, 21, 22, 23, 24,
            25, 26, 27, 28, 29, 30,
        ],
    );
    assert_eq!(run(&["sigs", bad.to_str().unwrap()]).status.code(), Some(2));
    assert_eq!(
        run(&["store", bad.to_str().unwrap()]).status.code(),
        Some(2)
    );
    assert_eq!(run(&["sigs", "does-not-exist.bin"]).status.code(), Some(4));
    assert_eq!(run(&[]).status.code(), Some(4));
    assert_eq!(
        run(&["frobnicate", bad.to_str().unwrap()]).status.code(),
        Some(4)
    );
    assert_eq!(run(&["sigs"]).status.code(), Some(4));
}

#[test]
fn the_file_is_not_modified() {
    let bytes = database();
    let p = temp("unchanged.bin", &bytes);
    let before = std::fs::metadata(&p).unwrap().modified().unwrap();
    assert_eq!(run(&["sigs", p.to_str().unwrap()]).status.code(), Some(0));
    assert_eq!(std::fs::read(&p).unwrap(), bytes);
    assert_eq!(std::fs::metadata(&p).unwrap().modified().unwrap(), before);
}

#[test]
fn a_file_over_the_size_cap_is_refused_before_it_is_read() {
    let p = temp("huge.bin", &vec![0u8; 64 * 1024 * 1024 + 1]);
    let o = run(&["sigs", p.to_str().unwrap()]);
    assert_eq!(o.status.code(), Some(4));
    assert!(String::from_utf8_lossy(&o.stderr).contains("larger than"));
    std::fs::remove_file(p).unwrap();
}
