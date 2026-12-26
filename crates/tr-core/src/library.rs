//! The device library: general templates and real models, plus the user's own
//! devices (kept in a file of their own).
//!
//! Ports are written as `<Name:plug; >Name:plug`: `<` input, `>` output, `=`
//! both ways (right side), `[` both ways (left side). `In 1-8` makes eight.
//! Sockets of real models follow the makers' published data; sockets that do
//! not matter for a plan (headphones, card slots, service USB) are left out.

use crate::model::{Device, Dir, Port, Role, Routing};
use crate::plug::Plug;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Kind {
    Cameras,
    Mixers,
    Recorders,
    Converters,
    Streaming,
    Displays,
    Computers,
    Consoles,
    Stageboxes,
    Microphones,
    Speakers,
    Lighting,
    Network,
    Comms,
    Power,
}

impl Kind {
    pub const ALL: [Kind; 15] = [
        Kind::Cameras,
        Kind::Mixers,
        Kind::Recorders,
        Kind::Converters,
        Kind::Streaming,
        Kind::Displays,
        Kind::Computers,
        Kind::Consoles,
        Kind::Stageboxes,
        Kind::Microphones,
        Kind::Speakers,
        Kind::Lighting,
        Kind::Network,
        Kind::Comms,
        Kind::Power,
    ];
    pub fn label(self) -> &'static str {
        match self {
            Kind::Cameras => "Cameras",
            Kind::Mixers => "Video mixers and routers",
            Kind::Recorders => "Recorders and players",
            Kind::Converters => "Converters and splitters",
            Kind::Streaming => "Streaming and links",
            Kind::Displays => "Screens and projectors",
            Kind::Computers => "Computers",
            Kind::Consoles => "Audio consoles",
            Kind::Stageboxes => "Stageboxes and audio network",
            Kind::Microphones => "Microphones and sources",
            Kind::Speakers => "Speakers and amplifiers",
            Kind::Lighting => "Lighting",
            Kind::Network => "Network",
            Kind::Comms => "Intercom and control",
            Kind::Power => "Power",
        }
    }
}

pub struct Template {
    pub kind: Kind,
    /// The name a new device gets.
    pub name: &'static str,
    /// Maker and model; empty for general devices.
    pub model: &'static str,
    role: Role,
    routing: Routing,
    ports: &'static str,
}

impl Template {
    pub fn title(&self) -> &'static str {
        if self.model.is_empty() {
            self.name
        } else {
            self.model
        }
    }
    pub fn device(&self) -> Device {
        device(
            self.name,
            self.model,
            self.role,
            self.routing.clone(),
            self.ports,
        )
    }
}

/// A device from a line of ports. Port ids are 1, 2, 3 … until it is put
/// into a project.
pub fn device(name: &str, model: &str, role: Role, routing: Routing, ports: &str) -> Device {
    let mut d = Device {
        name: name.into(),
        model: model.into(),
        role,
        routing,
        ports: parse(ports),
        ..Device::default()
    };
    d.compact = d.ports.len() > 24;
    d
}

/// Read a line of ports; what cannot be read is left out (a test makes sure
/// that nothing in the library is).
fn parse(ports: &str) -> Vec<Port> {
    let mut out: Vec<Port> = Vec::new();
    for item in ports.split(';').map(str::trim).filter(|s| !s.is_empty()) {
        let mut chars = item.chars();
        let (dir, left) = match chars.next() {
            Some('<') => (Dir::In, false),
            Some('>') => (Dir::Out, false),
            Some('=') => (Dir::Both, false),
            Some('[') => (Dir::Both, true),
            _ => continue,
        };
        let Some((name, plug)) = chars.as_str().split_once(':') else {
            continue;
        };
        let Some(plug) = Plug::parse(plug.trim()) else {
            continue;
        };
        for name in names(name.trim()) {
            out.push(Port {
                id: out.len() as u64 + 1,
                name,
                dir,
                plug,
                left,
            });
        }
    }
    out
}

