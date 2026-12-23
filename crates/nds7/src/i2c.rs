// SPDX-License-Identifier: Zlib
//! Devices on the I2C bus of the DSi.

use calico::{i2c, regs::REG_I2C_CNT};

pub use calico::abi::mcu::*;

/// Registers of the power management.
#[doc(alias("I2CREGPM_BATUNK", "I2CREGPM_PWRIF", "I2CREGPM_PWRCNT", "I2CREGPM_MMCPWR"))]
#[doc(alias("I2CREGPM_BATTERY", "I2CREGPM_CAMLED", "I2CREGPM_VOL", "I2CREGPM_RESETFLAG"))]
pub use calico::abi::mcu::McuRegister;

#[doc(alias("i2cDevices", "I2C_CAM0", "I2C_CAM1", "I2C_UNK1", "I2C_UNK2", "I2C_PM"))]
#[doc(alias("I2C_UNK3", "I2C_GPIO"))]
pub use calico::i2c::I2cDevice;
pub use calico::i2c::{I2cBus, NoAnswer, lock};

/// Waits until the bus has finished a transfer.
#[doc(alias = "i2cWaitBusy")]
pub fn wait_busy() {
    while REG_I2C_CNT.read() & 0x80 != 0 {}
}

/// Writes a register while no other thread uses the bus.
#[doc(alias = "i2cWriteRegister")]
pub fn write_register(device: I2cDevice, register: u8, data: u8) -> Result<(), NoAnswer> {
    i2c::lock().write(device, register, data)
}

/// Reads a register while no other thread uses the bus.
#[doc(alias = "i2cReadRegister")]
pub fn read_register(device: I2cDevice, register: u8) -> Result<u8, NoAnswer> {
    i2c::lock().read(device, register)
}
