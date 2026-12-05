//! Firmware volume and FFS rows (`fv.*`, `ffs.*`) plus the blocked `store.*` stubs. Every volume is
//! **hand-built** from PI 1.9 Vol 3 3.2.1.1 and 3.2.3.1 with derived offsets (`docs/sources.md`); no real volume was
//! available.

use efikit::Error;
use efikit::ffs::{self, ATTRIB_LARGE_FILE, state};
use efikit::fv::{FFS2_GUID, FFS3_GUID, FsKind, FvAttributes, FvHeader};

/// A volume header with one block-map entry: 56 + 8 + 8 = 72 bytes, followed by `tail` and padded to `fv_length`.
fn volume(fs: [u8; 16], attributes: u32, ext_offset: u16, fv_length: u64) -> Vec<u8> {
    let mut v = vec![0u8; 72];
    v[16..32].copy_from_slice(&fs);
    v[32..40].copy_from_slice(&fv_length.to_le_bytes());
    v[40..44].copy_from_slice(b"_FVH");
    v[44..48].copy_from_slice(&attributes.to_le_bytes());
    v[48..50].copy_from_slice(&72u16.to_le_bytes());
    v[52..54].copy_from_slice(&ext_offset.to_le_bytes());
    v[55] = 2;
    v[56..60].copy_from_slice(&4u32.to_le_bytes());
    v[60..64].copy_from_slice(&0x1000u32.to_le_bytes());
    let sum = v.chunks_exact(2).fold(0u16, |a, c| {
        a.wrapping_add(u16::from_le_bytes([c[0], c[1]]))
    });
    v[50..52].copy_from_slice(&0u16.wrapping_sub(sum).to_le_bytes());
    v.resize(usize::try_from(fv_length).unwrap(), 0xff);
    v
}

fn ffs2() -> [u8; 16] {
    *FFS2_GUID.as_bytes()
}

fn fix_checksum(v: &mut [u8]) {
    let sum = v[..72].chunks_exact(2).fold(0u16, |a, c| {
        a.wrapping_add(u16::from_le_bytes([c[0], c[1]]))
    });
    let cur = u16::from_le_bytes([v[50], v[51]]);
    v[50..52].copy_from_slice(&cur.wrapping_sub(sum).to_le_bytes());
}

#[test]
fn fv_header() {
    let v = volume(ffs2(), 0x800, 0, 0x4000);
    let h = FvHeader::parse(&v).unwrap();
    assert_eq!(
        (h.fv_length, h.header_length, h.ext_header_offset),
        (0x4000, 72, 0)
    );
    let map: Vec<_> = h.block_map().collect();
    assert_eq!(map.len(), 2);
    assert_eq!(map[0].map(|e| (e.num_blocks, e.length)), Some((4, 0x1000)));
    assert_eq!(map[1], None);

    let mut bad = v.clone();
    bad[40] = b'X';
    assert!(matches!(FvHeader::parse(&bad), Err(Error::Invalid(_))));
    let mut bad = v.clone();
    bad[56] ^= 1; // checksum no longer sums to zero
    assert!(matches!(FvHeader::parse(&bad), Err(Error::Invalid(_))));
    let mut bad = v.clone();
    bad[55] = 3;
    fix_checksum(&mut bad);
    assert!(matches!(FvHeader::parse(&bad), Err(Error::Invalid(_))));
    let mut bad = v.clone();
    bad[54] = 1;
    fix_checksum(&mut bad);
    assert!(matches!(FvHeader::parse(&bad), Err(Error::Invalid(_))));
    // Odd or tiny HeaderLength.
    for len in [71u16, 73, 64, 0] {
        let mut bad = v.clone();
        bad[48..50].copy_from_slice(&len.to_le_bytes());
        fix_checksum(&mut bad);
        assert!(FvHeader::parse(&bad).is_err(), "{len}");
    }
    // FvLength past the buffer is a truncated file; below the header is invalid.
    assert_eq!(FvHeader::parse(&v[..0x3000]).unwrap_err(), Error::Truncated);
    let mut bad = v.clone();
    bad[32..40].copy_from_slice(&70u64.to_le_bytes());
    fix_checksum(&mut bad);
    assert!(matches!(FvHeader::parse(&bad), Err(Error::Invalid(_))));
    // No {0,0} terminator inside the header.
    let mut bad = v.clone();
    bad[64] = 1;
    fix_checksum(&mut bad);
    assert!(matches!(FvHeader::parse(&bad), Err(Error::Invalid(_))));
    assert_eq!(FvHeader::parse(&v[..30]).unwrap_err(), Error::Truncated);
}

