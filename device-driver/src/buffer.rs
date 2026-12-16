use crate::{Address, Block, Index, NotRepeating, ReadCapability, Repeating, WriteCapability};
use core::marker::PhantomData;

/// Common properties shared by [`BufferInterface`] & [`AsyncBufferInterface`]
pub trait BufferInterfaceBase {
    /// The error type
    type Error;
    /// The address type used by this interface
    type AddressType: Address;
}

impl<T: BufferInterfaceBase> BufferInterfaceBase for &mut T {
    type Error = T::Error;
    type AddressType = T::AddressType;
}

#[diagnostic::on_unimplemented(
    label = "cannot use blocking buffer operations when the device interface doesn't know how to read and write buffers",
    note = "to enable buffer operations, implement the trait on this type"
)]
/// A trait to represent the interface to the device.
///
/// This is called to read from and write to buffers.
pub trait BufferInterface: BufferInterfaceBase {
    /// Write to the buffer with the given address.
    ///
    /// This interface must adhere to [`embedded_io::Write::write`].
    fn write(&mut self, address: Self::AddressType, buf: &[u8]) -> Result<usize, Self::Error>;
    /// Flush this output stream with the given address.
    ///
    /// This interface must adhere to [`embedded_io::Write::flush`].
    fn flush(&mut self, address: Self::AddressType) -> Result<(), Self::Error>;
    /// Read from the buffer with the given address.
    ///
    /// This interface must adhere to [`embedded_io::Read::read`].
    fn read(&mut self, address: Self::AddressType, buf: &mut [u8]) -> Result<usize, Self::Error>;
}

#[diagnostic::do_not_recommend]
impl<T: BufferInterface> BufferInterface for &mut T {
    fn write(&mut self, address: Self::AddressType, buf: &[u8]) -> Result<usize, Self::Error> {
        (*self).write(address, buf)
    }

    fn flush(&mut self, address: Self::AddressType) -> Result<(), Self::Error> {
        (*self).flush(address)
    }

    fn read(&mut self, address: Self::AddressType, buf: &mut [u8]) -> Result<usize, Self::Error> {
        (*self).read(address, buf)
    }
}

#[diagnostic::on_unimplemented(
    label = "cannot use async buffer operations when the device interface doesn't know how to read and write buffers",
    note = "to enable buffer operations, implement the trait on this type"
)]
/// A trait to represent the interface to the device.
///
/// This is called to read from and write to buffers.
pub trait AsyncBufferInterface: BufferInterfaceBase {
    /// Write to the buffer with the given address.
    ///
    /// This interface must adhere to [`embedded_io_async::Write::write`].
    async fn write(&mut self, address: Self::AddressType, buf: &[u8])
    -> Result<usize, Self::Error>;
    /// Flush this output stream with the given address.
    ///
    /// This interface must adhere to [`embedded_io_async::Write::flush`].
    async fn flush(&mut self, address: Self::AddressType) -> Result<(), Self::Error>;
    /// Read from the buffer with the given address.
    ///
    /// This interface must adhere to [`embedded_io_async::Read::read`].
    async fn read(
        &mut self,
        address: Self::AddressType,
        buf: &mut [u8],
    ) -> Result<usize, Self::Error>;
}

#[diagnostic::do_not_recommend]
impl<T: AsyncBufferInterface> AsyncBufferInterface for &mut T {
    fn write(
        &mut self,
        address: Self::AddressType,
        buf: &[u8],
    ) -> impl Future<Output = Result<usize, Self::Error>> {
        (*self).write(address, buf)
    }

    fn flush(
        &mut self,
        address: Self::AddressType,
    ) -> impl Future<Output = Result<(), Self::Error>> {
        (*self).flush(address)
    }

    fn read(
        &mut self,
        address: Self::AddressType,
        buf: &mut [u8],
    ) -> impl Future<Output = Result<usize, Self::Error>> {
        (*self).read(address, buf)
    }
}

/// Intermediate type for doing buffer operations
///
/// If the interface error implements [`embedded_io::Error`],
/// then this operation type also implements the [`embedded_io`] traits
pub struct BufferOperation<'b, B, AddressType, Access, Repeat>
where
    B: Block,
    B::Interface: BufferInterfaceBase<AddressType = AddressType>,
    AddressType: Address,
{
    block: &'b mut B,
    address: AddressType,
    #[cfg(feature = "trace")]
    object_id: u32,
    _phantom: PhantomData<(Access, Repeat)>,
}

