use core::ops::{BitAndAssign, BitOrAssign, Not, Shl, Shr, Sub};

/// Load an integer from a byte slice located at the `start`..=`end` range.
/// The integer is loaded with the [LE] or [BE] byte order generic param and using lsb0 bit order.
///
/// ## Safety:
///
/// `start` and `end` must lie in the range `0..=data.len()*8`
#[inline]
#[must_use]
pub unsafe fn load<T, ByteO: ByteOrder>(data: &[u8], start: usize, end: usize) -> T
where
    T: Integer,
{
    #[inline]
    unsafe fn inner<T, ByteO: ByteOrder>(data: &[u8], start: usize, end: usize) -> T
    where
        T: Integer,
    {
        let mut output = T::default();

        let more = if ByteO::BIG_ENDIAN {
            let start_byte = ByteO::get_byte_index(data.len(), start);
            let end_byte = ByteO::get_byte_index(data.len(), end);
            let mut index = 0;

            while index < core::mem::size_of::<T>() {
                let byte = unsafe { *data.get_unchecked(start_byte - index) };
                output |= T::detruncate(byte) << (8 * index);

                if start_byte - index == end_byte {
                    index += 1;
                    break;
                }

                index += 1;
            }
            (index == core::mem::size_of::<T>()).then_some(end_byte)
        } else {
            let start_byte = ByteO::get_byte_index(data.len(), start);
            let end_byte = ByteO::get_byte_index(data.len(), end);
            let mut index = 0;

            while index < core::mem::size_of::<T>() && start_byte + index <= end_byte {
                let byte = unsafe { *data.get_unchecked(start_byte + index) };
                output |= T::detruncate(byte) << (8 * index);
                index += 1;
            }
            (index == core::mem::size_of::<T>()).then_some(end_byte)
        };

        let max_width = core::mem::size_of::<T>() * 8;
        let width = end + 1 - start;

        if let Some(more) = more {
            // We're not done yet
            let last_data_byte = unsafe { *data.get_unchecked(more) };
            let mask = (1 << (start % 8)) - 1;
            let last_data_bits = last_data_byte & mask;
            output &= !T::detruncate(mask);
            output |= T::detruncate(last_data_bits);
        }

        output = output.rotate_right(start % 8);

        if width < max_width {
            output &= (T::ONE << width) - T::ONE;
        }

        output
    }

    T::cast_deduplicate_back(unsafe { inner::<T::DedupType, ByteO>(data, start, end) })
        .sign_extend(end - start)
}

/// Store an integer into a byte slice located at the `start`..=`end` range.
/// The integer is stored with the [LE] or [BE] byte order generic param and using lsb0 bit order.
///
/// ## Safety:
///
/// `start` and `end` must lie in the range `0..=data.len()*8`
#[inline(always)]
pub unsafe fn store<T, ByteO: ByteOrder>(value: T, start: usize, end: usize, data: &mut [u8])
where
    T: Integer,
{
    unsafe fn inner<T, ByteO: ByteOrder>(value: T, start: usize, end: usize, data: &mut [u8])
    where
        T: Integer,
    {
        // Go through start..end, but in a while so we have more control over the index
        let mut i = start;
        while i <= end {
            let byte = unsafe { ByteO::get_byte_from_index_mut(data, i) };

            if i.is_multiple_of(8) & (i + 7 <= end) {
                // We are byte aligned and have a full byte of space left
                // Do a whole byte in one go for extra performance
                *byte = (value >> (i - start)).truncate();
                i += 8;
            } else {
                // Go bit by bit
                // Move the target bit all the way to the right so we know where it is
                let bit = (value >> (i - start)).truncate() & 1;

                // Clear the bit
                *byte &= !(1 << (i % 8));
                // If the bit is set, set the bit in the byte
                // Not if statement here since this is faster and smaller
                *byte |= bit << (i % 8);

                i += 1;
            }
        }
    }

    unsafe { inner::<T::DedupType, ByteO>(value.cast_deduplicate(), start, end, data) }
}

/// Little endian byte order
pub struct LE;
/// Big endian byte order
pub struct BE;

/// Interface to byte order functions
pub trait ByteOrder {
    const BIG_ENDIAN: bool;

