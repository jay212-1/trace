//! Kinds of connections: what plug it is, what it carries, how far it goes
//! and what it can be plugged into.

use serde::{Deserialize, Serialize};

/// What a connection carries (its colour in the plan).
#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Signal {
    Video,
    Audio,
    Lighting,
    Network,
    Comms,
    Control,
    Sync,
    Power,
}

impl Signal {
    pub const ALL: [Signal; 8] = [
        Signal::Video,
        Signal::Audio,
        Signal::Lighting,
        Signal::Network,
        Signal::Comms,
        Signal::Control,
        Signal::Sync,
        Signal::Power,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Signal::Video => "Video",
            Signal::Audio => "Audio",
            Signal::Lighting => "Lighting",
            Signal::Network => "Network",
            Signal::Comms => "Intercom",
            Signal::Control => "Control",
            Signal::Sync => "Sync",
            Signal::Power => "Power",
        }
    }

    /// On dark ground.
    pub fn color(self) -> [u8; 3] {
        match self {
            Signal::Video => [86, 156, 255],
            Signal::Audio => [72, 199, 116],
            Signal::Lighting => [245, 197, 66],
            Signal::Network => [45, 205, 205],
            Signal::Comms => [240, 128, 72],
            Signal::Control => [205, 120, 240],
            Signal::Sync => [170, 180, 195],
            Signal::Power => [240, 92, 100],
        }
    }

    /// On paper.
    pub fn ink(self) -> [u8; 3] {
        match self {
            Signal::Video => [24, 92, 200],
            Signal::Audio => [20, 128, 62],
            Signal::Lighting => [166, 116, 0],
            Signal::Network => [0, 126, 132],
            Signal::Comms => [196, 82, 20],
            Signal::Control => [140, 52, 180],
            Signal::Sync => [92, 102, 118],
            Signal::Power => [190, 30, 44],
        }
    }

    /// Can what comes in as `self` leave the same device as `to`?
    pub fn becomes(self, to: Signal) -> bool {
        use Signal::*;
        self == to
            || matches!(
                (self, to),
                (Video | Audio | Network, Video | Audio | Network)
                    | (Lighting | Comms | Control, Network)
                    | (Network, Lighting | Comms | Control)
            )
    }
}

macro_rules! plugs {
    ($($name:ident, $key:literal, $label:literal, $signal:ident, $socket:literal, $max:literal;)*) => {
        #[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
        pub enum Plug { $($name),* }
        impl Plug {
            pub const ALL: &'static [Plug] = &[$(Plug::$name),*];
            pub fn label(self) -> &'static str { match self { $(Plug::$name => $label),* } }
            pub fn signal(self) -> Signal { match self { $(Plug::$name => Signal::$signal),* } }
            /// The socket it uses: different signals can share one.
            pub fn socket(self) -> &'static str { match self { $(Plug::$name => $socket),* } }
            /// Longest usual cable in metres; 0 = no fixed limit.
            pub fn max_length(self) -> f32 { match self { $(Plug::$name => $max),* } }
            /// The short name used by the device library.
            pub fn key(self) -> &'static str { match self { $(Plug::$name => $key),* } }
        }
    };
}

plugs! {
    Sdi, "sdi", "SDI", Video, "BNC", 100.0;
    Hdmi, "hdmi", "HDMI", Video, "HDMI", 10.0;
    DisplayPort, "dp", "DisplayPort", Video, "DisplayPort", 5.0;
    HdBaseT, "hdbt", "HDBaseT", Video, "RJ45", 100.0;
    VideoFiber, "vfib", "Video fibre", Video, "fibre", 0.0;
    UsbVideo, "usbv", "USB video", Video, "USB", 5.0;
    Ndi, "ndi", "NDI", Video, "RJ45", 100.0;
    RfVideo, "rfv", "Wireless video", Video, "radio", 0.0;
    Xlr, "xlr", "XLR analog", Audio, "XLR", 0.0;
    Jack, "jack", "Jack 6.3 mm", Audio, "jack", 0.0;
    MiniJack, "mini", "Mini jack 3.5 mm", Audio, "mini jack", 0.0;
    Rca, "rca", "RCA / Cinch", Audio, "RCA", 0.0;
    Multicore, "multi", "Multicore", Audio, "multicore", 0.0;
    Aes, "aes", "AES/EBU", Audio, "XLR", 100.0;
    Spdif, "spdif", "S/PDIF", Audio, "RCA", 10.0;
    Adat, "adat", "ADAT", Audio, "Toslink", 10.0;
    Madi, "madi", "MADI", Audio, "BNC", 100.0;
    MadiCat, "madicat", "MADI over Cat", Audio, "RJ45", 100.0;
    Aes50, "aes50", "AES50", Audio, "RJ45", 100.0;
    Ultranet, "ultra", "Ultranet", Audio, "RJ45", 75.0;
    StageConnect, "stgc", "StageConnect", Audio, "XLR", 0.0;
    UsbAudio, "usba", "USB audio", Audio, "USB", 5.0;
    Speaker, "spk", "Speaker (speakON)", Audio, "speakON", 0.0;
    RfAudio, "rfa", "Wireless audio", Audio, "radio", 0.0;
    Dmx, "dmx", "DMX", Lighting, "XLR 5-pin", 300.0;
    Lan, "lan", "Network (RJ45)", Network, "RJ45", 100.0;
    LanFiber, "lanfib", "Network fibre", Network, "fibre", 0.0;
    Wifi, "wifi", "Wi-Fi", Network, "radio", 0.0;
    Internet, "wan", "Internet line", Network, "internet", 0.0;
    PartyLine, "pl", "Intercom line", Comms, "XLR", 0.0;
    RfComms, "rfc", "Wireless intercom", Comms, "radio", 0.0;
    LanControl, "ctl", "Control (RJ45)", Control, "RJ45", 100.0;
    Midi, "midi", "MIDI", Control, "DIN", 15.0;
    Rs422, "rs422", "RS-422", Control, "RS-422", 0.0;
    Gpi, "gpi", "GPI / tally", Control, "GPI", 0.0;
    Ltc, "ltc", "Timecode (LTC)", Control, "LTC", 0.0;
    Usb, "usb", "USB data", Control, "USB", 5.0;
    Reference, "ref", "Reference", Sync, "BNC", 0.0;
    WordClock, "wclk", "Word clock", Sync, "BNC", 0.0;
    Schuko, "schuko", "230 V Schuko", Power, "Schuko", 0.0;
    Iec, "iec", "230 V IEC", Power, "IEC", 0.0;
    PowerCon, "pcon", "powerCON", Power, "powerCON", 0.0;
    True1, "true1", "powerCON TRUE1", Power, "TRUE1", 0.0;
    Cee16, "cee16", "CEE 16 A", Power, "CEE 16 A", 0.0;
    Cee32, "cee32", "CEE 32 A", Power, "CEE 32 A", 0.0;
    Cee63, "cee63", "CEE 63 A", Power, "CEE 63 A", 0.0;
    Cee125, "cee125", "CEE 125 A", Power, "CEE 125 A", 0.0;
    Dc, "dc", "DC supply", Power, "DC", 0.0;
}