impl<'b, B, AddressType, Access, Repeat> BufferOperation<'b, B, AddressType, Access, Repeat>
where
    B: Block,
    B::Interface: BufferInterfaceBase<AddressType = AddressType>,
    AddressType: Address,
{
    #[doc(hidden)]
    pub fn new(
        interface: &'b mut B,
        address: <B::Interface as BufferInterfaceBase>::AddressType,
        _object_id: u32,
    ) -> Self {
        Self {
            block: interface,
            address,
            #[cfg(feature = "trace")]
            object_id: _object_id,
            _phantom: PhantomData,
        }
    }

    fn send_event(&mut self, _index: Option<i32>, _bytes: &[u8], _write: bool) {
        #[cfg(feature = "trace")]
        if let Some(trace_interface) = crate::global_trace_interface() {
            use device_driver_trace::encoder::Event;

            Event::new(trace_interface, B::SOURCE_CRC).send_final_frame(trace_interface, |f| {
                f.send_timestamp(trace_interface.timestamp());
                f.send_object_identifier(&device_driver_trace::ObjectIdentifier::new(
                    self.object_id,
                    _index,
                ));
                self.address.get_le_bytes(|address| f.send_address(address));
                f.send_bytes(_write, _bytes);
            });
        }
    }

    /// Write a buffer into this writer, returning how many bytes were written.
    ///
    /// Mirror function of [`embedded_io::Write::write`].
    pub fn write(
        &mut self,
        buf: &[u8],
    ) -> Result<usize, <B::Interface as BufferInterfaceBase>::Error>
    where
        B::Interface: BufferInterface,
        Access: WriteCapability,
        Repeat: NotRepeating,
    {
        let result = self.block.interface().write(self.address, buf);

        if let Ok(len) = result {
            self.send_event(None, &buf[..len], true);
        }

        result
    }

    /// Write a buffer into this writer, returning how many bytes were written.
    ///
    /// Mirror function of [`embedded_io::Write::write`].
    pub fn write_at(
        &mut self,
        index: Repeat::Index,
        buf: &[u8],
    ) -> Result<usize, <B::Interface as BufferInterfaceBase>::Error>
    where
        B::Interface: BufferInterface,
        Access: WriteCapability,
        Repeat: Repeating,
    {
        let result = self
            .block
            .interface()
            .write(Repeat::calc_address(self.address, index), buf);

        if let Ok(len) = result {
            self.send_event(Some(index.index()), &buf[..len], true);
        }

        result
    }

    /// Write a buffer into this writer, returning how many bytes were written.
    ///
    /// Mirror function of [`embedded_io_async::Write::write`].
    pub async fn write_async(
        &mut self,
        buf: &[u8],
    ) -> Result<usize, <B::Interface as BufferInterfaceBase>::Error>
    where
        B::Interface: AsyncBufferInterface,
        Access: WriteCapability,
        Repeat: NotRepeating,
    {
        let result = self.block.interface().write(self.address, buf).await;

        if let Ok(len) = result {
            self.send_event(None, &buf[..len], true);
        }

        result
    }

    /// Write a buffer into this writer, returning how many bytes were written.
    ///
    /// Mirror function of [`embedded_io_async::Write::write`].
    pub async fn write_at_async(
        &mut self,
        index: Repeat::Index,
        buf: &[u8],
    ) -> Result<usize, <B::Interface as BufferInterfaceBase>::Error>
    where
        B::Interface: AsyncBufferInterface,
        Access: WriteCapability,
        Repeat: Repeating,
    {
        let result = self
            .block
            .interface()
            .write(Repeat::calc_address(self.address, index), buf)
            .await;

        if let Ok(len) = result {
            self.send_event(Some(index.index()), &buf[..len], true);
        }

        result
    }

    /// Write an entire buffer into this writer.
    ///
    /// This function calls `write()` in a loop until exactly `buf.len()` bytes have been written, blocking if needed.
    ///
    /// Mirror function of [`embedded_io::Write::write_all`].
    pub fn write_all(
        &mut self,
        mut buf: &[u8],
    ) -> Result<(), <B::Interface as BufferInterfaceBase>::Error>
    where
        B::Interface: BufferInterface,
        Access: WriteCapability,
        Repeat: NotRepeating,
    {
        while !buf.is_empty() {
            match self.write(buf) {
                Ok(0) => panic!("write() returned Ok(0)"),
                Ok(n) => buf = &buf[n..],
                Err(e) => return Err(e),
            }
        }
        Ok(())
    }

    /// Write an entire buffer into this writer.
    ///
    /// This function calls `write()` in a loop until exactly `buf.len()` bytes have been written, blocking if needed.
    ///
    /// Mirror function of [`embedded_io::Write::write_all`].
    pub fn write_all_at(
        &mut self,
        index: Repeat::Index,
        mut buf: &[u8],
    ) -> Result<(), <B::Interface as BufferInterfaceBase>::Error>
    where
        B::Interface: BufferInterface,
        Access: WriteCapability,
        Repeat: Repeating,
    {
        while !buf.is_empty() {
            match self.write_at(index.clone(), buf) {
                Ok(0) => panic!("write() returned Ok(0)"),
                Ok(n) => buf = &buf[n..],
                Err(e) => return Err(e),
            }
        }
        Ok(())
    }

    /// Write an entire buffer into this writer.
    ///
    /// This function calls `write()` in a loop until exactly `buf.len()` bytes have been written, blocking if needed.
    ///
    /// Mirror function of [`embedded_io_async::Write::write_all`].
    pub async fn write_all_async(
        &mut self,
        mut buf: &[u8],
    ) -> Result<(), <B::Interface as BufferInterfaceBase>::Error>
    where
        B::Interface: AsyncBufferInterface,
        Access: WriteCapability,
        Repeat: NotRepeating,
    {
        while !buf.is_empty() {
            match self.write_async(buf).await {
                Ok(0) => panic!("write() returned Ok(0)"),
                Ok(n) => buf = &buf[n..],
                Err(e) => return Err(e),
            }
        }
        Ok(())
    }

    /// Write an entire buffer into this writer.
    ///
    /// This function calls `write()` in a loop until exactly `buf.len()` bytes have been written, blocking if needed.
    ///
    /// Mirror function of [`embedded_io_async::Write::write_all`].
    pub async fn write_all_at_async(
        &mut self,
        index: Repeat::Index,
        mut buf: &[u8],
    ) -> Result<(), <B::Interface as BufferInterfaceBase>::Error>
    where
        B::Interface: AsyncBufferInterface,
        Access: WriteCapability,
        Repeat: Repeating,
    {
        while !buf.is_empty() {
            match self.write_at_async(index.clone(), buf).await {
                Ok(0) => panic!("write() returned Ok(0)"),
                Ok(n) => buf = &buf[n..],
                Err(e) => return Err(e),
            }
        }
        Ok(())
    }

    /// Flush this output stream, blocking until all intermediately buffered contents reach their destination.
    ///
    /// Mirror function of [`embedded_io::Write::flush`].
    pub fn flush(&mut self) -> Result<(), <B::Interface as BufferInterfaceBase>::Error>
    where
        B::Interface: BufferInterface,
        Access: WriteCapability,
        Repeat: NotRepeating,
    {
        self.block.interface().flush(self.address)
    }

    /// Flush this output stream, blocking until all intermediately buffered contents reach their destination.
    ///
    /// Mirror function of [`embedded_io::Write::flush`].
    pub fn flush_at(
        &mut self,
        index: Repeat::Index,
    ) -> Result<(), <B::Interface as BufferInterfaceBase>::Error>
    where
        B::Interface: BufferInterface,
        Access: WriteCapability,
        Repeat: Repeating,
    {
        self.block
            .interface()
            .flush(Repeat::calc_address(self.address, index))
    }

    /// Flush this output stream, blocking until all intermediately buffered contents reach their destination.
    ///
    /// Mirror function of [`embedded_io_async::Write::flush`].
    pub fn flush_async(
        &mut self,
    ) -> impl Future<Output = Result<(), <B::Interface as BufferInterfaceBase>::Error>>
    where
        B::Interface: AsyncBufferInterface,
        Access: WriteCapability,
        Repeat: NotRepeating,
    {
        self.block.interface().flush(self.address)
    }

    /// Flush this output stream, blocking until all intermediately buffered contents reach their destination.
    ///
    /// Mirror function of [`embedded_io_async::Write::flush`].
    pub fn flush_at_async(
        &mut self,
        index: Repeat::Index,
    ) -> impl Future<Output = Result<(), <B::Interface as BufferInterfaceBase>::Error>>
    where
        B::Interface: AsyncBufferInterface,
        Access: WriteCapability,
        Repeat: Repeating,
    {
        self.block
            .interface()
            .flush(Repeat::calc_address(self.address, index))
    }

    /// Read some bytes from this source into the specified buffer, returning how many bytes were read.
    ///
    /// Mirror function of [`embedded_io::Read::read`].
    pub fn read(
        &mut self,
        buf: &mut [u8],
    ) -> Result<usize, <B::Interface as BufferInterfaceBase>::Error>
    where
        B::Interface: BufferInterface,
        Access: ReadCapability,
        Repeat: NotRepeating,
    {
        let result = self.block.interface().read(self.address, buf);

        if let Ok(len) = result {
            self.send_event(None, &buf[..len], false);
        }

        result
    }

    /// Read some bytes from this source into the specified buffer, returning how many bytes were read.
    ///
    /// Mirror function of [`embedded_io::Read::read`].
    pub fn read_at(
        &mut self,
        index: Repeat::Index,
        buf: &mut [u8],
    ) -> Result<usize, <B::Interface as BufferInterfaceBase>::Error>
    where
        B::Interface: BufferInterface,
        Access: ReadCapability,
        Repeat: Repeating,
    {
        let result = self
            .block
            .interface()
            .read(Repeat::calc_address(self.address, index), buf);

        if let Ok(len) = result {
            self.send_event(Some(index.index()), &buf[..len], false);
        }

        result
    }

    /// Read some bytes from this source into the specified buffer, returning how many bytes were read.
    ///
    /// Mirror function of [`embedded_io_async::Read::read`].
    pub async fn read_async(
        &mut self,
        buf: &mut [u8],
    ) -> Result<usize, <B::Interface as BufferInterfaceBase>::Error>
    where
        B::Interface: AsyncBufferInterface,
        Access: ReadCapability,
        Repeat: NotRepeating,
    {
        let result = self.block.interface().read(self.address, buf).await;

        if let Ok(len) = result {
            self.send_event(None, &buf[..len], false);
        }

        result
    }

    /// Read some bytes from this source into the specified buffer, returning how many bytes were read.
    ///
    /// Mirror function of [`embedded_io_async::Read::read`].
    pub async fn read_at_async(
        &mut self,
        index: Repeat::Index,
        buf: &mut [u8],
    ) -> Result<usize, <B::Interface as BufferInterfaceBase>::Error>
    where
        B::Interface: AsyncBufferInterface,
        Access: ReadCapability,
        Repeat: Repeating,
    {
        let result = self
            .block
            .interface()
            .read(Repeat::calc_address(self.address, index), buf)
            .await;

        if let Ok(len) = result {
            self.send_event(Some(index.index()), &buf[..len], false);
        }

        result
    }
}