    /// From the given bit index, get the byte index that is correct for this endianness
    fn get_byte_index(data_len: usize, bit_index: usize) -> usize;

    /// Get a mutable reference to the byte from the data that is correct for the bit index and the endianness.
    ///
    /// ## Safety:
    ///
    /// `bit_index` must lie in the range `0..data.len()*8`.
    #[inline]
    unsafe fn get_byte_from_index_mut(data: &mut [u8], bit_index: usize) -> &mut u8 {
        debug_assert!((0..data.len() * 8).contains(&bit_index));
        unsafe { data.get_unchecked_mut(Self::get_byte_index(data.len(), bit_index)) }
    }
}

impl ByteOrder for LE {
    const BIG_ENDIAN: bool = false;

    #[inline]
    fn get_byte_index(_data_len: usize, bit_index: usize) -> usize {
        bit_index / 8
    }
}

impl ByteOrder for BE {
    const BIG_ENDIAN: bool = true;

    #[inline]
    fn get_byte_index(data_len: usize, bit_index: usize) -> usize {
        data_len - (bit_index / 8) - 1
    }
}

pub trait TruncateToU8 {
    fn truncate(self) -> u8;
    fn detruncate(val: u8) -> Self;
}

macro_rules! impl_truncate_to_u8 {
    ($($target:ty),*) => {
        $(
            impl TruncateToU8 for $target {
                fn truncate(self) -> u8 {
                    self as u8
                }
                fn detruncate(val: u8) -> Self {
                    val as Self
                }
            }
        )*
    };
}

impl_truncate_to_u8!(
    u8, u16, u32, u64, u128, usize, i8, i16, i32, i64, i128, isize
);

pub trait Integer:
    Copy
    + Shl<usize, Output = Self>
    + Sub<Output = Self>
    + Not<Output = Self>
    + Default
    + Shr<usize, Output = Self>
    + BitOrAssign
    + BitAndAssign
    + TruncateToU8
{
    type DedupType: Integer;

    const ONE: Self;

    /// Cast the integer to a common type to avoid generics bloat
    fn cast_deduplicate(self) -> Self::DedupType;
    fn cast_deduplicate_back(val: Self::DedupType) -> Self;
    #[must_use]
    fn sign_extend(self, sign_bit_index: usize) -> Self;
    #[must_use]
    fn rotate_right(self, amount: usize) -> Self;
}

macro_rules! impl_integer {
    ($target:ty, $dedup:ty, $signed:tt) => {
        impl Integer for $target {
            type DedupType = $dedup;
            const ONE: Self = 1;

            #[inline]
            fn cast_deduplicate(self) -> Self::DedupType {
                self as _
            }

            #[inline]
            fn cast_deduplicate_back(val: Self::DedupType) -> Self {
                val as _
            }

            sign_extend!($signed);

            #[inline]
            fn rotate_right(self, amount: usize) -> Self {
                <$target>::rotate_right(self, amount as _)
            }
        }
    };
    ($target:ty, $dedup:ty, $signed:tt, $cfg:meta) => {
        #[$cfg]
        impl_integer!($target, $dedup, $signed);
    };
}

macro_rules! sign_extend {
    (true) => {
        #[inline]
        fn sign_extend(self, sign_bit_index: usize) -> Self {
            let sign_bit = Self::ONE << sign_bit_index;

            // https://fgiesen.wordpress.com/2024/10/23/zero-or-sign-extend/
            (self ^ sign_bit).wrapping_sub(sign_bit)
        }
    };
    (false) => {
        #[inline]
        fn sign_extend(self, _sign_bit_index: usize) -> Self {
            self
        }
    };
}

impl_integer!(u8, usize, false);
impl_integer!(u16, usize, false);
impl_integer!(u32, u32, false, cfg(target_pointer_width = "16"));
impl_integer!(u32, usize, false, cfg(not(target_pointer_width = "16")));
impl_integer!(u64, u64, false, cfg(target_pointer_width = "16"));
impl_integer!(u64, u64, false, cfg(target_pointer_width = "32"));
impl_integer!(u64, usize, false, cfg(target_pointer_width = "64"));
impl_integer!(u128, u128, false);
impl_integer!(usize, usize, false);
impl_integer!(i8, usize, true);
impl_integer!(i16, usize, true);
impl_integer!(i32, u32, true, cfg(target_pointer_width = "16"));
impl_integer!(i32, usize, true, cfg(not(target_pointer_width = "16")));
impl_integer!(i64, u64, true, cfg(target_pointer_width = "16"));
impl_integer!(i64, u64, true, cfg(target_pointer_width = "32"));
impl_integer!(i64, usize, true, cfg(target_pointer_width = "64"));
impl_integer!(i128, u128, true);
impl_integer!(isize, usize, true);