#[test]
fn fv_attrs() {
    assert!(FvAttributes(0x800).erase_polarity());
    assert!(!FvAttributes(0x400).erase_polarity());
    assert_eq!(FvAttributes::ERASE_POLARITY, 0x800);
    assert_eq!(FvAttributes::ALIGNMENT, 0x001f_0000);
    assert_eq!(FvAttributes(0x0004_0800).alignment_exponent(), 4);
    assert_eq!(FvAttributes(0x001f_0000).alignment_exponent(), 31);
    let h = volume(ffs2(), 0x800, 0, 0x2000);
    assert!(FvHeader::parse(&h).unwrap().attributes.erase_polarity());
}

#[test]
fn fv_ext() {
    // Extension at 0x48: FvName (16), ExtHeaderSize (4), then a USED_SIZE entry {size 8, type 3, UsedSize u32}.
    let mut v = volume(ffs2(), 0x800, 0x48, 0x2000);
    let mut ext = vec![0x5a; 16];
    ext.extend_from_slice(&28u32.to_le_bytes());
    ext.extend_from_slice(&[8, 0, 3, 0]);
    ext.extend_from_slice(&0x1234u32.to_le_bytes());
    v[0x48..0x48 + ext.len()].copy_from_slice(&ext);
    let h = FvHeader::parse(&v).unwrap();
    let e = h.ext_header(&v).unwrap().unwrap();
    assert_eq!(e.fv_name.as_bytes(), &[0x5a; 16]);
    let entries: Vec<_> = e.entries().collect();
    assert_eq!(entries.len(), 1);
    let entry = entries[0].unwrap();
    assert_eq!(
        (entry.ext_type, entry.data),
        (3, &0x1234u32.to_le_bytes()[..])
    );
    // No extension when the offset is zero.
    let plain = volume(ffs2(), 0x800, 0, 0x2000);
    assert!(
        FvHeader::parse(&plain)
            .unwrap()
            .ext_header(&plain)
            .unwrap()
            .is_none()
    );
    // An entry that says it is 2 bytes, or overruns, is an error and ends the walk.
    for size in [2u8, 200] {
        let mut w = v.clone();
        w[0x48 + 20] = size;
        let h = FvHeader::parse(&w).unwrap();
        let items: Vec<_> = h.ext_header(&w).unwrap().unwrap().entries().collect();
        assert_eq!(items.len(), 1, "{size}");
        assert!(items[0].is_err(), "{size}");
    }
    // ExtHeaderSize below 20 and past the buffer.
    for size in [19u32, 0x10_0000] {
        let mut w = v.clone();
        w[0x48 + 16..0x48 + 20].copy_from_slice(&size.to_le_bytes());
        let h = FvHeader::parse(&w).unwrap();
        assert!(h.ext_header(&w).is_err(), "{size}");
    }
}

#[test]
fn fv_fs_guid() {
    assert_eq!(
        FFS2_GUID.to_string(),
        "8c8ce578-8a3d-4f1c-9935-896185c32dd3"
    );
    assert_eq!(
        FFS3_GUID.to_string(),
        "5473c07a-3dcb-4dca-bd6f-1e9689e7349a"
    );
    let two = volume(*FFS2_GUID.as_bytes(), 0, 0, 0x1000);
    assert_eq!(FvHeader::parse(&two).unwrap().file_system, FsKind::Ffs2);
    let three = volume(*FFS3_GUID.as_bytes(), 0, 0, 0x1000);
    assert_eq!(FvHeader::parse(&three).unwrap().file_system, FsKind::Ffs3);
    let other = volume([9; 16], 0, 0, 0x1000);
    assert!(matches!(
        FvHeader::parse(&other).unwrap().file_system,
        FsKind::Other(_)
    ));
}

