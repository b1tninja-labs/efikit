# efikit roadmap: the obligation matrix and the open decisions

Written 2026-12-04 (M0). `efikit` is a Rust library crate: a read-only, sans-I/O reader for UEFI data a caller already
holds as bytes. `PLAN.md` holds the scope and the boundaries. Rows are `Status | Obligation | Anchor | Test`, the grammar
`projecthub sync` reads for Rust projects; the row id leads the Obligation cell and the milestone closes it.

Status:

- `[ok]` the named tests exist and passed, and each was shown to fail when the behaviour it checks was broken once.
- `[open]` not built; every named test is an `#[ignore]` stub under `tests/` (never deleted, filled in when the row is
  built). Rows `sig.*` except `sig.guid.bytes` were built in M1 (2026-12-04); the rest are `[open]`.

Anchors cite the UEFI 2.11 and PI 1.9 sections as read (`docs/sources.md`). **Neither specification is in the local
corpus**; they were read from uefi.org through a fetch tool that summarises the tail of long pages, so some anchors are
marked summary-only and must be re-read verbatim before the row is built.

## Milestones

| Milestone | Ends with | Rows |
|---|---|---|
| M0 | `docs/sources.md`, this matrix, stubs, AGENTS.md; what the corpus lacks listed | (this file) |
| M1 | Signature lists: `db`, `dbx`, `KEK`, `PK` contents read as entries, never verified | `sig.*`, `hostile.noio` |
| M2 | Variable names, attributes, authenticated variable descriptors, firmware volume and FFS, then the store (blocked on a source) | `var.*`, `sb.*`, `auth.*`, `fv.*`, `ffs.*`, `store.*`, `hostile.truncate` |
| M3 | Boot options and device paths | `boot.*` |
| M4 | ESP well-known paths over `fatkit` | `esp.*` |

## Open decisions (owner)

- **D1** Where the missing sources come from (`docs/sources.md`, "Not found" 1 to 4): the UEFI and PI specifications saved
  under `D:\reference`, EDK II `VariableFormat.h`, and real `db`/`dbx` and VM NVRAM images. Rows `store.*` stay blocked
  until the second and fourth are supplied.
- **D2** Whether the crate is `no_std` with `alloc` as vhdkit is (assumed yes, as the stack layout in `../diskkit/PLAN.md`).
- **D3** `EFI_VARIABLE_AUTHENTICATION_3` and the deprecated `EFI_VARIABLE_AUTHENTICATION` descriptor: parse, or refuse as
  unsupported.
- **D4** Whether a VM NVRAM file is in scope for M2 before `store.layout` has a source, or M2 ends at the firmware volume.

## Obligations

