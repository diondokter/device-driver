use device_driver::{
    Block, CommandInterface, CommandInterfaceBase, FieldsetMetadata, RegisterInterface,
    RegisterInterfaceBase,
};

pub struct DeviceInterface {
    last_address: u8,
    device_memory: [u8; 128],
}

impl Default for DeviceInterface {
    fn default() -> Self {
        Self::new()
    }
}

impl DeviceInterface {
    pub const fn new() -> Self {
        Self {
            last_address: 0xFF,
            device_memory: [0; 128],
        }
    }
}

impl RegisterInterfaceBase for DeviceInterface {
    type Error = !;
    type AddressType = u8;
}
impl RegisterInterface for DeviceInterface {
    fn write_register(
        &mut self,
        address: Self::AddressType,
        data: &mut [u8],
        _metadata: &FieldsetMetadata,
    ) -> Result<(), Self::Error> {
        println!("{address}");
        self.device_memory[address as usize..][..data.len()].copy_from_slice(data);
        self.last_address = address;

        Ok(())
    }

    fn read_register(
        &mut self,
        address: Self::AddressType,
        data: &mut [u8],
        _metadata: &FieldsetMetadata,
    ) -> Result<(), Self::Error> {
        data.copy_from_slice(&self.device_memory[address as usize..][..data.len()]);
        self.last_address = address;
        Ok(())
    }
}
impl CommandInterfaceBase for DeviceInterface {
    type Error = !;
    type AddressType = u8;
}
impl CommandInterface for DeviceInterface {
    fn dispatch_command(
        &mut self,
        address: Self::AddressType,
        _input: &mut [u8],
        _input_metadata: &FieldsetMetadata,
        _output: &mut [u8],
        _output_metadata: &FieldsetMetadata,
    ) -> Result<(), Self::Error> {
        self.last_address = address;
        Ok(())
    }
}

device_driver::compile!(
    options: "--rust-defmt-feature=defmt",
    unstable_ddsl: "
        manifest Foo {
            device MyTestDevice {
                register-address-type: u8,
                command-address-type: u8,
                default-access: RW,
                register-address-mode: indexed,

                register OutputPort {
                    address: 0x00, 
                    reset: 0b0101_0101, 
                    fields: fieldset _ {  
                        size-bytes: 1,
                        field O[8 stride 1] 0,  
                    }
                },

                register UnspecifiedIndexed[2] {
                    address: 0x01,
                    fields: fieldset _ {  
                        size-bytes: 1,
                        field value 7:0,  
                    }
                },
                register AutoIndexed[2 stride _] {
                    address: 0x03,
                    fields: UnspecifiedIndexed,
                },

                command MyCommand[2] {
                    address: 0,
                },
            },
            device MyMappedDevice {
                register-address-type: u8,
                default-access: RW,
                register-address-mode: mapped,
                default-byte-order: LE,

                register UnspecifiedMapped[2] {
                    address: 0x00,
                    fields: fieldset _ {  
                        size-bytes: 2,
                        field value 7:0,  
                    }
                },
                register AutoMapped[2 stride _] {
                    address: 0x04,
                    fields: UnspecifiedMapped,
                },
            },
        }
    "
);

#[test]
fn field_repeats() {
    let mut device = MyTestDevice::new(DeviceInterface::new());

    let reset = device.output_port().reset_value();
    println!("reset value: {reset:?}, {:b}", reset.bits[0]);

    for i in 0..8 {
        let read_value = reset.o(i);
        let expected_value = i.is_multiple_of(2);
        println!("{i} - read: {read_value}, expected: {expected_value}");
        assert_eq!(read_value, expected_value, "{i}");
    }
}

#[test]
fn indexed_registers_auto_repeats() {
    let mut device = MyTestDevice::new(DeviceInterface::new());
    device.unspecified_indexed().read_at(1).unwrap();
    assert_eq!(device.interface().last_address, 0x02);
    device.auto_indexed().read_at(1).unwrap();
    assert_eq!(device.interface().last_address, 0x04);
}

#[test]
fn mapped_registers_auto_repeats() {
    let mut device = MyMappedDevice::new(DeviceInterface::new());
    device.unspecified_mapped().read_at(1).unwrap();
    assert_eq!(device.interface().last_address, 0x02);
    device.auto_mapped().read_at(1).unwrap();
    assert_eq!(device.interface().last_address, 0x06);
}

#[test]
fn command_auto_repeats() {
    let mut device = MyTestDevice::new(DeviceInterface::new());
    device.my_command().dispatch_at(0).unwrap();
    assert_eq!(device.interface().last_address, 0x00);
    device.my_command().dispatch_at(1).unwrap();
    assert_eq!(device.interface().last_address, 0x01);
}
