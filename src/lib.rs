//! Read-only, sans-I/O reader for UEFI data: variable stores, signature lists (Secure Boot db and dbx), boot options and the EFI system partition's well-known paths

#![no_std]

pub mod error;
pub mod guid;
pub mod sig;

pub use error::Error;
pub use guid::Guid;

/// The name of this crate, as Cargo knows it.
#[must_use]
pub const fn name() -> &'static str {
    env!("CARGO_PKG_NAME")
}

#[cfg(test)]
mod tests {
    #[test]
    fn name_is_the_package_name() {
        assert_eq!(super::name(), "efikit");
    }
}
