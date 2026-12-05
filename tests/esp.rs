//! ESP rows (`esp.*`). The file names are a **summary-only** table (`docs/sources.md`); the file system is a fake.

use efikit::esp::{
    Architecture, FileSystem, REMOVABLE_DIR, has_removable_boot, vendor_directories,
};
use std::cell::RefCell;

struct Fake {
    files: Vec<&'static str>,
    dirs: Vec<(&'static str, Vec<&'static str>)>,
    asked: RefCell<Vec<String>>,
}

impl FileSystem for Fake {
    fn is_file(&self, path: &str) -> bool {
        self.asked.borrow_mut().push(path.to_string());
        self.files.contains(&path)
    }
    fn entries(&self, path: &str, each: &mut dyn FnMut(&str)) {
        for (dir, names) in &self.dirs {
            if *dir == path {
                for n in names {
                    each(n);
                }
            }
        }
    }
}

#[test]
fn esp_removable_names() {
    use Architecture::*;
    let table = [
        (Ia32, "BOOTIA32.EFI"),
        (X64, "BOOTx64.EFI"),
        (Ia64, "BOOTIA64.EFI"),
        (Arm, "BOOTARM.EFI"),
        (Aa64, "BOOTAA64.EFI"),
        (RiscV32, "BOOTRISCV32.EFI"),
        (RiscV64, "BOOTRISCV64.EFI"),
        (RiscV128, "BOOTRISCV128.EFI"),
        (LoongArch32, "BOOTLOONGARCH32.EFI"),
        (LoongArch64, "BOOTLOONGARCH64.EFI"),
    ];
    for (arch, name) in table {
        assert_eq!(arch.removable_file_name(), name);
    }
    assert_eq!(REMOVABLE_DIR, "\\EFI\\BOOT");
}

#[test]
fn esp_lookup() {
    let fs = Fake {
        files: vec!["\\EFI\\BOOT\\BOOTx64.EFI"],
        dirs: vec![("\\EFI", vec!["BOOT", "Microsoft", "ubuntu"])],
        asked: RefCell::default(),
    };
    assert!(has_removable_boot(&fs, Architecture::X64));
    assert!(!has_removable_boot(&fs, Architecture::Aa64));
    assert_eq!(fs.asked.borrow()[0], "\\EFI\\BOOT\\BOOTx64.EFI");
    let mut seen = Vec::new();
    vendor_directories(&fs, &mut |n| seen.push(n.to_string()));
    assert_eq!(seen, ["BOOT", "Microsoft", "ubuntu"]);
    let empty = Fake {
        files: vec![],
        dirs: vec![],
        asked: RefCell::default(),
    };
    assert!(!has_removable_boot(&empty, Architecture::X64));
    let mut none = 0;
    vendor_directories(&empty, &mut |_| none += 1);
    assert_eq!(none, 0);
}

#[test]
#[ignore = "esp.partition: not built; the ESP is recognised from diskkit's GPT type GUID, and the FAT-variant rule was not read"]
fn esp_partition() {
    todo!("esp.partition");
}