// ------- embedded-io impls -------
// These impls aren't available for repeated buffers. This is a known limitation

#[cfg(feature = "embedded-io-07")]
impl<B, AddressType, Access, Repeat> embedded_io::ErrorType
    for BufferOperation<'_, B, AddressType, Access, Repeat>
where
    B: Block,
    B::Interface: BufferInterfaceBase<AddressType = AddressType>,
    <B::Interface as BufferInterfaceBase>::Error: embedded_io::Error,
    AddressType: Address,
    Repeat: NotRepeating,
{
    type Error = <B::Interface as BufferInterfaceBase>::Error;
}

#[cfg(feature = "embedded-io-07")]
impl<B, AddressType, Access, Repeat> embedded_io::Write
    for BufferOperation<'_, B, AddressType, Access, Repeat>
where
    B: Block,
    B::Interface: BufferInterface<AddressType = AddressType>,
    <B::Interface as BufferInterfaceBase>::Error: embedded_io::Error,
    Access: WriteCapability,
    AddressType: Address,
    Repeat: NotRepeating,
{
    fn write(&mut self, buf: &[u8]) -> Result<usize, Self::Error> {
        self.write(buf)
    }

    fn flush(&mut self) -> Result<(), Self::Error> {
        self.flush()
    }
}

#[cfg(feature = "embedded-io-07")]
impl<B, AddressType, Access, Repeat> embedded_io::Read
    for BufferOperation<'_, B, AddressType, Access, Repeat>