/// An FFS file: 24-byte header plus `data`, with the header checksum set. `polarity` stores the state inverted.
fn file(name: u8, data: &[u8], attributes: u8, logical_state: u8, polarity: bool) -> Vec<u8> {
    let size = 24 + data.len();
    let mut h = vec![0u8; 24];
    h[..16].fill(name);
    h[18] = 0x01; // RAW
    h[19] = attributes;
    h[20..23].copy_from_slice(&u32::try_from(size).unwrap().to_le_bytes()[..3]);
    h[17] = 0xaa;
    let sum = h.iter().enumerate().fold(0u8, |a, (i, b)| {
        if i == 17 || i == 23 {
            a
        } else {
            a.wrapping_add(*b)
        }
    });
    h[16] = 0u8.wrapping_sub(sum);
    h[23] = if polarity {
        !logical_state
    } else {
        logical_state
    };
    h.extend_from_slice(data);
    h
}

const LIVE: u8 = state::HEADER_CONSTRUCTION | state::HEADER_VALID | state::DATA_VALID;

#[test]
fn ffs_file() {
    let f = file(0x11, b"hello", 0, LIVE, true);
    let (parsed, next) = ffs::parse(&f, true).unwrap();
    assert_eq!(parsed.data, b"hello");
    assert_eq!(parsed.state, LIVE);
    assert_eq!(parsed.file_type, 1);
    assert_eq!(parsed.file_checksum, 0xaa);
    assert_eq!(next, 32); // 29 rounded up to 8
    assert!(!parsed.is_dead());
    // Polarity decides what a stored byte means: the same bytes read with the other polarity are a different state.
    assert_ne!(ffs::parse(&f, false).unwrap().0.state, LIVE);
    // Header checksum.
    let mut bad = f.clone();
    bad[0] ^= 1;
    assert!(matches!(ffs::parse(&bad, true), Err(Error::Invalid(_))));
    // The state byte and the file checksum are excluded from the header sum.
    let mut changed = f.clone();
    changed[23] = !0x07 ^ 0x01;
    changed[17] = 0x00;
    assert!(ffs::parse(&changed, true).is_ok());
    // Size below the header, past the buffer, and large files.
    let mut small = f.clone();
    small[20] = 10;
    assert!(matches!(ffs::parse(&small, true), Err(Error::Invalid(_))));
    assert_eq!(ffs::parse(&f[..28], true).unwrap_err(), Error::Truncated);
    let large = file(0x11, b"", ATTRIB_LARGE_FILE, LIVE, true);
    assert!(matches!(
        ffs::parse(&large, true),
        Err(Error::Unsupported(_))
    ));

    // A walk over a data area: live, deleted (skipped), live, then erased free space.
    let mut area = file(1, b"abc", 0, LIVE, true);
    area.resize(32, 0xff);
    let mut dead = file(2, b"dead", 0, LIVE | state::DELETED, true);
    dead.resize(32, 0xff);
    area.extend_from_slice(&dead);
    let mut last = file(3, b"xyz12345", 0, LIVE, true);
    last.resize(32, 0xff);
    area.extend_from_slice(&last);
    area.extend_from_slice(&[0xff; 64]);
    let found: Vec<_> = ffs::files(&area, true).collect::<Result<_, _>>().unwrap();
    assert_eq!(
        found
            .iter()
            .map(|f| f.name.as_bytes()[0])
            .collect::<Vec<_>>(),
        [1, 3]
    );
    // Polarity 0: erased bytes are 0x00.
    let mut z = file(1, b"abc", 0, LIVE, false);
    z.resize(32, 0);
    z.extend_from_slice(&[0; 40]);
    assert_eq!(ffs::files(&z, false).count(), 1);
    // A corrupt header is one error, then the walk ends.
    let mut broken = area.clone();
    broken[0] ^= 1;
    let items: Vec<_> = ffs::files(&broken, true).collect();
    assert_eq!(items.len(), 1);
    assert!(items[0].is_err());
}

#[test]
#[ignore = "store.layout: blocked, the variable store layout is in no document in the corpus"]
fn store_layout() {
    todo!("store.layout");
}

#[test]
#[ignore = "store.walk: blocked on store.layout"]
fn store_walk() {
    todo!("store.walk");
}

#[test]
#[ignore = "store.real: blocked on a supplied NVRAM image"]
fn store_real() {
    todo!("store.real");
}