#[cfg(test)]
mod tests {
    use super::*;

    struct Bytes<'a>(&'a [u8]);

    impl std::fmt::Binary for Bytes<'_> {
        fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
            write!(f, "[")?;
            for byte in self.0 {
                std::fmt::Binary::fmt(byte, f)?;
                write!(f, ",")?;
            }
            write!(f, "]")?;
            Ok(())
        }
    }

    #[test]
    fn load_same_as_bitvec() {
        use bitvec::{field::BitField, view::BitView};

        for _ in 0..10_000 {
            let mut data = vec![0u8; rand::random_range(1..=16)];
            rand::fill(&mut data[..]);
            let mut reversed_data = data.clone();
            reversed_data.reverse();

            let total_bits = data.len() * 8;

            let start = rand::random_range(0..total_bits - 1);
            let end = (start + rand::random_range(1..=total_bits - start)).min(start + 64);

            println!("{start}..{end} @ {:#010b}", Bytes(&data));

            let test_value = unsafe { load::<u64, LE>(&data, start, end - 1) };
            let check_value = data.view_bits::<bitvec::order::Lsb0>()[start..end].load_le::<u64>();
            println!("LE Lsb0: {check_value:064b} *");
            println!("LE Lsb0: {test_value:064b}");
            assert_eq!(test_value, check_value);

            let test_value = unsafe { load::<u64, BE>(&data, start, end - 1) };
            let check_value =
                reversed_data.view_bits::<bitvec::order::Lsb0>()[start..end].load_le::<u64>();
            println!("BE Lsb0: {check_value:064b} *");
            println!("BE Lsb0: {test_value:064b}");
            assert_eq!(test_value, check_value);
        }
    }

    #[test]
    fn store_same_as_bitvec() {
        use bitvec::{field::BitField, view::BitView};

        for _ in 0..10_000 {
            let mut data = vec![0u8; rand::random_range(1..=16)];
            rand::fill(&mut data[..]);
            let mut reversed_data = data.clone();
            reversed_data.reverse();

            let total_bits = data.len() * 8;
            let start = rand::random_range(0..total_bits - 1);
            let end = start + rand::random_range(1..=total_bits - start).min(32);

            let input_data = rand::random::<u32>();
            println!(
                "{input_data:#034b} -> {start}..{end} @ {:#010b}",
                Bytes(&data)
            );

            let mut test_data = data.clone();
            unsafe { store::<_, LE>(input_data, start, end - 1, &mut test_data) };
            let mut check_data = data.clone();
            check_data.view_bits_mut::<bitvec::order::Lsb0>()[start..end].store_le(input_data);
            println!("LE Lsb0: {:#010b} *", Bytes(&check_data));
            println!("LE Lsb0: {:#010b}", Bytes(&test_data));
            assert_eq!(test_data, check_data);

            let mut test_data = data.clone();
            unsafe { store::<_, BE>(input_data, start, end - 1, &mut test_data) };
            let mut check_data = reversed_data.clone();
            check_data.view_bits_mut::<bitvec::order::Lsb0>()[start..end].store_le(input_data);
            check_data.reverse();
            println!("BE Lsb0: {:#010b} *", Bytes(&check_data));
            println!("BE Lsb0: {:#010b}", Bytes(&test_data));
            assert_eq!(test_data, check_data);
        }
    }

    #[test]
    fn twos_complement() {
        for i in 1..=31 {
            println!("Bit width: {i}");
            let mut data = [0; 4];

            unsafe { store::<i32, LE>(-1, 0, i, &mut data) };
            let read_back = unsafe { load::<i32, LE>(&data, 0, i) };

            assert_eq!(read_back, -1);
        }
    }
}