where
    B: Block,
    B::Interface: BufferInterface<AddressType = AddressType>,
    <B::Interface as BufferInterfaceBase>::Error: embedded_io::Error,
    Access: ReadCapability,
    AddressType: Address,
    Repeat: NotRepeating,
{
    fn read(&mut self, buf: &mut [u8]) -> Result<usize, Self::Error> {
        self.read(buf)
    }
}

#[cfg(feature = "embedded-io-07")]
impl<B, AddressType, Access, Repeat> embedded_io_async::Write
    for BufferOperation<'_, B, AddressType, Access, Repeat>
where
    B: Block,
    B::Interface: AsyncBufferInterface<AddressType = AddressType>,
    <B::Interface as BufferInterfaceBase>::Error: embedded_io::Error,
    Access: WriteCapability,
    AddressType: Address,
    Repeat: NotRepeating,
{
    fn write(&mut self, buf: &[u8]) -> impl Future<Output = Result<usize, Self::Error>> {
        self.write_async(buf)
    }

    fn flush(&mut self) -> impl Future<Output = Result<(), Self::Error>> {
        self.flush_async()
    }
}

#[cfg(feature = "embedded-io-07")]
impl<B, AddressType, Access, Repeat> embedded_io_async::Read
    for BufferOperation<'_, B, AddressType, Access, Repeat>
where
    B: Block,
    B::Interface: AsyncBufferInterface<AddressType = AddressType>,
    <B::Interface as BufferInterfaceBase>::Error: embedded_io::Error,
    Access: ReadCapability,
    AddressType: Address,
    Repeat: NotRepeating,
{
    fn read(&mut self, buf: &mut [u8]) -> impl Future<Output = Result<usize, Self::Error>> {
        self.read_async(buf)
    }
}
