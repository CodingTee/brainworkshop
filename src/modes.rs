use std::collections::BTreeMap;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Modality {
    Position1,
    Position2,
    Position3,
    Position4,
    Color,
    Image,
    Vis1,
    Vis2,
    Vis3,
    Vis4,
    VisVis,
    VisAudio,
    AudioVis,
    Audio,
    Audio2,
    Arithmetic,
}

impl Modality {
    pub const ALL_SCORED: [Modality; 16] = [
        Modality::Position1,
        Modality::Position2,
        Modality::Position3,
        Modality::Position4,
        Modality::Vis1,
        Modality::Vis2,
        Modality::Vis3,
        Modality::Vis4,
        Modality::Color,
        Modality::VisVis,
        Modality::VisAudio,
        Modality::AudioVis,
        Modality::Image,
        Modality::Audio,
        Modality::Audio2,
        Modality::Arithmetic,
    ];

    pub fn key_name(self) -> Option<&'static str> {
        match self {
            Modality::Position1 => Some("KEY_POSITION1"),
            Modality::Position2 => Some("KEY_POSITION2"),
            Modality::Position3 => Some("KEY_POSITION3"),
            Modality::Position4 => Some("KEY_POSITION4"),
            Modality::Color => Some("KEY_COLOR"),
            Modality::Image => Some("KEY_IMAGE"),
            Modality::Vis1 => Some("KEY_VIS1"),
            Modality::Vis2 => Some("KEY_VIS2"),
            Modality::Vis3 => Some("KEY_VIS3"),
            Modality::Vis4 => Some("KEY_VIS4"),
            Modality::VisVis => Some("KEY_VISVIS"),
            Modality::VisAudio => Some("KEY_VISAUDIO"),
            Modality::AudioVis => Some("KEY_AUDIOVIS"),
            Modality::Audio => Some("KEY_AUDIO"),
            Modality::Audio2 => Some("KEY_AUDIO2"),
            Modality::Arithmetic => None,
        }
    }

    pub fn short_label(self, multi: u8) -> &'static str {
        match self {
            Modality::Position1 if multi == 1 => "Pos",
            Modality::Position1 => "Pos1",
            Modality::Position2 => "Pos2",
            Modality::Position3 => "Pos3",
            Modality::Position4 => "Pos4",
            Modality::Color => "Color",
            Modality::Image => "Image",
            Modality::Vis1 => "Vis1",
            Modality::Vis2 => "Vis2",
            Modality::Vis3 => "Vis3",
            Modality::Vis4 => "Vis4",
            Modality::VisVis => "Vis/N-Vis",
            Modality::VisAudio => "Vis/N-Aud",
            Modality::AudioVis => "Aud/N-Vis",
            Modality::Audio => "Audio",
            Modality::Audio2 => "Audio2",
            Modality::Arithmetic => "Arithmetic",
        }
    }

    pub fn display_label(self, multi: u8) -> &'static str {
        match self {
            Modality::Position1 if multi == 1 => "position",
            Modality::Position1 => "position1",
            Modality::Position2 => "position2",
            Modality::Position3 => "position3",
            Modality::Position4 => "position4",
            Modality::Color => "color",
            Modality::Image => "image",
            Modality::Vis1 => "vis1",
            Modality::Vis2 => "vis2",
            Modality::Vis3 => "vis3",
            Modality::Vis4 => "vis4",
            Modality::VisVis => "vis & n-vis",
            Modality::VisAudio => "vis & n-audio",
            Modality::AudioVis => "audio & n-vis",
            Modality::Audio => "audio",
            Modality::Audio2 => "audio2",
            Modality::Arithmetic => "arithmetic",
        }
    }

    pub fn is_position(self) -> bool {
        matches!(
            self,
            Modality::Position1 | Modality::Position2 | Modality::Position3 | Modality::Position4
        )
    }

    pub fn position_index(self) -> Option<usize> {
        match self {
            Modality::Position1 => Some(0),
            Modality::Position2 => Some(1),
            Modality::Position3 => Some(2),
            Modality::Position4 => Some(3),
            _ => None,
        }
    }

    pub fn vis_index(self) -> Option<usize> {
        match self {
            Modality::Vis1 => Some(0),
            Modality::Vis2 => Some(1),
            Modality::Vis3 => Some(2),
            Modality::Vis4 => Some(3),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ModeFlags {
    pub crab: bool,
    pub multi: u8,
    pub selfpaced: bool,
}

#[derive(Debug, Clone)]
pub struct ModeInfo {
    pub id: u32,
    pub short_name: String,
    pub long_name: String,
    pub modalities: Vec<Modality>,
    pub flags: ModeFlags,
}

#[derive(Debug, Clone)]
pub struct ModeRegistry {
    pub modes: BTreeMap<u32, ModeInfo>,
}

impl ModeRegistry {
    pub fn build() -> Self {
        use Modality::*;

        let base_defs: &[(u32, &str, &str, &[Modality])] = &[
            (2, "D", "Dual", &[Position1, Audio]),
            (3, "PCA", "Position, Color, Sound", &[Position1, Color, Audio]),
            (4, "DC", "Dual Combination", &[VisVis, VisAudio, AudioVis, Audio]),
            (5, "TC", "Tri Combination", &[Position1, VisVis, VisAudio, AudioVis, Audio]),
            (6, "QC", "Quad Combination", &[Position1, VisVis, VisAudio, Color, AudioVis, Audio]),
            (7, "A", "Arithmetic", &[Arithmetic]),
            (8, "DA", "Dual Arithmetic", &[Position1, Arithmetic]),
            (9, "TA", "Triple Arithmetic", &[Position1, Arithmetic, Color]),
            (10, "Po", "Position", &[Position1]),
            (11, "Au", "Sound", &[Audio]),
            (12, "TCC", "Tri Combination (Color)", &[VisVis, VisAudio, Color, AudioVis, Audio]),
            (20, "PC", "Position, Color", &[Position1, Color]),
            (21, "PI", "Position, Image", &[Position1, Image]),
            (22, "CA", "Color, Sound", &[Color, Audio]),
            (23, "IA", "Image, Sound", &[Image, Audio]),
            (24, "CI", "Color, Image", &[Color, Image]),
            (25, "PCI", "Position, Color, Image", &[Position1, Color, Image]),
            (26, "PIA", "Position, Image, Sound", &[Position1, Image, Audio]),
            (27, "CIA", "Color, Image, Sound", &[Color, Image, Audio]),
            (28, "Q", "Quad", &[Position1, Color, Image, Audio]),
            (100, "AA", "Sound, Sound2", &[Audio, Audio2]),
            (101, "PAA", "Position, Sound, Sound2", &[Position1, Audio, Audio2]),
            (102, "CAA", "Color, Sound, Sound2", &[Color, Audio, Audio2]),
            (103, "IAA", "Image, Sound, Sound2", &[Image, Audio, Audio2]),
            (104, "PCAA", "Position, Color, Sound, Sound2", &[Position1, Color, Audio, Audio2]),
            (105, "PIAA", "Position, Image, Sound, Sound2", &[Position1, Image, Audio, Audio2]),
            (106, "CIAA", "Color, Image, Sound, Sound2", &[Color, Image, Audio, Audio2]),
            (107, "P", "Pentuple", &[Position1, Color, Image, Audio, Audio2]),
        ];

        let mut modes: BTreeMap<u32, ModeInfo> = BTreeMap::new();

        // 1. Base + Crab (28 * 2 = 56)
        for &(id, short, long, mods) in base_defs {
            modes.insert(
                id,
                ModeInfo {
                    id,
                    short_name: short.to_string(),
                    long_name: long.to_string(),
                    modalities: mods.to_vec(),
                    flags: ModeFlags {
                        crab: false,
                        multi: 1,
                        selfpaced: false,
                    },
                },
            );
            let crab_id = id | 128;
            modes.insert(
                crab_id,
                ModeInfo {
                    id: crab_id,
                    short_name: format!("C{}", short),
                    long_name: format!("Crab {}", long),
                    modalities: mods.to_vec(),
                    flags: ModeFlags {
                        crab: true,
                        multi: 1,
                        selfpaced: false,
                    },
                },
            );
        }

        // 2. Multi-stimulus (2x, 3x, 4x)
        let current_ids: Vec<u32> = modes.keys().copied().collect();
        let multi_defs: &[(u8, &str)] = &[
            (2, "Double-stim"),
            (3, "Triple-stim"),
            (4, "Quadruple-stim"),
        ];
        for m in current_ids {
            let src = modes[&m].clone();
            let has_color = src.modalities.contains(&Color);
            let has_image = src.modalities.contains(&Image);
            let has_pos1 = src.modalities.contains(&Position1);
            let has_comb_or_arith =
                src.modalities.contains(&VisVis) || src.modalities.contains(&Arithmetic);
            if (has_color && has_image) || !has_pos1 || has_comb_or_arith {
                continue;
            }
            for &(n, prefix) in multi_defs {
                let nm = m | (256 * (n as u32 - 1));
                let mut new_mods = src.modalities.clone();
                let pos_extras = [Position2, Position3, Position4];
                for i in 2..=n {
                    new_mods.insert((i - 1) as usize, pos_extras[(i - 2) as usize]);
                }
                if has_color || has_image {
                    let vis_list = [Vis1, Vis2, Vis3, Vis4];
                    for i in 1..=n {
                        new_mods.insert((n + i - 1) as usize, vis_list[(i - 1) as usize]);
                    }
                }
                new_mods.retain(|x| *x != Color && *x != Image);

                let mut flags = src.flags;
                flags.multi = n;
                modes.insert(
                    nm,
                    ModeInfo {
                        id: nm,
                        short_name: format!("{}x{}", n, src.short_name),
                        long_name: format!("{} {}", prefix, src.long_name),
                        modalities: new_mods,
                        flags,
                    },
                );
            }
        }

        // 3. Self-paced (| 1024)
        let current_ids: Vec<u32> = modes.keys().copied().collect();
        for m in current_ids {
            let src = modes[&m].clone();
            let nm = m | 1024;
            let mut flags = src.flags;
            flags.selfpaced = true;
            modes.insert(
                nm,
                ModeInfo {
                    id: nm,
                    short_name: format!("SP-{}", src.short_name),
                    long_name: format!("Self-paced {}", src.long_name),
                    modalities: src.modalities,
                    flags,
                },
            );
        }

        Self { modes }
    }

    pub fn get(&self, id: u32) -> &ModeInfo {
        self.modes.get(&id).unwrap_or_else(|| &self.modes[&2])
    }

    pub fn contains(&self, id: u32) -> bool {
        self.modes.contains_key(&id)
    }

    pub fn short_name_with_back(&self, id: u32, back: u32) -> String {
        format!("{}{}B", self.get(id).short_name, back)
    }

    pub fn ordered_ids(&self) -> Vec<u32> {
        self.modes.keys().copied().collect()
    }

    /// Resolve UI toggles back into an exact Brain Workshop mode ID (supports all 220 modes).
    pub fn resolve_mode_id(&self, sel: &ModeSelection) -> Option<u32> {
        let mut wanted: Vec<Modality> = Vec::new();
        if sel.position {
            wanted.push(Modality::Position1);
        }
        if sel.color {
            wanted.push(Modality::Color);
        }
        if sel.image {
            wanted.push(Modality::Image);
        }
        if sel.audio {
            wanted.push(Modality::Audio);
        }
        if sel.audio2 {
            wanted.push(Modality::Audio2);
        }
        if sel.arithmetic {
            wanted.push(Modality::Arithmetic);
        }
        if sel.combination {
            wanted.push(Modality::VisVis);
            wanted.push(Modality::VisAudio);
            wanted.push(Modality::AudioVis);
        }

        let mut base_match: Option<u32> = None;
        for (&id, info) in &self.modes {
            if id >= 128 {
                continue;
            }
            if info.modalities.len() == wanted.len()
                && wanted.iter().all(|m| info.modalities.contains(m))
            {
                if base_match.is_some() {
                    return None;
                }
                base_match = Some(id);
            }
        }

        let base_id = base_match?;
        let mut flags_bits: u32 = 256 * (sel.multi.saturating_sub(1) as u32);
        if sel.crab {
            flags_bits |= 128;
        }
        if sel.selfpaced {
            flags_bits |= 1024;
        }
        let candidate = base_id | flags_bits;
        if self.modes.contains_key(&candidate) {
            Some(candidate)
        } else {
            None
        }
    }

    /// Decompose any of the 220 valid mode IDs into a `ModeSelection`.
    pub fn decompose_mode_id(&self, mode_id: u32) -> ModeSelection {
        let info = self.get(mode_id);
        let base_id = mode_id & !(128 | 768 | 1024);
        let base_info = self.get(base_id);
        let mods = &base_info.modalities;
        ModeSelection {
            position: mods.contains(&Modality::Position1),
            color: mods.contains(&Modality::Color),
            image: mods.contains(&Modality::Image),
            audio: mods.contains(&Modality::Audio),
            audio2: mods.contains(&Modality::Audio2),
            arithmetic: mods.contains(&Modality::Arithmetic),
            combination: mods.contains(&Modality::VisVis),
            crab: info.flags.crab,
            selfpaced: info.flags.selfpaced,
            multi: info.flags.multi,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ModeSelection {
    pub position: bool,
    pub color: bool,
    pub image: bool,
    pub audio: bool,
    pub audio2: bool,
    pub arithmetic: bool,
    pub combination: bool,
    pub crab: bool,
    pub selfpaced: bool,
    pub multi: u8,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ClassicPreset {
    Dual,
    Triple,
    Quad,
    DualAudio,
    Arithmetic,
}

impl ClassicPreset {
    pub const ALL: [ClassicPreset; 5] = [
        ClassicPreset::Dual,
        ClassicPreset::Triple,
        ClassicPreset::Quad,
        ClassicPreset::DualAudio,
        ClassicPreset::Arithmetic,
    ];

    pub fn title(self) -> &'static str {
        match self {
            ClassicPreset::Dual => "Dual",
            ClassicPreset::Triple => "Triple",
            ClassicPreset::Quad => "Quad",
            ClassicPreset::DualAudio => "Dual Audio",
            ClassicPreset::Arithmetic => "Arithmetic",
        }
    }

    pub fn subtitle(self) -> &'static str {
        match self {
            ClassicPreset::Dual => "Pos + Audio",
            ClassicPreset::Triple => "Pos + Col + Aud",
            ClassicPreset::Quad => "Pos+Col+Img+Aud",
            ClassicPreset::DualAudio => "Audio 1 + 2",
            ClassicPreset::Arithmetic => "Mental Math",
        }
    }
}

impl ModeSelection {
    pub fn matching_preset(&self) -> Option<ClassicPreset> {
        if self.crab || self.combination || self.multi != 1 {
            return None;
        }
        match (
            self.position,
            self.color,
            self.image,
            self.audio,
            self.audio2,
            self.arithmetic,
        ) {
            (true, false, false, true, false, false) => Some(ClassicPreset::Dual),
            (true, true, false, true, false, false) => Some(ClassicPreset::Triple),
            (true, true, true, true, false, false) => Some(ClassicPreset::Quad),
            (false, false, false, true, true, false) => Some(ClassicPreset::DualAudio),
            (false, false, false, false, false, true) => Some(ClassicPreset::Arithmetic),
            _ => None,
        }
    }

    pub fn apply_preset(&mut self, preset: ClassicPreset) {
        self.crab = false;
        self.combination = false;
        self.multi = 1;
        self.position = false;
        self.color = false;
        self.image = false;
        self.audio = false;
        self.audio2 = false;
        self.arithmetic = false;
        match preset {
            ClassicPreset::Dual => {
                self.position = true;
                self.audio = true;
            }
            ClassicPreset::Triple => {
                self.position = true;
                self.color = true;
                self.audio = true;
            }
            ClassicPreset::Quad => {
                self.position = true;
                self.color = true;
                self.image = true;
                self.audio = true;
            }
            ClassicPreset::DualAudio => {
                self.audio = true;
                self.audio2 = true;
            }
            ClassicPreset::Arithmetic => {
                self.arithmetic = true;
            }
        }
    }

    pub fn toggle_modality(&mut self, which: &str) {
        match which {
            "position" => {
                self.position = !self.position;
                if !self.position {
                    self.multi = 1;
                }
            }
            "color" => {
                self.color = !self.color;
                if self.color && self.image {
                    self.multi = 1;
                }
            }
            "image" => {
                self.image = !self.image;
                if self.image {
                    self.arithmetic = false;
                    self.combination = false;
                    if self.color {
                        self.multi = 1;
                    }
                }
            }
            "audio" => {
                self.audio = !self.audio;
                if self.audio {
                    self.arithmetic = false;
                } else {
                    self.audio2 = false;
                    self.combination = false;
                }
            }
            "audio2" => {
                self.audio2 = !self.audio2;
                if self.audio2 {
                    self.audio = true;
                    self.arithmetic = false;
                    self.combination = false;
                }
            }
            "arithmetic" => {
                self.arithmetic = !self.arithmetic;
                if self.arithmetic {
                    self.image = false;
                    self.audio = false;
                    self.audio2 = false;
                    self.combination = false;
                    self.multi = 1;
                }
            }
            "combination" => {
                self.combination = !self.combination;
                if self.combination {
                    self.arithmetic = false;
                    self.image = false;
                    self.audio2 = false;
                    self.audio = true;
                    self.multi = 1;
                }
            }
            "crab" => {
                self.crab = !self.crab;
            }
            "selfpaced" => {
                self.selfpaced = !self.selfpaced;
            }
            _ => {}
        }
    }

    pub fn set_multi(&mut self, n: u8) {
        let clamped = n.clamp(1, 4);
        self.multi = clamped;
        if clamped > 1 {
            self.position = true;
            self.combination = false;
            self.arithmetic = false;
            if self.color && self.image {
                self.image = false;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn all_220_modes_roundtrip_exactly() {
        let reg = ModeRegistry::build();
        assert_eq!(reg.modes.len(), 220, "Must have exactly 220 Brain Workshop modes");
        for &id in reg.modes.keys() {
            let sel = reg.decompose_mode_id(id);
            let got = reg.resolve_mode_id(&sel);
            assert_eq!(got, Some(id), "Roundtrip mismatch for mode {}", id);
        }
    }
}
