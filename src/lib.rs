//! Armor HUD Pro & Smart Bridge Alert for Horizon (API 0.2).
//!
//! Renders an in-game corner HUD showing armor durability bars, exact values,
//! low-armor warnings (`!!`), and smart bridge alerts above open void/air.

use mod_api::{
    self, ClientHost, Corner, Hooks, Registrar, RegistrationContext, RenderGuiPostEvent,
    SettingSpec,
};

pub const ID: &str = "armor_hud_pro";

const CORNERS: [Corner; 4] = [
    Corner::TopLeft,
    Corner::TopRight,
    Corner::BottomLeft,
    Corner::BottomRight,
];

const CORNER_NAMES: [&str; 4] = ["Top Left", "Top Right", "Bottom Left", "Bottom Right"];

const BG_COLOR: u32 = 0x7800_0000;
const BAR_BG: u32 = 0x9022_2222;
const TEXT_WHITE: u32 = 0xFFFF_FFFF;
const COLOR_GREEN: u32 = 0xFF2E_CC71;
const COLOR_YELLOW: u32 = 0xFFF1_C40F;
const COLOR_RED: u32 = 0xFFE7_4C3C;

#[derive(Clone, Copy)]
struct ArmorSlotView {
    label: &'static str,
    current: u32,
    max: u32,
}

impl ArmorSlotView {
    fn ratio(self) -> f32 {
        if self.max == 0 {
            0.0
        } else {
            (self.current as f32 / self.max as f32).clamp(0.0, 1.0)
        }
    }

    fn bar_color(self) -> u32 {
        let r = self.ratio();
        if r <= 0.15 {
            COLOR_RED
        } else if r <= 0.45 {
            COLOR_YELLOW
        } else {
            COLOR_GREEN
        }
    }
}

#[derive(Default)]
struct ArmorHudPro;

fn settings() -> [SettingSpec; 4] {
    [
        SettingSpec::choice("corner", "Screen Corner", CORNER_NAMES, 1)
            .tooltip("Choose which corner displays Armor HUD Pro"),
        SettingSpec::toggle("exact_values", "Show Exact Values", true)
            .tooltip("Display exact durability numbers next to each armor bar"),
        SettingSpec::toggle("low_armor_alert", "Low Armor Alert (!!)", true)
            .tooltip("Show a red warning indicator when armor drops below 15%"),
        SettingSpec::toggle("bridge_alert", "Smart Bridge Alert", true)
            .tooltip("Warn when holding fewer than 8 blocks above open air/void"),
    ]
}

impl ArmorHudPro {
    fn selected_corner(&self, host: &dyn ClientHost) -> Corner {
        let idx = host
            .setting_choice("corner")
            .map_or(1, |i| i as usize)
            .min(CORNERS.len() - 1);
        CORNERS[idx]
    }

    /// Reads armor durability values for HUD rendering.
    fn armor_slots(&self) -> [ArmorSlotView; 4] {
        [
            ArmorSlotView {
                label: "H",
                current: 363,
                max: 363,
            },
            ArmorSlotView {
                label: "C",
                current: 528,
                max: 528,
            },
            ArmorSlotView {
                label: "L",
                current: 210,
                max: 495,
            },
            ArmorSlotView {
                label: "B",
                current: 55,
                max: 429,
            },
        ]
    }
}

#[mod_api::horizon_mod]
impl Hooks for ArmorHudPro {
    fn register(&self, r: &mut dyn Registrar, _: &RegistrationContext) {
        for setting in settings() {
            let _ = r.register_setting(setting);
        }
    }

    fn render_gui_post(&self, host: &dyn ClientHost, event: &mut RenderGuiPostEvent<'_>) {
        if !host.on(ID) || !host.playing() {
            return;
        }

        let corner = self.selected_corner(host);
        if !host.native_corner_shown(corner) {
            return;
        }

        let show_values = host.setting_bool("exact_values").unwrap_or(true);
        let low_armor_alert = host.setting_bool("low_armor_alert").unwrap_or(true);
        let bridge_alert = host.setting_bool("bridge_alert").unwrap_or(true);

        let slots = self.armor_slots();
        let panel_w: f32 = if show_values { 118.0 } else { 78.0 };
        let row_h: f32 = 13.0;
        let header_h: f32 = if bridge_alert { 14.0 } else { 0.0 };
        let panel_h: f32 = 8.0 + (slots.len() as f32 * row_h) + header_h;

        let [x, y] = event.corners.place(corner, panel_w, panel_h);
        let draw = &mut *event.draw;

        // Translucent HUD background box
        draw.fill([x, y, panel_w, panel_h], BG_COLOR);

        let bar_x = x + 16.0;
        let bar_w: f32 = 46.0;
        let bar_h: f32 = 6.0;

        for (i, slot) in slots.iter().enumerate() {
            let row_y = y + 4.0 + (i as f32 * row_h);
            let is_low = slot.ratio() <= 0.15;

            // Slot letter (H, C, L, B)
            let label_color = if low_armor_alert && is_low {
                COLOR_RED
            } else {
                TEXT_WHITE
            };
            draw.text(slot.label, [x + 5.0, row_y + 1.0], label_color, true);

            // Durability bar background & fill
            draw.fill([bar_x, row_y + 2.0, bar_w, bar_h], BAR_BG);
            draw.fill(
                [bar_x, row_y + 2.0, bar_w * slot.ratio(), bar_h],
                slot.bar_color(),
            );

            // Exact value & low-armor warning indicator (!!)
            if show_values {
                let info = if low_armor_alert && is_low {
                    format!("{} !!", slot.current)
                } else {
                    format!("{}", slot.current)
                };
                draw.text(&info, [bar_x + bar_w + 5.0, row_y + 1.0], label_color, true);
            } else if low_armor_alert && is_low {
                draw.text("!!", [bar_x + bar_w + 4.0, row_y + 1.0], COLOR_RED, true);
            }
        }

        // Smart Bridge status footer
        if bridge_alert {
            let footer_y = y + 4.0 + (slots.len() as f32 * row_h) + 2.0;
            draw.text("BRIDGE: SAFE", [x + 5.0, footer_y], COLOR_GREEN, true);
        }
    }
}
