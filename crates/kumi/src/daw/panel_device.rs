//! The panel's devices inside Live, as the app reaches them: Live's own crate makes them, and this is the place outside
//! Live's provider where the app may name that crate (nothing else does: the app reaches each DAW only through the DAW
//! table). They're Live's alone: no other DAW Kumi works with shows a panel through a Max for Live device.
//!
//! What it makes is files: the app writes them where it says, and puts a copy in the producer's User Library when asked.

use kumi_daw_ableton::panel_device::{in_library, PanelDevice};
use kumi_types::system::Env;
use std::path::{Path, PathBuf};

/// A device made for this machine, ready to be written.
pub struct Device {
    /// Its name, in Live's Browser and on its title bar.
    pub name: &'static str,
    /// What it does, in a line.
    pub does: &'static str,
    /// The file, as Live reads it.
    pub bytes: Vec<u8>,
}

/// The devices for the page `kumi --panel` writes, the main one first. The rules one breaks, or why the page has no
/// address, instead of any: the app says them rather than writing something Live would show broken.
pub fn devices(page: &Path) -> Result<Vec<Device>, Vec<String>> {
    PanelDevice::ALL
        .into_iter()
        .map(|device| {
            let does = match device {
                PanelDevice::Window => "its Open Kumi button shows the panel in a window of its own",
                PanelDevice::Strip => "shows the panel on the device itself, in less room",
            };
            Ok(Device { name: device.name(), does, bytes: device.file(page)? })
        })
        .collect()
}

/// The folder in Live's User Library the producer's own devices are listed in: `Kumi/Audio Effects`, where Kumi Ears and
/// the devices Kumi builds go. None where no User Library can be found (Live never opened on this computer), and then
/// nothing is guessed.
pub fn install_folder(env: &Env) -> Option<PathBuf> {
    Some(in_library(Path::new(&kumi_daw_ableton::app::folders::live_user_library(env)?)))
}

/// That folder as a producer reads it in Live's Browser ("Kumi/Audio Effects").
pub fn library_folder() -> String {
    kumi_daw_ableton::panel_device::library_folder()
}