| Status | Obligation | Anchor | Test |
|---|---|---|---|
| [ok] | `sig.list.header`: `EFI_SIGNATURE_LIST` header: SignatureType GUID, SignatureListSize, SignatureHeaderSize, SignatureSize (at least 16); list size, header size and entry size must be consistent with the buffer; arithmetic overflow and a size past the buffer are errors (M1) | UEFI 2.11 32.4.1.1; sources.md "Signature lists" (the 28-byte header and the size relation are derived, not printed) | `tests/sig.rs::sig_list_header` (each shown to fail under a one-line mutation, 2026-12-04) |
| [ok] | `sig.db.walk`: a database is zero or more lists back to back; iteration is lazy, never allocates in proportion to a size field, and a zero-size or short list ends with an error rather than a loop; trailing bytes are reported (M1) | UEFI 2.11 32.4.1.1 | `tests/sig.rs::sig_db_walk` (each shown to fail under a one-line mutation, 2026-12-04); `sig_db_walk` (a corrupt or short tail is one `Truncated` error, after which the walk ends) |
| [ok] | `sig.type.known`: a table of the signature type GUIDs read in 32.4.1.1 with each fixed SignatureSize (SHA-1/224/256/384/512, RSA2048, RSA2048_SHA1/SHA256, X509, X509_SHA256/384/512, SM3, X509_SM3, EXTERNAL_MANAGEMENT); an unknown type is returned as raw entries, not an error (M1) | UEFI 2.11 32.4.1.1; the SM3 size inconsistency noted in sources.md | `tests/sig.rs::sig_type_known` (each shown to fail under a one-line mutation, 2026-12-04); `sig_type_known` (X509_SM3 is deliberately not size-checked) |
| [ok] | `sig.type.header-zero`: SignatureHeaderSize is 0 for every defined type; a non-zero header is exposed as raw bytes for an unknown type and refused for a known one (this crate's reading of "shall always be 0") (M1) | UEFI 2.11 32.4.1.1 | `tests/sig.rs::sig_type_header_zero` (each shown to fail under a one-line mutation, 2026-12-04) |
| [ok] | `sig.entry.owner`: each `EFI_SIGNATURE_DATA` yields its SignatureOwner GUID and the data bytes; a fixed-size type whose SignatureSize disagrees with the table is refused (M1) | UEFI 2.11 32.4.1.1 | `tests/sig.rs::sig_entry_owner` (each shown to fail under a one-line mutation, 2026-12-04) |
| [ok] | `sig.x509`: an X509 entry hands the caller the DER bytes of one certificate; efikit never parses or verifies it (x509kit and pkix own that) (M1) | UEFI 2.11 32.4.1.1; PLAN.md boundaries | `tests/sig.rs::sig_x509` (each shown to fail under a one-line mutation, 2026-12-04) |
| [ok] | `sig.x509-hash`: `EFI_CERT_X509_SHA256/384/512`: ToBeSignedHash then TimeOfRevocation (an `EFI_TIME`, zero meaning always revoked); the 16-byte EFI_TIME size is derived (sources.md) and needs a real dbx to confirm (M1) | UEFI 2.11 32.4.1.1, 8.3.1 | `tests/sig.rs::sig_x509_hash` (each shown to fail under a one-line mutation, 2026-12-04) |
| [open] | `sig.guid.bytes`: a GUID is held as 16 bytes and printed as 8-4-4-4-12 with the first three fields little-endian (the EFI_GUID C layout); **assumed, not stated in the text read**, so it is open until a real db or dbx dump confirms it (M1) | sources.md "Unverified" | `tests/sig.rs::sig_guid_bytes` (stub) |
| [ok] | `sig.hostile`: crafted lists (sizes at 0xFFFFFFFF, SignatureSize 0, count overflow, truncation at every boundary, byte flips) error without a panic or a size-driven allocation (M1) | UEFI 2.11 32.4.1.1; PLAN.md | `tests/sig.rs::sig_hostile` (each shown to fail under a one-line mutation, 2026-12-04) |
| [ok] | `sig.noverify`: nothing in the crate hashes, verifies a signature or parses X.509; enforced by a grep test over src/ for dependencies on crypto crates (M1) | PLAN.md boundaries | `tests/sig.rs::sig_noverify` (each shown to fail under a one-line mutation, 2026-12-04); `sig_noverify` (no dependencies, no I/O or crypto words in `src/`) |
| [open] | `var.attrs`: variable attribute bits NV 0x1, BS 0x2, RT 0x4, HWERR 0x8, time-based auth 0x20, append 0x40, enhanced auth 0x80; 0x10 reserved; unknown bits are kept, not dropped (M2) | UEFI 2.11 8.2.1 Related Definitions | `tests/var.rs::var_attrs` (stub) |
| [open] | `var.name`: a variable name is a null-terminated CHAR16 string of at least one character, unique per vendor GUID; unpaired surrogates and a missing terminator are errors; the UCS-2 versus UTF-16 question is open (M2) | UEFI 2.11 8.2.1 to 8.2.3 | `tests/var.rs::var_name` (stub) |
| [open] | `var.global`: the well-known names and vendor GUIDs: EFI_GLOBAL_VARIABLE, EFI_IMAGE_SECURITY_DATABASE_GUID, EFI_DEVICE_SECURITY_DATABASE_GUID, and the names PK, KEK, db, dbx, dbt, dbr, devdb, SetupMode, SecureBoot, AuditMode, DeployedMode, SignatureSupport, VendorKeys, the `*Default` set (M2) | UEFI 2.11 3.3, 32.7.1, 32.7.2 | `tests/var.rs::var_global` (stub) |
| [open] | `sb.pk`: PK is a database with exactly one entry; SetupMode, SecureBoot, AuditMode, DeployedMode and VendorKeys are one byte; SignatureSupport is an array of GUIDs (M2) | UEFI 2.11 3.3, 32.3.1 | `tests/var.rs::sb_pk` (stub) |
| [open] | `auth.win-cert`: `WIN_CERTIFICATE` (dwLength including header, wRevision 0x0200, wCertificateType 0x0EF1) and `WIN_CERTIFICATE_UEFI_GUID` (CertType GUID, CertData); only the PKCS #7 CertType is accepted; dwLength is checked against the buffer (M2) | UEFI 2.11 32.2.4.1, 32.2.4.3 | `tests/auth.rs::auth_win_cert` (stub) |
| [open] | `auth.v2`: `EFI_VARIABLE_AUTHENTICATION_2` = EFI_TIME then WIN_CERTIFICATE_UEFI_GUID; the descriptor is split from the value; the PKCS #7 DER is handed out as bytes, never parsed here (signeddata owns it) (M2) | UEFI 2.11 8.2.3, 8.2.6 | `tests/auth.rs::auth_v2` (stub) |
| [open] | `auth.time`: the EFI_TIME of a descriptor has Pad1, Nanosecond, TimeZone, Daylight and Pad2 equal to zero; a non-zero value is refused when reading a descriptor (M2) | UEFI 2.11 8.2.3, 8.2.6 step 2 | `tests/auth.rs::auth_time` (stub) |
| [open] | `auth.digest-input`: efikit can hand a caller the pieces of the signed digest in the order VariableName (no terminator), VendorGuid, Attributes, TimeStamp, value; it never hashes them (M2) | UEFI 2.11 8.2.6 | `tests/auth.rs::auth_digest_input` (stub) |
| [open] | `auth.v3`: `EFI_VARIABLE_AUTHENTICATION_3` (Version 1, Type 1 or 2, MetadataSize, Flags): decision D3, parse or refuse as unsupported (M2) | UEFI 2.11 8.2.3 | `tests/auth.rs::auth_v3` (stub) |
| [open] | `fv.header`: `EFI_FIRMWARE_VOLUME_HEADER`: signature `_FVH`, HeaderLength, 16-bit checksum sums to zero, Revision 2, FvLength within the buffer, ExtHeaderOffset, Reserved zero; the block map ends at `{0,0}` and is bounded (M2) | PI 1.9 Vol 3 3.2.1.1; sources.md (offsets derived) | `tests/store.rs::fv_header` (stub) |
| [open] | `fv.attrs`: `EFI_FVB2_*` bits including ERASE_POLARITY, which sets the truth value of every FFS state bit; the alignment field (M2) | PI 1.9 Vol 3 3.2.1.1, 2.2.8.1 | `tests/store.rs::fv_attrs` (stub) |
| [open] | `fv.ext`: `EFI_FIRMWARE_VOLUME_EXT_HEADER` (FvName, ExtHeaderSize) and its entries (OEM, GUID, USED_SIZE); entry sizes bounded by the header (M2) | PI 1.9 Vol 3 3.2.1.1 | `tests/store.rs::fv_ext` (stub) |
| [open] | `fv.fs-guid`: FileSystemGuid recognised as FFS2 `8C8CE578-...` or FFS3 `5473C07A-...`; any other GUID is reported, not refused (M2) | PI 1.9 Vol 3 3.2.2.1, 3.2.2.2 | `tests/store.rs::fv_fs_guid` (stub) |
| [open] | `ffs.file`: `EFI_FFS_FILE_HEADER` and `HEADER2`: 24-byte header, 8-byte alignment, header and file checksums, state bits interpreted through the erase polarity, large-file size; a deleted or invalid file is skipped (M2) | PI 1.9 Vol 3 3.2.3.1, 2.2.3, 2.2.8 | `tests/store.rs::ffs_file` (stub) |
| [open] | `store.layout`: the variable store header and each variable's on-flash header inside the FFS file of an NVRAM volume (store header, state, attributes, name and data sizes, the authenticated form with its timestamp and public-key index). **Blocked:** PI defines no such layout and EDK II's `VariableFormat.h` is not in the corpus (sources.md, "Not found") (M2) | sources.md "Not found" item 1; owner-supplied NVRAM image | `tests/store.rs::store_layout` (stub) |
| [open] | `store.walk`: iterate the variables of a store, tolerate free space, deleted and in-transition variables, and report the last valid one; **blocked on store.layout** (M2) | store.layout | `tests/store.rs::store_walk` (stub) |
| [open] | `store.real`: a real VM NVRAM file (QEMU/OVMF, Hyper-V, VMware) opens and its Secure Boot variables read; **blocked on a supplied image** (M2) | owner-supplied images | `tests/store.rs::store_real` (stub) |
| [open] | `boot.name`: `Boot####`, `Driver####`, `SysPrep####`, `OsRecovery####` names: four upper-case hex digits; lower case and a wrong length are refused (M3) | UEFI 2.11 3.1.1 | `tests/boot.rs::boot_name` (stub) |
| [open] | `boot.order`: `BootOrder`, `DriverOrder` are arrays of u16 (an odd length is an error); `BootNext`, `BootCurrent`, `Timeout` are u16 (summary only, needs a verbatim check of 3.3) (M3) | UEFI 2.11 3.1.1, 3.3 | `tests/boot.rs::boot_order` (stub) |
| [open] | `boot.option`: `EFI_LOAD_OPTION`: Attributes u32, FilePathListLength u16, null-terminated CHAR16 Description, FilePathList, OptionalData; lengths checked against the buffer before slicing; OptionalData is the remainder (M3) | UEFI 2.11 3.1.3 | `tests/boot.rs::boot_option` (stub) |
| [open] | `boot.attrs`: LOAD_OPTION ACTIVE 0x1, FORCE_RECONNECT 0x2, HIDDEN 0x8, CATEGORY mask 0x1F00, BOOT 0, APP 0x100; reserved category values kept and reported (M3) | UEFI 2.11 3.1.3 | `tests/boot.rs::boot_attrs` (stub) |
| [open] | `boot.devpath`: device path nodes: Type, SubType, Length (whole node, at least 4); end entire path 0x7F/0xFF and end instance 0x7F/0x01; a length that overruns or loops is an error; Hard Drive (42 bytes) and File Path nodes decoded, other nodes returned raw; hard-drive and file-path layouts are summary-only until verified (M3) | UEFI 2.11 10.3.1, 10.3.5.1, 10.3.5.4 (summary) | `tests/boot.rs::boot_devpath` (stub) |
| [open] | `esp.removable-names`: the removable-media boot file name per architecture under `\EFI\BOOT\`; the table is **summary-only** until 3.5.1.1 Table 3.2 is read verbatim, including the case of `x64` (M4) | UEFI 2.11 3.5.1.1, 13.3.1.3 | `tests/esp.rs::esp_removable_names` (stub) |
| [open] | `esp.lookup`: given a file system the caller supplies (fatkit's reader behind a trait), find `\EFI\BOOT\BOOT<arch>.EFI` and the vendor directories under `\EFI`; the case rule is that 8.3 names are upper case and long names are case sensitive (13.3.1.2); nothing is written (M4) | UEFI 2.11 13.3.1.2, 13.3.1.3 | `tests/esp.rs::esp_lookup` (stub) |
| [open] | `esp.partition`: an ESP is recognised by the caller from diskkit's GPT type GUID or MBR OSType 0xEF; efikit holds no copy of the GUID and refuses to guess a FAT variant by size (rule not read) (M4) | UEFI 2.11 5, 13.3.1.1; diskkit PLAN.md | `tests/esp.rs::esp_partition` (stub) |
| [open] | `hostile.noio`: the core has no `std::fs`, `std::net`, clock or randomness and no `unsafe`; the lint table forbids `unsafe_code`; a grep test checks the rest (M1) | AGENTS.md; PLAN.md | `tests/hostile.rs::hostile_noio` (stub) |
| [open] | `hostile.truncate`: truncating a valid input at every structure boundary and flipping each byte of the small structures never panics (M2) | PLAN.md | `tests/hostile.rs::hostile_truncate` (stub) |