/// "In 1-3" → In 1, In 2, In 3.
pub fn names(name: &str) -> Vec<String> {
    let cut = name.rfind(' ').map_or(0, |i| i + 1);
    let (stem, last) = name.split_at(cut);
    if let Some((a, b)) = last.split_once('-') {
        if let (Ok(a), Ok(b)) = (a.parse::<u32>(), b.parse::<u32>()) {
            if a <= b && b - a < 256 {
                return (a..=b).map(|n| format!("{stem}{n}")).collect();
            }
        }
    }
    vec![name.to_string()]
}

pub fn templates() -> &'static [Template] {
    T
}

const fn t(
    kind: Kind,
    name: &'static str,
    model: &'static str,
    role: Role,
    routing: Routing,
    ports: &'static str,
) -> Template {
    Template {
        kind,
        name,
        model,
        role,
        routing,
        ports,
    }
}

use Role::{Both, Destination, Source, Through};
use Routing::{All, Line, None as Nothing, Paired, Switch};

static T: &[Template] = &[
    // Cameras
    t(Kind::Cameras, "Camera", "", Source, Nothing, "<Reference:ref; <Power:schuko; >SDI Out:sdi; >HDMI Out:hdmi"),
    t(Kind::Cameras, "PTZ camera", "", Source, Nothing, "[Network:lan; >SDI Out:sdi; >HDMI Out:hdmi"),
    t(Kind::Cameras, "Studio camera with return", "", Source, Nothing, "<Return:sdi; <Reference:ref; <Tally:gpi; >SDI Out:sdi; =Intercom:pl"),
    t(Kind::Cameras, "Webcam", "", Source, Nothing, ">USB:usbv"),
    // Video mixers
    t(Kind::Mixers, "Video mixer", "", Through, All, "<In 1-8:sdi; <Audio In:xlr; <Reference:ref; <Power:iec; >Program:sdi; >Aux 1-2:sdi; >Multiview:hdmi; =Control:ctl"),
    t(Kind::Mixers, "Video matrix", "", Through, All, "<In 1-16:sdi; <Reference:ref; <Power:iec; >Out 1-16:sdi; =Control:ctl"),
    t(Kind::Mixers, "HDMI matrix", "", Through, All, "<In 1-4:hdmi; >Out 1-4:hdmi; =Control:ctl"),
    t(Kind::Mixers, "ATEM Mini Pro", "Blackmagic ATEM Mini Pro", Through, All, "<HDMI 1-4:hdmi; <Mic 1-2:mini; <Power:dc; >HDMI Out:hdmi; >USB Webcam:usbv; =Ethernet:lan"),
    t(Kind::Mixers, "ATEM Mini Pro ISO", "Blackmagic ATEM Mini Pro ISO", Through, All, "<HDMI 1-4:hdmi; <Mic 1-2:mini; <Power:dc; >HDMI Out:hdmi; >USB Webcam:usbv; =Ethernet:lan"),
    t(Kind::Mixers, "ATEM Mini Extreme", "Blackmagic ATEM Mini Extreme", Through, All, "<HDMI 1-8:hdmi; <Mic 1-2:mini; <Power:dc; >HDMI Out 1-2:hdmi; >Audio Out:mini; >USB Webcam 1-2:usbv; =Ethernet:lan"),
    t(Kind::Mixers, "ATEM Mini Extreme ISO G2", "Blackmagic ATEM Mini Extreme ISO G2", Through, All, "<HDMI 1-8:hdmi; <Mic 1-2:xlr; <MADI In:madi; <Power:dc; >HDMI Out 1-3:hdmi; >USB Webcam 1-2:usbv; =Ethernet:lan; =Ethernet 10G:lan"),
    t(Kind::Mixers, "ATEM TVS HD8", "Blackmagic ATEM Television Studio HD8", Through, All, "<SDI In 1-8:sdi; <Audio In 1-2:xlr; <RCA In 1-2:rca; <MADI In:madi; <Timecode In:ltc; <Reference In:ref; <Power:iec; >Program:sdi; >Aux 1-2:sdi; >SDI Out 1-8:sdi; >Multiview SDI:sdi; >Multiview HDMI:hdmi; >Audio Out 1-4:jack; >MADI Out:madi; >Timecode Out:ltc; >Reference Out:ref; >USB Webcam 1-2:usbv; =Talkback:pl; =Ethernet 1-4:lan"),
    t(Kind::Mixers, "ATEM TVS HD8 ISO", "Blackmagic ATEM Television Studio HD8 ISO", Through, All, "<SDI In 1-8:sdi; <Audio In 1-2:xlr; <RCA In 1-2:rca; <MADI In:madi; <Timecode In:ltc; <Reference In:ref; <Power:iec; >Program:sdi; >Aux 1-2:sdi; >SDI Out 1-8:sdi; >Multiview SDI:sdi; >Multiview HDMI:hdmi; >Audio Out 1-4:jack; >MADI Out:madi; >Timecode Out:ltc; >Reference Out:ref; >USB Webcam 1-2:usbv; =Talkback:pl; =Ethernet 1-4:lan"),
    t(Kind::Mixers, "ATEM TVS 4K8", "Blackmagic ATEM Television Studio 4K8", Through, All, "<SDI In 1-8:sdi; <Audio In 1-2:xlr; <RCA In 1-2:rca; <MADI In:madi; <Timecode In:ltc; <Reference In:ref; <Power:iec; >Program:sdi; >Aux 1-10:sdi; >Multiview SDI:sdi; >Multiview HDMI:hdmi; >Audio Out 1-4:jack; >MADI Out:madi; >Timecode Out:ltc; >Reference Out:ref; >USB Webcam 1-2:usbv; =Talkback:pl; =Ethernet 1-4:lan"),
    // Recorders and players
    t(Kind::Recorders, "Recorder", "", Destination, All, "<SDI In:sdi; <Power:iec; >SDI Out:sdi; >HDMI Out:hdmi"),
    t(Kind::Recorders, "Video player", "", Source, Nothing, "<Power:iec; >SDI Out:sdi; >HDMI Out:hdmi"),
    t(Kind::Recorders, "Audio player", "", Source, Nothing, ">Out L:xlr; >Out R:xlr"),
    t(Kind::Recorders, "HyperDeck HD Mini", "Blackmagic HyperDeck Studio HD Mini", Both, All, "<SDI In:sdi; <Timecode In:ltc; <Reference In:ref; <RS-422 In:rs422; <Power:iec; >SDI Out:sdi; >HDMI Out:hdmi; >Timecode Out:ltc; >Reference Out:ref; =Ethernet:lan"),
    t(Kind::Recorders, "HyperDeck HD Plus", "Blackmagic HyperDeck Studio HD Plus", Both, All, "<SDI In:sdi; <HDMI In:hdmi; <Timecode In:ltc; <Reference In:ref; <RS-422 In:rs422; <Power:iec; >SDI Out 1-2:sdi; >Monitor SDI:sdi; >HDMI Out:hdmi; >Timecode Out:ltc; >Reference Out:ref; >RS-422 Out:rs422; =Ethernet:lan"),
    t(Kind::Recorders, "HyperDeck HD Pro", "Blackmagic HyperDeck Studio HD Pro", Both, All, "<SDI In:sdi; <HDMI In:hdmi; <Timecode In:ltc; <Reference In:ref; <RS-422 In:rs422; <Power:iec; >SDI Out 1-2:sdi; >Monitor SDI:sdi; >HDMI Out:hdmi; >Timecode Out:ltc; >Reference Out:ref; >RS-422 Out:rs422; =Ethernet:lan"),
    // Converters
    t(Kind::Converters, "SDI to HDMI", "", Through, All, "<SDI In:sdi; >HDMI Out:hdmi; >SDI Loop:sdi"),
    t(Kind::Converters, "HDMI to SDI", "", Through, All, "<HDMI In:hdmi; >SDI Out:sdi"),
    t(Kind::Converters, "SDI splitter", "", Through, All, "<SDI In:sdi; >Out 1-4:sdi"),
    t(Kind::Converters, "HDMI splitter", "", Through, All, "<HDMI In:hdmi; >Out 1-2:hdmi"),
    t(Kind::Converters, "Scaler", "", Through, All, "<HDMI In:hdmi; <SDI In:sdi; >HDMI Out:hdmi; >SDI Out:sdi"),
    t(Kind::Converters, "HDMI capture", "", Through, All, "<HDMI In:hdmi; >USB Out:usbv"),
    t(Kind::Converters, "Fibre sender", "", Through, All, "<SDI In:sdi; >Fibre Out:vfib"),
    t(Kind::Converters, "Fibre receiver", "", Through, All, "<Fibre In:vfib; >SDI Out:sdi"),
    t(Kind::Converters, "HDBaseT sender", "", Through, All, "<HDMI In:hdmi; >HDBaseT Out:hdbt"),
    t(Kind::Converters, "HDBaseT receiver", "", Through, All, "<HDBaseT In:hdbt; >HDMI Out:hdmi"),
    t(Kind::Converters, "Audio embedder", "", Through, All, "<SDI In:sdi; <Audio L:xlr; <Audio R:xlr; >SDI Out:sdi"),
    t(Kind::Converters, "Audio de-embedder", "", Through, All, "<SDI In:sdi; >SDI Out:sdi; >Audio L:xlr; >Audio R:xlr"),
    t(Kind::Converters, "SDI to HDMI", "Blackmagic Micro Converter SDI to HDMI", Through, All, "<SDI In:sdi; <USB Power:dc; >HDMI Out:hdmi; >SDI Loop:sdi"),
    t(Kind::Converters, "HDMI to SDI", "Blackmagic Micro Converter HDMI to SDI", Through, All, "<HDMI In:hdmi; <USB Power:dc; >SDI Out 1-2:sdi"),
    t(Kind::Converters, "SDI/HDMI both ways", "Blackmagic Micro Converter BiDirectional SDI/HDMI", Through, Paired, "<SDI In:sdi; <HDMI In:hdmi; <USB Power:dc; >HDMI Out:hdmi; >SDI Out:sdi"),
    // Streaming and links
    t(Kind::Streaming, "Stream encoder", "", Through, All, "<SDI In:sdi; <HDMI In:hdmi; <Power:iec; =Network:lan"),
    t(Kind::Streaming, "Streaming platform", "", Destination, Nothing, "<Main:wan; <Backup:wan"),
    t(Kind::Streaming, "Internet router", "", Through, Switch, "[LAN 1-4:lan; =Internet:wan"),
    t(Kind::Streaming, "Wireless video sender", "", Through, All, "<SDI In:sdi; <HDMI In:hdmi; >Radio:rfv"),
    t(Kind::Streaming, "Wireless video receiver", "", Through, All, "<Radio:rfv; >SDI Out:sdi; >HDMI Out:hdmi"),
    t(Kind::Streaming, "Line to broadcaster", "", Destination, Nothing, "<Main:sdi; <Backup:sdi"),
    // Displays
    t(Kind::Displays, "Projector", "", Destination, Nothing, "<HDMI:hdmi; <SDI:sdi; <HDBaseT:hdbt; <Power:schuko"),
    t(Kind::Displays, "Screen", "", Destination, Nothing, "<HDMI:hdmi; <Power:schuko"),
    t(Kind::Displays, "SDI monitor", "", Destination, All, "<SDI In:sdi; <HDMI In:hdmi; <Power:schuko; >SDI Loop:sdi"),
    t(Kind::Displays, "LED processor", "", Through, All, "<HDMI:hdmi; <SDI:sdi; <DisplayPort:dp; <Power:iec; >LED data 1-4:hdbt"),
    t(Kind::Displays, "LED wall", "", Destination, Nothing, "<Data 1-4:hdbt; <Power:pcon"),
    // Computers
    t(Kind::Computers, "Computer", "", Both, Nothing, "<USB video:usbv; <USB audio in:usba; <Power:schuko; >HDMI Out:hdmi; >USB audio out:usba; =Network:lan"),
    t(Kind::Computers, "Presentation laptop", "", Source, Nothing, "<Power:schuko; >HDMI Out:hdmi; >Audio Out:mini; =Network:lan"),
    t(Kind::Computers, "Show computer", "", Source, Nothing, "<Power:schuko; >HDMI Out:hdmi; >USB audio:usba; >MIDI Out:midi; =Network:lan"),
    t(Kind::Computers, "Audio interface", "", Through, All, "<USB:usba; <In 1-2:xlr; >Out 1-8:jack; >USB Out:usba"),
    // Consoles
    t(Kind::Consoles, "Audio console", "", Through, All, "<In 1-32:xlr; <Power:iec; >Main L:xlr; >Main R:xlr; >Out 1-14:xlr; =Stage line:aes50; =Control:ctl"),
    t(Kind::Consoles, "Small mixer", "", Through, All, "<Mic 1-4:xlr; <Line 1-4:jack; <Power:schuko; >Main L:xlr; >Main R:xlr; >Aux 1-2:jack"),
    t(Kind::Consoles, "X32", "Behringer X32", Through, All, "<In 1-32:xlr; <Aux In 1-6:jack; <Power:iec; >Out 1-16:xlr; >Aux Out 1-6:jack; >AES/EBU Out:aes; >Ultranet:ultra; =AES50 A:aes50; =AES50 B:aes50; =USB card:usba; =Remote:ctl"),
    t(Kind::Consoles, "M32", "Midas M32", Through, All, "<In 1-32:xlr; <Aux In 1-6:jack; <Power:iec; >Out 1-16:xlr; >Aux Out 1-6:jack; >AES/EBU Out:aes; >Ultranet:ultra; =AES50 A:aes50; =AES50 B:aes50; =USB card:usba; =Remote:ctl"),
    t(Kind::Consoles, "X32 Rack", "Behringer X32 Rack", Through, All, "<In 1-16:xlr; <Aux In 1-6:jack; <Power:iec; >Out 1-8:xlr; >Aux Out 1-6:jack; >Ultranet:ultra; =AES50 A:aes50; =AES50 B:aes50; =USB card:usba; =Remote:ctl"),
    t(Kind::Consoles, "Wing", "Behringer Wing", Through, All, "<In 1-8:xlr; <Aux In 1-8:jack; <Power:iec; >Out 1-8:xlr; >Aux Out 1-6:jack; =AES50 A:aes50; =AES50 B:aes50; =AES50 C:aes50; =StageConnect:stgc; =USB:usba; =Remote:ctl"),
    t(Kind::Consoles, "Wing Rack", "Behringer Wing Rack", Through, All, "<In 1-24:xlr; <Power:iec; >Out 1-8:xlr; =AES50 A:aes50; =AES50 B:aes50; =AES50 C:aes50; =StageConnect:stgc; =USB:usba; =Remote:ctl"),
    t(Kind::Consoles, "Si Impact", "Soundcraft Si Impact", Through, All, "<In 1-32:xlr; <Power:iec; >Out 1-16:xlr; >AES Out:aes; =Stagebox (MADI):madicat; =USB:usba; =HiQnet:ctl"),
    // Stageboxes and audio network
    t(Kind::Stageboxes, "Stagebox", "", Through, Line, "<In 1-16:xlr; <Power:schuko; >Out 1-8:xlr; =Line A:aes50; =Line B:aes50"),
    t(Kind::Stageboxes, "Dante stagebox", "", Through, Line, "<In 1-16:xlr; <Power:schuko; >Out 1-8:xlr; =Dante primary:lan; =Dante secondary:lan"),
    t(Kind::Stageboxes, "Multicore stage end", "", Through, All, "<In 1-16:xlr; >Multicore:multi"),
    t(Kind::Stageboxes, "Multicore FOH end", "", Through, All, "<Multicore:multi; >Out 1-16:xlr"),
    t(Kind::Stageboxes, "S16", "Behringer S16", Through, Line, "<In 1-16:xlr; <Power:iec; >Out 1-8:xlr; >ADAT Out 1-2:adat; >Ultranet:ultra; =AES50 A:aes50; =AES50 B:aes50"),
    t(Kind::Stageboxes, "DL32", "Midas DL32", Through, Line, "<In 1-32:xlr; <Power:iec; >Out 1-16:xlr; >AES/EBU Out 1-2:aes; >ADAT Out 1-2:adat; >Ultranet:ultra; =AES50 A:aes50; =AES50 B:aes50"),
    t(Kind::Stageboxes, "AVIO input", "Dante AVIO analog input, 2 channels", Through, All, "<In 1-2:xlr; =Dante:lan"),
    t(Kind::Stageboxes, "AVIO output", "Dante AVIO analog output, 2 channels", Through, All, "[Dante:lan; >Out 1-2:xlr"),
    t(Kind::Stageboxes, "AVIO AES3", "Dante AVIO AES3", Through, Line, "<AES In:aes; >AES Out:aes; =Dante:lan"),
    t(Kind::Stageboxes, "AVIO USB", "Dante AVIO USB", Through, Line, "[USB:usba; =Dante:lan"),
    // Microphones and sources
    t(Kind::Microphones, "Microphone", "", Source, Nothing, ">Out:xlr"),
    t(Kind::Microphones, "Wireless microphone", "", Source, Nothing, ">Radio:rfa"),
    t(Kind::Microphones, "Wireless receiver", "", Through, Paired, "<Radio 1-2:rfa; <Power:schuko; >Out 1-2:xlr"),
    t(Kind::Microphones, "Dante wireless receiver", "", Through, All, "<Radio 1-4:rfa; <Power:iec; =Dante:lan"),
    t(Kind::Microphones, "Instrument", "", Source, Nothing, ">Out:jack"),
    t(Kind::Microphones, "DI box", "", Through, All, "<In:jack; >Out:xlr; >Thru:jack"),
    t(Kind::Microphones, "Mic splitter", "", Through, All, "<In:xlr; >Out 1-2:xlr"),
    // Speakers
    t(Kind::Speakers, "Active speaker", "", Destination, All, "<In:xlr; <Power:schuko; >Link:xlr"),
    t(Kind::Speakers, "Amplifier", "", Through, Paired, "<In 1-2:xlr; <Power:schuko; >Speaker 1-2:spk"),
    t(Kind::Speakers, "Dante amplifier", "", Through, All, "[Dante:lan; <Power:pcon; >Speaker 1-4:spk"),
    t(Kind::Speakers, "Speaker", "", Destination, All, "<In:spk; >Link:spk"),
    t(Kind::Speakers, "In-ear sender", "", Through, All, "<In L:xlr; <In R:xlr; <Power:schuko; >Radio:rfa"),
    t(Kind::Speakers, "In-ear receiver", "", Destination, Nothing, "<Radio:rfa"),
    t(Kind::Speakers, "Headphones", "", Destination, Nothing, "<In:jack"),
    // Lighting
    t(Kind::Lighting, "Lighting console", "", Source, All, "<Timecode:ltc; <MIDI In:midi; <Power:schuko; >DMX 1-4:dmx; =Network:lan"),
    t(Kind::Lighting, "Art-Net / sACN node", "", Through, All, "[Network:lan; <Power:schuko; >DMX 1-4:dmx"),
    t(Kind::Lighting, "DMX splitter", "", Through, All, "<DMX In:dmx; <Power:schuko; >Out 1-6:dmx"),
    t(Kind::Lighting, "Dimmer", "", Destination, All, "<DMX In:dmx; <Power:cee32; >DMX Thru:dmx"),
    t(Kind::Lighting, "Fixtures", "", Destination, All, "<DMX In:dmx; <Power:true1; >DMX Thru:dmx; >Power Thru:true1"),
    t(Kind::Lighting, "grandMA3 light", "MA grandMA3 light", Source, All, "<LTC In:ltc; <MIDI In:midi; <DMX In:dmx; <Audio In:xlr; <GPI:gpi; <Power:true1; >DMX 1-6:dmx; >MIDI Out:midi; >DisplayPort 1-2:dp; =etherCON 1-3:lan"),
    t(Kind::Lighting, "grandMA3 compact", "MA grandMA3 compact", Source, All, "<LTC In:ltc; <MIDI In:midi; <DMX In:dmx; <Audio In:xlr; <GPI:gpi; <Power:true1; >DMX 1-6:dmx; >MIDI Out:midi; >DisplayPort:dp; =etherCON 1-3:lan"),
    t(Kind::Lighting, "ODE Mk3", "ENTTEC ODE Mk3", Through, All, "[Network (PoE):lan; <Power:dc; =DMX 1-2:dmx"),
    // Network
    t(Kind::Network, "Network switch", "", Through, Switch, "[Port 1-4:lan; =Port 5-8:lan; <Power:schuko"),
    t(Kind::Network, "Switch with fibre", "", Through, Switch, "[Port 1-8:lan; =Port 9-16:lan; =Fibre 1-2:lanfib; <Power:iec"),
    t(Kind::Network, "Wi-Fi access point", "", Through, Switch, "[Network:lan; =Wi-Fi:wifi"),
    t(Kind::Network, "Tablet", "", Both, Nothing, "[Wi-Fi:wifi"),
    // Intercom and control
    t(Kind::Comms, "Intercom station", "", Both, All, "<Program In:xlr; <Power:schuko; =Line A:pl; =Line B:pl"),
    t(Kind::Comms, "Beltpack", "", Both, Nothing, "[Line:pl"),
    t(Kind::Comms, "Wireless intercom base", "", Through, Line, "[Line:pl; <Power:schuko; =Radio:rfc"),
    t(Kind::Comms, "Wireless beltpack", "", Both, Nothing, "[Radio:rfc"),
    t(Kind::Comms, "Timecode generator", "", Source, Nothing, ">LTC 1-2:ltc"),
    t(Kind::Comms, "Sync generator", "", Source, Nothing, "<Power:iec; >Reference 1-6:ref; >Word clock:wclk"),
    // Power
    t(Kind::Power, "Mains CEE 63", "", Source, Nothing, ">Out:cee63"),
    t(Kind::Power, "Mains CEE 32", "", Source, Nothing, ">Out:cee32"),
    t(Kind::Power, "Wall socket", "", Source, Nothing, ">Out 1-2:schuko"),
    t(Kind::Power, "Distribution 63 A", "", Through, All, "<In:cee63; >CEE 32 1-2:cee32; >CEE 16 1-2:cee16; >Schuko 1-6:schuko"),
    t(Kind::Power, "Distribution 32 A", "", Through, All, "<In:cee32; >CEE 16 1-2:cee16; >Schuko 1-6:schuko"),
    t(Kind::Power, "UPS", "", Source, All, "<In:schuko; >Out 1-4:iec"),
    t(Kind::Power, "Power strip", "", Through, All, "<In:schuko; >Out 1-6:schuko"),
    t(Kind::Power, "Power supply 12 V", "", Through, All, "<In:schuko; >DC Out:dc"),
];

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_port_in_the_library_can_be_read() {
        for t in templates() {
            let want: usize = t
                .ports
                .split(';')
                .filter(|s| !s.trim().is_empty())
                .map(|s| {
                    let s = s.trim();
                    let (name, plug) = s[1..].split_once(':').expect(s);
                    assert!("<>=[".contains(&s[..1]), "{}: {s}", t.title());
                    assert!(Plug::parse(plug).is_some(), "{}: {s}", t.title());
                    names(name).len()
                })
                .sum();
            let d = t.device();
            assert_eq!(d.ports.len(), want, "{}", t.title());
            let mut seen = std::collections::HashSet::new();
            for p in &d.ports {
                assert!(
                    seen.insert((p.dir, p.name.clone())),
                    "{}: {} twice",
                    t.title(),
                    p.name
                );
            }
            if t.role == Role::Through {
                assert!(
                    !d.internals().is_empty(),
                    "{} lets nothing through",
                    t.title()
                );
            }
        }
    }

    #[test]
    fn both_way_converter_keeps_its_ways_apart() {
        let t = templates()
            .iter()
            .find(|t| t.model.contains("BiDirectional"))
            .unwrap();
        let d = t.device();
        let name = |id| d.port(id).unwrap().name.clone();
        let ways: Vec<_> = d
            .internals()
            .iter()
            .map(|&(a, b)| (name(a), name(b)))
            .collect();
        assert_eq!(
            ways,
            [
                ("SDI In".to_string(), "HDMI Out".to_string()),
                ("HDMI In".into(), "SDI Out".into())
            ]
        );
    }

    #[test]
    fn number_ranges() {
        assert_eq!(names("In 1-3"), ["In 1", "In 2", "In 3"]);
        assert_eq!(names("1-2"), ["1", "2"]);
        assert_eq!(names("RS-422 In"), ["RS-422 In"]);
        assert_eq!(names("Out L-R"), ["Out L-R"]);
    }
}
