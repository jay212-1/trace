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
    Interfaces,
    Consoles,
    Stageboxes,
    Microphones,
    Speakers,
    Lighting,
    Network,
    Comms,
    Power,
    Rack,
}

impl Kind {
    pub const ALL: [Kind; 17] = [
        Kind::Cameras,
        Kind::Mixers,
        Kind::Recorders,
        Kind::Converters,
        Kind::Streaming,
        Kind::Displays,
        Kind::Computers,
        Kind::Interfaces,
        Kind::Consoles,
        Kind::Stageboxes,
        Kind::Microphones,
        Kind::Speakers,
        Kind::Lighting,
        Kind::Network,
        Kind::Comms,
        Kind::Power,
        Kind::Rack,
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
            Kind::Interfaces => "USB interfaces",
            Kind::Consoles => "Audio consoles",
            Kind::Stageboxes => "Stageboxes and audio network",
            Kind::Microphones => "Microphones and sources",
            Kind::Speakers => "Speakers and amplifiers",
            Kind::Lighting => "Lighting",
            Kind::Network => "Network",
            Kind::Comms => "Intercom and control",
            Kind::Power => "Power",
            Kind::Rack => "Rack parts",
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
        let mut d = device(
            self.name,
            self.model,
            self.role,
            self.routing.clone(),
            self.ports,
        );
        (d.units, d.width) = self.size();
        d
    }
    /// Rack units and width in sixths; (0, 0) = not made for a rack.
    pub fn size(&self) -> (u8, u8) {
        let find = |list: &[(&str, u8, u8)]| {
            let hit = list.iter().find(|s| s.0 == self.title())?;
            Some((hit.1, hit.2))
        };
        find(SIZES).unwrap_or((0, 0))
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
    t(Kind::Cameras, "NDI camera", "", Source, Nothing, ">NDI:ndi; >SDI Out:sdi; >HDMI Out:hdmi"),
    t(Kind::Cameras, "Webcam", "", Source, Nothing, ">USB:usbv"),
    // Video mixers
    t(Kind::Mixers, "Video mixer", "", Through, All, "<In 1-8:sdi; <Audio In:xlr; <Reference:ref; <Power:iec; >Program:sdi; >Aux 1-2:sdi; >Multiview:hdmi; =Control:ctl"),
    t(Kind::Mixers, "Video matrix", "", Through, All, "<In 1-16:sdi; <Reference:ref; <Power:iec; >Out 1-16:sdi; =Control:ctl"),
    t(Kind::Mixers, "HDMI matrix", "", Through, All, "<In 1-4:hdmi; >Out 1-4:hdmi; =Control:ctl"),
    t(Kind::Mixers, "NDI production computer", "", Both, All, "[NDI:ndi; <SDI In 1-4:sdi; <USB audio in:usba; <Power:schuko; >Program:sdi; >Multiview:hdmi; >USB audio out:usba"),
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
    t(Kind::Converters, "HDMI to NDI", "", Through, All, "<HDMI In:hdmi; >NDI Out:ndi"),
    t(Kind::Converters, "SDI to NDI", "", Through, All, "<SDI In:sdi; >NDI Out:ndi"),
    t(Kind::Converters, "NDI to HDMI", "", Through, All, "<NDI In:ndi; >HDMI Out:hdmi"),
    t(Kind::Converters, "NDI to SDI", "", Through, All, "<NDI In:ndi; >SDI Out:sdi"),
    t(Kind::Converters, "SDI splitter", "", Through, All, "<SDI In:sdi; >Out 1-4:sdi"),
    t(Kind::Converters, "HDMI splitter", "", Through, All, "<HDMI In:hdmi; >Out 1-2:hdmi"),
    t(Kind::Converters, "Scaler", "", Through, All, "<HDMI In:hdmi; <SDI In:sdi; >HDMI Out:hdmi; >SDI Out:sdi"),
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
    t(Kind::Computers, "Computer", "", Both, Nothing, "<USB video:usbv; <Power:schuko; >HDMI Out:hdmi; =USB audio:usba; =USB 1-2:usb; =Network:lan"),
    t(Kind::Computers, "Presentation laptop", "", Source, Nothing, "<Power:schuko; >HDMI Out:hdmi; >Audio Out:mini; =Network:lan"),
    t(Kind::Computers, "Show computer", "", Source, Nothing, "<Power:schuko; >HDMI Out:hdmi; >MIDI Out:midi; =USB audio:usba; =USB 1-2:usb; =Network:lan"),
    // USB interfaces. The USB line runs both ways: inputs to the computer,
    // the computer to the outputs.
    t(Kind::Interfaces, "Audio interface 2 in 2 out", "", Through, Line, "<In 1-2:xlr; >Out 1-2:jack; =USB:usba"),
    t(Kind::Interfaces, "Audio interface 8 in 8 out", "", Through, Line, "<In 1-8:xlr; <Power:iec; >Out 1-8:jack; =USB:usba"),
    t(Kind::Interfaces, "USB sound card", "", Through, Line, "<Mic:mini; >Out:mini; =USB:usba"),
    t(Kind::Interfaces, "HDMI capture", "", Through, All, "<HDMI In:hdmi; >USB:usbv"),
    t(Kind::Interfaces, "SDI capture", "", Through, All, "<SDI In:sdi; >USB:usbv"),
    t(Kind::Interfaces, "MIDI interface", "", Through, Line, "<MIDI In:midi; >MIDI Out:midi; =USB:usb"),
    t(Kind::Interfaces, "DMX interface", "", Through, Line, "<DMX In:dmx; >DMX Out:dmx; =USB:usb"),
    t(Kind::Interfaces, "USB hub", "", Through, Switch, "[Computer:usb; =USB 1-4:usb"),
    t(Kind::Interfaces, "Scarlett 2i2", "Focusrite Scarlett 2i2 4th Gen", Through, Line, "<In 1-2:xlr; >Out 1-2:jack; =USB:usba"),
    t(Kind::Interfaces, "Scarlett 4i4", "Focusrite Scarlett 4i4 4th Gen", Through, Line, "<In 1-2:xlr; <Line 3-4:jack; <MIDI In:midi; >Out 1-4:jack; >MIDI Out:midi; =USB:usba"),
    t(Kind::Interfaces, "Scarlett 18i20", "Focusrite Scarlett 18i20 4th Gen", Through, Line, "<In 1-8:xlr; <ADAT In 1-2:adat; <S/PDIF In:spdif; <MIDI In:midi; <Power:dc; >Out 1-10:jack; >ADAT Out 1-2:adat; >S/PDIF Out:spdif; >MIDI Out:midi; =USB:usba"),
    t(Kind::Interfaces, "Babyface Pro FS", "RME Babyface Pro FS", Through, Line, "<Mic 1-2:xlr; <Line 3-4:jack; <Optical In:adat; <MIDI In:midi; >Out 1-2:xlr; >Optical Out:adat; >MIDI Out:midi; =USB:usba"),
    t(Kind::Interfaces, "Fireface UCX II", "RME Fireface UCX II", Through, Line, "<Mic 1-2:xlr; <Line 3-8:jack; <AES In:aes; <S/PDIF In:spdif; <ADAT In:adat; <MIDI In:midi; <Power:dc; >Out 1-6:jack; >AES Out:aes; >S/PDIF Out:spdif; >ADAT Out:adat; >MIDI Out:midi; =Word clock:wclk; =USB:usba"),
    t(Kind::Interfaces, "Fireface UFX III", "RME Fireface UFX III", Through, Line, "<Line 1-8:jack; <Mic 9-12:xlr; <AES In:aes; <ADAT In 1-2:adat; <MADI optical In:madi; <MIDI In 1-2:midi; <Power:iec; >Main 1-2:xlr; >Line 3-8:jack; >AES Out:aes; >ADAT Out 1-2:adat; >MADI optical Out:madi; >MIDI Out 1-2:midi; =Word clock:wclk; =USB:usba"),
    t(Kind::Interfaces, "MOTU M4", "MOTU M4", Through, Line, "<In 1-2:xlr; <Line 3-4:jack; <MIDI In:midi; >Out 1-4:jack; >RCA 1-4:rca; >MIDI Out:midi; =USB:usba"),
    t(Kind::Interfaces, "UltraLite mk5", "MOTU UltraLite-mk5", Through, Line, "<In 1-2:xlr; <Line 3-8:jack; <Optical In:adat; <S/PDIF In:spdif; <MIDI In:midi; >Out 1-10:jack; >Optical Out:adat; >S/PDIF Out:spdif; >MIDI Out:midi; =USB:usba"),
    t(Kind::Interfaces, "UMC404HD", "Behringer UMC404HD", Through, Line, "<In 1-4:xlr; <MIDI In:midi; <Power:dc; >Out 1-4:jack; >Main L:xlr; >Main R:xlr; >MIDI Out:midi; =USB:usba"),
    t(Kind::Interfaces, "UMC1820", "Behringer UMC1820", Through, Line, "<In 1-8:xlr; <ADAT In:adat; <S/PDIF In:spdif; <MIDI In:midi; <Power:dc; >Out 1-10:jack; >ADAT Out:adat; >S/PDIF Out:spdif; >MIDI Out:midi; =USB:usba"),
    t(Kind::Interfaces, "Cam Link 4K", "Elgato Cam Link 4K", Through, All, "<HDMI In:hdmi; >USB:usbv"),
    t(Kind::Interfaces, "HD60 X", "Elgato HD60 X", Through, All, "<HDMI In:hdmi; >HDMI Out:hdmi; >USB:usbv"),
    t(Kind::Interfaces, "USB Capture HDMI", "Magewell USB Capture HDMI Gen 2", Through, All, "<HDMI In:hdmi; >USB:usbv"),
    t(Kind::Interfaces, "USB Capture SDI", "Magewell USB Capture SDI Gen 2", Through, All, "<SDI In:sdi; >USB:usbv"),
    t(Kind::Interfaces, "DMX USB Pro", "ENTTEC DMX USB Pro", Through, Line, "<DMX In:dmx; >DMX Out:dmx; =USB:usb"),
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
    // Rack parts
    t(Kind::Rack, "Blank panel 1 U", "", Through, Nothing, ""),
    t(Kind::Rack, "Blank panel 2 U", "", Through, Nothing, ""),
    t(Kind::Rack, "Vent panel 1 U", "", Through, Nothing, ""),
    t(Kind::Rack, "Shelf 1 U", "", Through, Nothing, ""),
    t(Kind::Rack, "Drawer 2 U", "", Through, Nothing, ""),
    t(Kind::Rack, "Drawer 3 U", "", Through, Nothing, ""),
    t(Kind::Rack, "Rack light", "", Through, Nothing, ""),
    t(Kind::Rack, "Rack power strip", "", Through, All, "<In:schuko; >Out 1-8:schuko"),
    t(Kind::Rack, "XLR patch panel", "", Through, Paired, "<Rear 1-16:xlr; >Front 1-16:xlr"),
    t(Kind::Rack, "SDI patch panel", "", Through, Paired, "<Rear 1-16:sdi; >Front 1-16:sdi"),
    t(Kind::Rack, "Network patch panel", "", Through, Paired, "[Rear 1-12:lan; =Front 1-12:lan"),
];

/// Rack units and width in sixths, by title. General devices get a usual size.
#[rustfmt::skip]
static SIZES: &[(&str, u8, u8)] = &[
    ("Video mixer", 2, 6), ("Video matrix", 2, 6), ("HDMI matrix", 1, 6),
    ("Recorder", 1, 6), ("Video player", 1, 6), ("Audio player", 1, 6),
    ("Blackmagic HyperDeck Studio HD Mini", 1, 2),
    ("Blackmagic HyperDeck Studio HD Plus", 1, 3),
    ("Blackmagic HyperDeck Studio HD Pro", 1, 6),
    ("Scaler", 1, 6), ("Stream encoder", 1, 6), ("Internet router", 1, 6), ("LED processor", 2, 6),
    ("Audio interface 8 in 8 out", 1, 6),
    ("Focusrite Scarlett 18i20 4th Gen", 1, 6),
    ("RME Fireface UCX II", 1, 3), ("RME Fireface UFX III", 1, 6),
    ("MOTU UltraLite-mk5", 1, 3), ("Behringer UMC1820", 1, 6),
    ("Behringer X32 Rack", 3, 6), ("Behringer Wing Rack", 4, 6),
    ("Stagebox", 2, 6), ("Dante stagebox", 2, 6), ("Behringer S16", 2, 6), ("Midas DL32", 3, 6),
    ("Wireless receiver", 1, 3), ("Dante wireless receiver", 1, 6), ("Mic splitter", 1, 6),
    ("Amplifier", 2, 6), ("Dante amplifier", 2, 6), ("In-ear sender", 1, 3),
    ("Art-Net / sACN node", 1, 6), ("DMX splitter", 1, 6), ("Dimmer", 3, 6),
    ("Network switch", 1, 6), ("Switch with fibre", 1, 6),
    ("Intercom station", 1, 6), ("Wireless intercom base", 1, 6), ("Sync generator", 1, 6),
    ("Distribution 32 A", 3, 6), ("UPS", 2, 6),
    ("Blank panel 1 U", 1, 6), ("Blank panel 2 U", 2, 6), ("Vent panel 1 U", 1, 6), ("Shelf 1 U", 1, 6),
    ("Drawer 2 U", 2, 6), ("Drawer 3 U", 3, 6), ("Rack light", 1, 6), ("Rack power strip", 1, 6),
    ("XLR patch panel", 1, 6), ("SDI patch panel", 1, 6), ("Network patch panel", 1, 6),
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
            if t.role == Role::Through && !d.ports.is_empty() {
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
    fn sizes_belong_to_devices() {
        for (title, units, width) in SIZES {
            assert!(templates().iter().any(|t| t.title() == *title), "{title}");
            assert!(
                (1..=4).contains(units) && [2, 3, 6].contains(width),
                "{title}"
            );
        }
        for t in templates().iter().filter(|t| t.ports.is_empty()) {
            assert!(t.device().is_part(), "{} is nowhere to be seen", t.title());
        }
    }

    #[test]
    fn usb_interfaces_go_both_ways() {
        let find = |title: &str| {
            let t = templates().iter().find(|t| t.title() == title).unwrap();
            t.device()
        };
        let d = find("Focusrite Scarlett 4i4 4th Gen");
        let id = |n: &str| d.ports.iter().find(|p| p.name == n).unwrap().id;
        let ways = d.internals();
        for (a, b) in [
            ("In 1", "USB"),
            ("USB", "Out 4"),
            ("MIDI In", "USB"),
            ("USB", "MIDI Out"),
        ] {
            assert!(ways.contains(&(id(a), id(b))), "{a} to {b}");
        }
        assert!(!ways.contains(&(id("In 1"), id("Out 1"))));
        // Every USB interface finds a port on the computer.
        for t in templates().iter().filter(|t| t.kind == Kind::Interfaces) {
            let mut p = crate::model::Project::default();
            let (a, _) = p.insert_device(&t.device(), 1, 0.0, 0.0);
            let (pc, _) = p.insert_device(&find("Computer"), 1, 400.0, 0.0);
            let usb = p.devices[0]
                .ports
                .iter()
                .rfind(|q| q.plug.socket() == "USB")
                .unwrap();
            let from = crate::model::End {
                device: a,
                port: usb.id,
            };
            let to = p.free_port_for(from, pc);
            assert!(to.is_some(), "{}", t.title());
            assert!(p.connect(from, to.unwrap()).is_ok(), "{}", t.title());
            let bad = crate::checks::check(&p);
            assert!(!bad.iter().any(|x| x.text.contains("adapter")), "{bad:?}");
        }
    }

    #[test]
    fn number_ranges() {
        assert_eq!(names("In 1-3"), ["In 1", "In 2", "In 3"]);
        assert_eq!(names("1-2"), ["1", "2"]);
        assert_eq!(names("RS-422 In"), ["RS-422 In"]);
        assert_eq!(names("Out L-R"), ["Out L-R"]);
    }
}
