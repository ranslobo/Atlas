use rf_win::dock::status_order::Status;
use crate::t;

/// The button's name in the list.
pub fn name(which: Status) -> &'static str {
    match which {
        Status::Eject => t!("Güvenli kaldırma"),
        Status::Security => t!("Windows Güvenliği"),
        // (the IME's mode has no row of its own: it goes with the input language)
        Status::Language | Status::ImeMode => t!("Giriş dili"),
        Status::Network => t!("Ağ"),
        Status::Volume => t!("Ses"),
        Status::Battery => t!("Pil"),
    }
}
