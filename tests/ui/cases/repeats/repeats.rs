#!/usr/bin/env cargo
---
[package]
edition = "2024"
[dependencies]
device-driver = { path="../../../../device-driver", default-features=false }
---
#![deny(warnings)]
#![allow(unexpected_cfgs)]
fn main() {}

// This code was generated using device-driver `xx.xx.xx` (xxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxx),
// a tool distributed under MIT OR Apache-2.0 by Dion Dokter <dev@diondokter.nl>
// 
// For more information about device-driver, visit the website: https://device-driver.com

/// Root block of the Repeats driver
#[derive(Debug)]
#[cfg_attr(feature = "defmt", derive(defmt::Format))]
pub struct Repeats<I> {
    interface: I,
    #[doc(hidden)]
    #[allow(unused)]
    base_address: u8,
}
impl<I> Repeats<I> {
    /// Create a new instance of the device
    pub const fn new(interface: I) -> Self {
        Self { interface, base_address: 0 }
    }
    /// Drop the driver instance and reclaim the interface
    pub fn free(self) -> I {
        self.interface
    }
    /// Block operation:
    /// - Address: `0`
    /// - Index range: `0..1`
    pub fn foo(&mut self, index: usize) -> Foo<'_, I> {
        let address = {
            assert!(index < 1);
            self.base_address + 0 + index as u8 * 1
        };
        Foo::<'_, I>::new(::device_driver::Block::interface(self), address)
    }
    /// Block operation:
    /// - Address: `0`
    /// - Index range: `0..1`
    pub fn bar(&mut self, index: usize) -> Bar<'_, I> {
        let address = {
            assert!(index < 1);
            self.base_address + 0 + index as u8 * 1
        };
        Bar::<'_, I>::new(::device_driver::Block::interface(self), address)
    }
    /// Block operation:
    /// - Address: `0`
    /// - Index range: `0..1`
    pub fn quux(&mut self, index: usize) -> Quux<'_, I> {
        let address = {
            assert!(index < 1);
            self.base_address + 0 + index as u8 * 1
        };
        Quux::<'_, I>::new(::device_driver::Block::interface(self), address)
    }
}
impl<I> ::device_driver::Block for Repeats<I> {
    type Interface = I;
    type RegisterAddressType = u8;
    type CommandAddressType = u8;
    type BufferAddressType = u8;
    type RegisterAddressMode = ();
    const SOURCE_CRC: u32 = 0x6D537431;
    fn interface(&mut self) -> &mut Self::Interface {
        &mut self.interface
    }
}
#[doc(alias = "foo")]
#[derive(Debug)]
#[cfg_attr(feature = "defmt", derive(defmt::Format))]
pub struct Foo<'i, I> {
    #[doc(hidden)]
    interface: &'i mut I,
    #[doc(hidden)]
    #[allow(unused)]
    base_address: u8,
}
impl<'i, I> Foo<'i, I> {
    /// Create a new instance of the block based on device interface
    #[doc(hidden)]
    fn new(interface: &'i mut I, base_address: u8) -> Self {
        Self {
            interface,
            base_address: base_address,
        }
    }
}
impl<'i, I> ::device_driver::Block for Foo<'i, I> {
    type Interface = I;
    type RegisterAddressType = u8;
    type CommandAddressType = u8;
    type BufferAddressType = u8;
    type RegisterAddressMode = ();
    const SOURCE_CRC: u32 = 0x6D537431;
    fn interface(&mut self) -> &mut Self::Interface {
        self.interface
    }
}
#[doc(alias = "bar")]
#[derive(Debug)]
#[cfg_attr(feature = "defmt", derive(defmt::Format))]
pub struct Bar<'i, I> {
    #[doc(hidden)]
    interface: &'i mut I,
    #[doc(hidden)]
    #[allow(unused)]
    base_address: u8,
}
impl<'i, I> Bar<'i, I> {
    /// Create a new instance of the block based on device interface
    #[doc(hidden)]
    fn new(interface: &'i mut I, base_address: u8) -> Self {
        Self {
            interface,
            base_address: base_address,
        }
    }
}
impl<'i, I> ::device_driver::Block for Bar<'i, I> {
    type Interface = I;
    type RegisterAddressType = u8;
    type CommandAddressType = u8;
    type BufferAddressType = u8;
    type RegisterAddressMode = ();
    const SOURCE_CRC: u32 = 0x6D537431;
    fn interface(&mut self) -> &mut Self::Interface {
        self.interface
    }
}
#[doc(alias = "quux")]
#[derive(Debug)]
#[cfg_attr(feature = "defmt", derive(defmt::Format))]
pub struct Quux<'i, I> {
    #[doc(hidden)]
    interface: &'i mut I,
    #[doc(hidden)]
    #[allow(unused)]
    base_address: u8,
}
impl<'i, I> Quux<'i, I> {
    /// Create a new instance of the block based on device interface
    #[doc(hidden)]
    fn new(interface: &'i mut I, base_address: u8) -> Self {
        Self {
            interface,
            base_address: base_address,
        }
    }
}
impl<'i, I> ::device_driver::Block for Quux<'i, I> {
    type Interface = I;
    type RegisterAddressType = u8;
    type CommandAddressType = u8;
    type BufferAddressType = u8;
    type RegisterAddressMode = ();
    const SOURCE_CRC: u32 = 0x6D537431;
    fn interface(&mut self) -> &mut Self::Interface {
        self.interface
    }
}
#[doc(alias = "reg")]
#[derive(Copy, Clone, Eq, PartialEq)]
#[repr(transparent)]
pub struct Reg {
    #[doc(hidden)]
    /// The internal bits
    bits: [u8; 0],
}
unsafe impl ::device_driver::Fieldset for Reg {
    const METADATA: ::device_driver::FieldsetMetadata = ::device_driver::FieldsetMetadata::new()
        .with_byte_order(::device_driver::ByteOrder::LE);
    const ZERO: Self = Self { bits: [0; 0] };
}
impl Reg {}
impl Default for Reg {
    fn default() -> Self {
        <Self as ::device_driver::Fieldset>::ZERO
    }
}
impl From<[u8; 0]> for Reg {
    fn from(bits: [u8; 0]) -> Self {
        Self { bits }
    }
}
impl From<Reg> for [u8; 0] {
    fn from(val: Reg) -> Self {
        val.bits
    }
}
impl core::fmt::Debug for Reg {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> Result<(), core::fmt::Error> {
        let mut d = f.debug_struct("Reg");
        d.finish()
    }
}
#[cfg(feature = "defmt")]
impl defmt::Format for Reg {
    fn format(&self, f: defmt::Formatter) {
        defmt::write!(f, "Reg {{ }}",);
    }
}
impl core::ops::BitAnd for Reg {
    type Output = Self;
    fn bitand(mut self, rhs: Self) -> Self::Output {
        self &= rhs;
        self
    }
}
impl core::ops::BitAndAssign for Reg {
    fn bitand_assign(&mut self, rhs: Self) {
        for (l, r) in self.bits.iter_mut().zip(&rhs.bits) {
            *l &= *r;
        }
    }
}
impl core::ops::BitOr for Reg {
    type Output = Self;
    fn bitor(mut self, rhs: Self) -> Self::Output {
        self |= rhs;
        self
    }
}
impl core::ops::BitOrAssign for Reg {
    fn bitor_assign(&mut self, rhs: Self) {
        for (l, r) in self.bits.iter_mut().zip(&rhs.bits) {
            *l |= *r;
        }
    }
}
impl core::ops::BitXor for Reg {
    type Output = Self;
    fn bitxor(mut self, rhs: Self) -> Self::Output {
        self ^= rhs;
        self
    }
}
impl core::ops::BitXorAssign for Reg {
    fn bitxor_assign(&mut self, rhs: Self) {
        for (l, r) in self.bits.iter_mut().zip(&rhs.bits) {
            *l ^= *r;
        }
    }
}
impl core::ops::Not for Reg {
    type Output = Self;
    fn not(mut self) -> Self::Output {
        for val in self.bits.iter_mut() {
            *val = !*val;
        }
        self
    }
}
#[doc(alias = "too_big")]
#[repr(u32)]
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
#[cfg_attr(feature = "defmt", derive(defmt::Format))]
pub enum TooBig {
    JustOk = 2147483647,
    TooBig = 2147483648,
}
impl core::convert::TryFrom<u32> for TooBig {
    type Error = ::device_driver::ConversionError<u32>;
    fn try_from(val: u32) -> Result<Self, Self::Error> {
        match val {
            2147483647 => Ok(Self::JustOk),
            2147483648 => Ok(Self::TooBig),
            val => {
                Err(::device_driver::ConversionError {
                    source: val,
                    target: "TooBig",
                })
            }
        }
    }
}
impl From<TooBig> for u32 {
    fn from(val: TooBig) -> Self {
        match val {
            TooBig::JustOk => 2147483647,
            TooBig::TooBig => 2147483648,
        }
    }
}
#[doc(hidden)]
impl ::device_driver::Index for TooBig {
    #[track_caller]
    fn index(&self) -> i32 {
        let index = u32::from(*self);
        index.try_into().unwrap()
    }
}
#[doc(alias = "small")]
#[repr(i8)]
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
#[cfg_attr(feature = "defmt", derive(defmt::Format))]
pub enum Small {
    #[doc(alias = "a")]
    A = -3,
    #[doc(alias = "b")]
    B = -2,
    #[doc(alias = "c")]
    C = -1,
    #[doc(alias = "d")]
    D = 0,
}
impl core::convert::TryFrom<i8> for Small {
    type Error = ::device_driver::ConversionError<i8>;
    fn try_from(val: i8) -> Result<Self, Self::Error> {
        match val {
            -3 => Ok(Self::A),
            -2 => Ok(Self::B),
            -1 => Ok(Self::C),
            0 => Ok(Self::D),
            val => {
                Err(::device_driver::ConversionError {
                    source: val,
                    target: "Small",
                })
            }
        }
    }
}
impl From<Small> for i8 {
    fn from(val: Small) -> Self {
        match val {
            Small::A => -3,
            Small::B => -2,
            Small::C => -1,
            Small::D => 0,
        }
    }
}
#[doc(hidden)]
impl ::device_driver::Index for Small {
    #[track_caller]
    fn index(&self) -> i32 {
        let index = i8::from(*self);
        index.try_into().unwrap()
    }
}
compile_error!("The device driver input has errors that need to be solved!");
