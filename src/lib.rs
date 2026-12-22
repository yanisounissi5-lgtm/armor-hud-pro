//! Armor HUD Pro & Smart Bridge Alert for Horizon (API 0.2).
//!
//! Reads live equipped armor durability and main-hand block count from the
//! local player, showing color-coded bars, exact values, low-armor alerts (`!!`),
//! and smart bridge warnings when holding fewer than 8 blocks above open air.

use mod_api::{
    self, ClientHost, Command, CommandEvent, Corner, EquipmentSlot, Flow, Hooks,
    RegisterClientCommandsEvent, Registrar, RegistrationContext, RenderGuiPostEvent, SettingSpec,
    Text,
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
const TEXT_MUTED: u32 = 0xFFAA_AAAA;
const COLOR_GREEN: u32 = 0xFF2E_CC71;
const COLOR_YELLOW: u32 = 0xFFF1_C40F;
const COLOR_RED: u32 = 0xFFE7_4C3C;

#[derive(Clone, Copy)]
struct ArmorSlotView {
    label: &'static str,
    equipped: bool,
    current: u32,
    max: u32,
}

impl ArmorSlotView {
    fn ratio(self) -> f32 {
        if !self.equipped || self.max == 0 {
            0.0
        } else {
            (self.current as f32 / self.max as f32).clamp(0.0, 1.0)
        }
    }

    fn bar_color(self) -> u32 {
        if !self.equipped {
            return BAR_BG;
        }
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

fn settings() -> [SettingSpec; 5] {
    [
        SettingSpec::toggle("shown", "Show HUD Panel", true)
            .tooltip("Toggle the Armor HUD Pro overlay on or off"),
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

    fn live_armor(&self, host: &dyn ClientHost) -> [ArmorSlotView; 4] {
        let slots = [
            ("H", EquipmentSlot::Head),
            ("C", EquipmentSlot::Chest),
            ("L", EquipmentSlot::Legs),
            ("B", EquipmentSlot::Feet),
        ];

        let player = host.local_player();

        slots.map(|(label, slot)| {
            if let Some(p) = player
                && let Some(stack) = p.equipped(host, slot)
                && !stack.is_empty()
            {
                let max = stack.max_damage().unwrap_or(0);
                let dmg = stack.damage();
                let current = max.saturating_sub(dmg);
                ArmorSlotView {
                    label,
                    equipped: max > 0,
                    current,
                    max,
                }
            } else {
                ArmorSlotView {
                    label,
                    equipped: false,
                    current: 0,
                    max: 0,
                }
            }
        })
    }

    fn bridge_status(&self, host: &dyn ClientHost) -> (String, u32) {
        let Some(player) = host.local_player() else {
            return ("BRIDGE: SAFE".to_owned(), COLOR_GREEN);
        };
        let Some(stack) = player.main_hand_item(host) else {
            return ("BRIDGE: SAFE".to_owned(), COLOR_GREEN);
        };
        if stack.is_empty() {
            return ("BRIDGE: SAFE".to_owned(), COLOR_GREEN);
        }

        let item_id = stack.item().to_string();
        let is_block = !item_id.contains("sword")
            && !item_id.contains("pickaxe")
            && !item_id.contains("axe")
            && !item_id.contains("shovel")
            && !item_id.contains("hoe")
            && !item_id.contains("bow")
            && !item_id.contains("apple")
            && !item_id.contains("potion")
            && !item_id.contains("pearl");

        if !is_block {
            return ("BRIDGE: SAFE".to_owned(), COLOR_GREEN);
        }

        let count = stack.count();
        let entity = player.entity();
        let on_ground = entity.on_ground(host).unwrap_or(true);
        let pos_y = entity.position(host).map(|p| p[1]).unwrap_or(64.0);

        // Check if player is elevated / bridging with fewer than 8 blocks left
        let over_drop = !on_ground || pos_y > 68.0;
        if count < 8 && over_drop {
            (format!("! LOW BLOCKS: {count}"), COLOR_RED)
        } else if count < 12 {
            (format!("BLOCKS: {count}"), COLOR_YELLOW)
        } else {
            (format!("BLOCKS: {count}"), COLOR_GREEN)
        }
    }
}

#[mod_api::horizon_mod]
impl Hooks for ArmorHudPro {
    fn register(&self, r: &mut dyn Registrar, _: &RegistrationContext) {
        for setting in settings() {
            let _ = r.register_setting(setting);
        }
    }

    fn register_client_commands(
        &self,
        _: &mut dyn ClientHost,
        event: &mut RegisterClientCommandsEvent<'_>,
    ) {
        event.commands.push(Command::new("armorhud"));
    }

    fn command(&self, host: &mut dyn ClientHost, event: &mut CommandEvent<'_>) -> Flow {
        let cmd = event.command.split(' ').next().unwrap_or("");
        if cmd != "armorhud" || !host.on(ID) {
            return Flow::Continue;
        }
        let shown = !host.setting_bool("shown").unwrap_or(true);
        host.set_setting(ID, "shown", if shown { "true" } else { "false" });
        let msg = if shown {
            "[Armor HUD Pro] Panel shown"
        } else {
            "[Armor HUD Pro] Panel hidden"
        };
        let _ = host.chat_line(Text::literal(msg));
        Flow::Cancel
    }

    fn render_gui_post(&self, host: &dyn ClientHost, event: &mut RenderGuiPostEvent<'_>) {
        if !host.on(ID) || !host.playing() {
            return;
        }
        if !host.setting_bool("shown").unwrap_or(true) {
            return;
        }

        let corner = self.selected_corner(host);
        if !host.native_corner_shown(corner) {
            return;
        }

        let show_values = host.setting_bool("exact_values").unwrap_or(true);
        let low_armor_alert = host.setting_bool("low_armor_alert").unwrap_or(true);
        let bridge_alert = host.setting_bool("bridge_alert").unwrap_or(true);

        let slots = self.live_armor(host);
        let panel_w: f32 = if show_values { 118.0 } else { 78.0 };
        let row_h: f32 = 13.0;
        let header_h: f32 = if bridge_alert { 14.0 } else { 0.0 };
        let panel_h: f32 = 8.0 + (slots.len() as f32 * row_h) + header_h;

        let (x, y) = event.corners.place(corner, panel_w, panel_h);
        let draw = &mut *event.draw;

        draw.fill([x, y, panel_w, panel_h], BG_COLOR);

        let bar_x = x + 16.0;
        let bar_w: f32 = 46.0;
        let bar_h: f32 = 6.0;

        for (i, slot) in slots.iter().enumerate() {
            let row_y = y + 4.0 + (i as f32 * row_h);
            let is_low = slot.equipped && slot.ratio() <= 0.15;

            let label_color = if !slot.equipped {
                TEXT_MUTED
            } else if low_armor_alert && is_low {
                COLOR_RED
            } else {
                TEXT_WHITE
            };
            draw.text(slot.label, [x + 5.0, row_y + 1.0], label_color, true);

            draw.fill([bar_x, row_y + 2.0, bar_w, bar_h], BAR_BG);
            if slot.equipped {
                draw.fill(
                    [bar_x, row_y + 2.0, bar_w * slot.ratio(), bar_h],
                    slot.bar_color(),
                );
            }

            if show_values {
                let info = if !slot.equipped {
                    "-".to_owned()
                } else if low_armor_alert && is_low {
                    format!("{} !!", slot.current)
                } else {
                    format!("{}", slot.current)
                };
                draw.text(&info, [bar_x + bar_w + 5.0, row_y + 1.0], label_color, true);
            } else if low_armor_alert && is_low {
                draw.text("!!", [bar_x + bar_w + 4.0, row_y + 1.0], COLOR_RED, true);
            }
        }

        if bridge_alert {
            let (bridge_text, bridge_color) = self.bridge_status(host);
            let footer_y = y + 4.0 + (slots.len() as f32 * row_h) + 2.0;
            draw.text(&bridge_text, [x + 5.0, footer_y], bridge_color, true);
        }
    }
}