/// How an output fits an input.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Fit {
    Same,
    /// Passive: another plug at the end is enough.
    Adapter,
    /// Why it cannot work.
    Wrong(String),
}

impl Plug {
    pub fn parse(key: &str) -> Option<Plug> {
        Plug::ALL.iter().copied().find(|p| p.key() == key)
    }

    pub fn is_radio(self) -> bool {
        self.socket() == "radio"
    }

    /// A socket of an ordinary network, whatever it is used for.
    pub fn is_lan(self) -> bool {
        matches!(self, Plug::Lan | Plug::LanControl | Plug::Ndi)
    }

    /// Can what comes in here leave the same device through `to`?
    pub fn passes(self, to: Plug) -> bool {
        // MIDI and DMX sockets of a USB interface.
        let usb = |a: Plug, b: Plug| a.socket() == "USB" && matches!(b, Plug::Midi | Plug::Dmx);
        self.signal().becomes(to.signal()) || usb(self, to) || usb(to, self)
    }

    /// Can one output feed several inputs without a splitter?
    pub fn splits(self) -> bool {
        self.is_radio()
            || matches!(
                self,
                Plug::Xlr | Plug::Jack | Plug::Speaker | Plug::PartyLine | Plug::Ltc
            )
    }

    /// Plug this output into `to`.
    pub fn fits(self, to: Plug) -> Fit {
        use Plug::*;
        if self == to {
            return Fit::Same;
        }
        // One kind of cable, whatever runs over it.
        if self.socket() == "USB" && to.socket() == "USB" {
            return Fit::Same;
        }
        // The same network, whatever the port is used for.
        if self.is_lan() && to.is_lan() {
            return Fit::Same;
        }
        const GROUPS: &[&[Plug]] = &[
            &[Xlr, Jack, MiniJack, Rca, Multicore],
            &[Ltc, Xlr, Jack],
            &[Schuko, Iec, PowerCon, True1],
        ];
        if GROUPS.iter().any(|g| g.contains(&self) && g.contains(&to))
            || (self == DisplayPort && to == Hdmi)
        {
            return Fit::Adapter;
        }
        let (a, b) = (self.label(), to.label());
        Fit::Wrong(if self.socket() == to.socket() {
            format!(
                "{a} into {b}: the {} plug fits, but the signals are different",
                self.socket()
            )
        } else if self.signal() == Signal::Power && to.signal() == Signal::Power {
            format!("{a} into {b}: needs a power distribution in between")
        } else {
            format!("{a} into {b}: needs a converter in between")
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fits() {
        assert_eq!(Plug::Sdi.fits(Plug::Sdi), Fit::Same);
        assert_eq!(Plug::Lan.fits(Plug::LanControl), Fit::Same);
        assert_eq!(Plug::Ndi.fits(Plug::Lan), Fit::Same);
        assert_eq!(Plug::Lan.fits(Plug::Ndi), Fit::Same);
        assert!(matches!(Plug::Ndi.fits(Plug::HdBaseT), Fit::Wrong(_)));
        assert_eq!(Plug::DisplayPort.fits(Plug::Hdmi), Fit::Adapter);
        assert!(matches!(Plug::Hdmi.fits(Plug::DisplayPort), Fit::Wrong(_)));
        let Fit::Wrong(t) = Plug::Aes50.fits(Plug::Lan) else {
            panic!("AES50 is no network")
        };
        assert!(t.contains("plug fits"));
        let Fit::Wrong(t) = Plug::Sdi.fits(Plug::Hdmi) else {
            panic!()
        };
        assert!(t.contains("converter"));
    }

    #[test]
    fn keys_are_unique() {
        let keys: std::collections::HashSet<_> = Plug::ALL.iter().map(|p| p.key()).collect();
        assert_eq!(keys.len(), Plug::ALL.len());
    }
}
