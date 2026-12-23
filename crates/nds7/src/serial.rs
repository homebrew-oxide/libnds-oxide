// SPDX-License-Identifier: Zlib
//! Devices on the SPI bus: power management, firmware and touch screen.

pub use calico::abi::spi::*;
pub use calico::spi::*;
pub use nds_hw::serial::*;

#[doc(alias = "SPI_ENABLE")]
pub use calico::abi::spi::SPICNT_ENABLE;

#[doc(alias = "SPI_IRQ")]
pub use calico::abi::spi::SPICNT_IRQ_ENABLE;

#[doc(alias = "SPI_BUSY")]
pub use calico::abi::spi::SPICNT_BUSY;

/// The device stays selected after a byte.
#[doc(alias = "SPI_CONTINUOUS")]
pub use calico::abi::spi::SPICNT_HOLD;

/// Transfers 16 bits at once, which does not work well.
pub const SPI_HWORD_MODE: u32 = 1 << 10;

#[doc(alias(
    "SPI_BAUD_4MHz",
    "SPI_BAUD_2MHz",
    "SPI_BAUD_1MHz",
    "SPI_BAUD_512KHz",
    "SPI_BAUD_8MHz"
))]
pub use calico::abi::spi::SpiBaudrate;

#[doc(alias("SPI_DEVICE_POWER", "SPI_DEVICE_FIRMWARE", "SPI_DEVICE_NVRAM"))]
#[doc(alias("SPI_DEVICE_TOUCH", "SPI_DEVICE_MICROPHONE"))]
pub use calico::abi::spi::SpiDevice;

/// Input pins for X, Y, the pen and the lid.
#[doc(alias = "REG_KEYXY")]
pub use calico::regs::REG_RCNT_EXT;

/// Pins of the clock chip.
#[doc(alias = "RTC_CR")]
pub use calico::regs::REG_RCNT_RTC;

/// Commands of the memory that holds the firmware.
pub mod firmware {
    #[doc(alias = "FIRMWARE_WREN")]
    pub const ENABLE_WRITING: u8 = 0x06;
    #[doc(alias = "FIRMWARE_WRDI")]
    pub const DISABLE_WRITING: u8 = 0x04;
    #[doc(alias = "FIRMWARE_RDID")]
    pub const READ_ID: u8 = 0x9f;
    #[doc(alias = "FIRMWARE_RDSR")]
    pub const READ_STATUS: u8 = 0x05;
    #[doc(alias = "FIRMWARE_READ")]
    pub const READ: u8 = 0x03;
    /// Erases a page and writes to it.
    #[doc(alias = "FIRMWARE_PW")]
    pub const WRITE_PAGE: u8 = 0x0a;
    /// Writes to a page that is erased.
    #[doc(alias = "FIRMWARE_PP")]
    pub const PROGRAM_PAGE: u8 = 0x02;
    #[doc(alias = "FIRMWARE_FAST")]
    pub const READ_FAST: u8 = 0x0b;
    #[doc(alias = "FIRMWARE_PE")]
    pub const ERASE_PAGE: u8 = 0xdb;
    #[doc(alias = "FIRMWARE_SE")]
    pub const ERASE_SECTOR: u8 = 0xd8;
    #[doc(alias = "FIRMWARE_DP")]
    pub const POWER_DOWN: u8 = 0xb9;
    #[doc(alias = "FIRMWARE_RDP")]
    pub const WAKE_UP: u8 = 0xab;
}
