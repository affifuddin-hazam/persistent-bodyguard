//! The title's own script functions ("natives"), called in its process: each
//! by its 64-bit hash and where its handler is in `game_scarlett_master.exe`
//! 1.0.2.1. The hash is read out of the handler's code before the first call,
//! so a handler that is not the one meant is never called.
//!
//! The hashes, the call's layout and what the natives do are from gta6master
//! (MIT License, Copyright (c) 2026 gta6master contributors).

use std::sync::OnceLock;

/// A native: its hash, and its handler's offset in the image.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Native(pub(super) u64, pub(super) usize);

macro_rules! natives {
    ($($name:ident = $hash:literal, $at:literal;)*) => {
        $(pub(super) const $name: Native = Native($hash, $at);)*
        pub(super) const ALL: &[(&str, Native)] = &[$((stringify!($name), $name)),*];
    };
}

natives! {
    GET_PLAYER_PED = 0x2DFE46C8D8A0DAA1, 0x45013E0;
    DOES_ENTITY_EXIST = 0xD1F0E9882BD42914, 0x3C07510;
    GET_VEHICLE_PED_IS_IN = 0xE5D157829F6B52FE, 0x4BF5050;
    // Spawn options and police versions (Kerosene 0.9.2's, checked in game there).
    SET_PED_INTO_VEHICLE = 0x61E3F9C208A4F29D, 0x4BF8EA0;
    SET_ENTITY_AS_MISSION_ENTITY = 0xF7D1A79123E63D77, 0x3C12F00;
    // Peds (Kerosene 0.9.2's NPC Inspector and Bodyguards; the task arguments are its neutral ones).
    IS_MODEL_A_PED = 0x292E82253C0F6216, 0x44604E0;
    DELETE_PED = 0x066C9A3A33F10EBF, 0x4BC9280;
    TASK_FLEE_PED = 0x9202831602BAE8A5, 0x44C5260;
    TASK_COMBAT_PED = 0xF8453B7B0E991B7B, 0x44C4990;
    CLEAR_PED_TASKS = 0xE9500D321E10C3ED, 0x44BD630;
    SET_BLOCKING_OF_NON_TEMPORARY_EVENTS = 0x9268240B607556B2, 0x4BD5CB0;
    SET_PED_KEEP_TASK = 0xF043FD1068E2C789, 0x4BD95E0;
    GIVE_WEAPON_COLLECTION_TO_PED = 0x338DA2FB7665FB50, 0x4A87EA0;
    GET_PED_GROUP_INDEX = 0x4B18598A0E9D1ECC, 0x4BCC890;
    SET_PED_AS_GROUP_MEMBER = 0x9A24CE4A60CB7F01, 0x4BD7B80;
    REMOVE_PED_FROM_GROUP = 0x04EB943D128BFF80, 0x4BD43F0;
    SET_PED_RELATIONSHIP_GROUP_HASH = 0x7D62226D37F58B53, 0x4BDA5D0;
    GET_PED_RELATIONSHIP_GROUP_HASH = 0x9D26A0FB82422FB7, 0x4BCD6A0;
    SET_PED_COMBAT_ABILITY = 0xC94D0257389DD3F2, 0x3CD79C0;
    SET_PED_COMBAT_ATTRIBUTES = 0xF86A1FE660886B8C, 0x3CD7A40;
    SET_PED_ACCURACY = 0xE2B62149851047A3, 0x4BD78E0;
    SET_PED_CAN_TELEPORT_TO_GROUP_LEADER = 0x4C0DB9B8D1D0BDBF, 0x4BD8430;
    SET_ENTITY_CAN_BE_DAMAGED_BY_RELATIONSHIP_GROUP = 0x79B61FEAF10E504E, 0x3C132B0;
    // Bodyguard watchdog (Kerosene 0.9.2's bodyguards.cpp; handlers from the 1.0.2.1 native table).
    CREATE_GROUP = 0xF011E5C26FC8F141, 0x4BC8C20;
    IS_ENTITY_A_MISSION_ENTITY = 0xB24B442EEC7E6F09, 0x3C0D820;
    DISABLE_CONTROL_ACTION = 0xF863094301664992, 0x4BC94F0;
    // Guard godmode (2026-12-16; GhostMenu's God mode uses this one in game).
    SET_ENTITY_INVINCIBLE = 0x3BD903475A3C78C9, 0x3C14370;
    // Why the game greys out GREET/TAUNT on a guard (2026-12-16 probe; VISE's 1.0.2.1 tables). Optional: the mod
    // starts without them (mods.rs OPTIONAL).
    GET_ENTITY_INTERACTION_ENABLED = 0x84E5854E21FEB0E7, 0x3C0A180;
    GET_ENTITY_INTERACTION_ACTIVE = 0xBA0B3E22173F9FD0, 0x3C0A120;
    SET_ENTITY_INTERACTION_ENABLED = 0x7B6D151AC33AA2EA, 0x3C13DF0;
    BLOCK_ENTITY_INTERACTION = 0x6B50ABCAE5A23505, 0x4BC6DC0;
    PREVENT_ENTITY_INTERACTION = 0xFB52909D66F4178B, 0x3C0FDC0;
    SHOULD_PED_DEFER_INTERACTION = 0x62F1DE37E51C3AF3, 0x4BDBF40;
    // Speech spy (2026-12-16; VISE ambient-speech notes, 1.0.2.1): what the player is saying. Optional.
    // Game interactions (2026-12-17 test: our own lines in the aim menu; VISE's 1.0.2.1 table and prompt_helpers).
    REGISTER_STANDALONE_INTERACTION = 0x80354D9FD1E3C19F, 0x45050E0;
    UNREGISTER_STANDALONE_INTERACTION = 0x00F6E2618E1D85F7, 0x450A950;
    GRANT_INTERACTION = 0x1E2183CFA8476A5B, 0x4502530;
    GET_HAS_INTERACTION_BEEN_COMPLETED = 0xBBCAC00C33D6CC3C, 0x44FF740;
    // The game's own aim-menu lines (2026-12-17 spy on a bartender's TIP: group on the ped, options, text, include).
    REGISTER_INTERACTION_GROUP = 0x4C941FA2C85614FE, 0x4504DD0;
    ADD_INTERACTION_OPTION = 0xA484B343073ABC02, 0x44FBFC0;
    INCLUDE_INTERACTION_GROUP = 0xD3A9B7AF2AB611C6, 0x45028E0;
    UNREGISTER_INTERACTION_GROUP = 0xD00BBC05BA38C563, 0x450A780;
    IS_INTERACTION_GROUP_VALID = 0x930F936E10AE013E, 0x4502EE0;
    // Telling a bartender (a script's own lines) from a street person (2026-12-17 diagnostic).
    GET_ENTITY_POPULATION_TYPE = 0x492847A4521D779D, 0x3C0A5A0;
    GET_LINKED_INTERACTION_HASH_OF_ENTITY = 0x3BFBC0CDD9318DB2, 0x3C0B790;
    GET_PLAYER_GROUP_OPTION_FROM_INDEX = 0xCA41C9B9C49CCCF3, 0x4500F70;
    GET_PED_INTERACTION_PERSONALITY = 0x4507736D2852C381, 0x4BCCD30;
    GET_PLAYING_SPEECH_CONTEXT = 0x56C92433B5671DD7, 0x4BF4970;
    GET_LAST_PLAYED_SPEECH_FOR_PED = 0x897996699400483D, 0x4BF44A0;
    // Protected people (shop and story NPCs: "it can't take down protected npc", 2026-12-16) lose their damage immunity
    // when sent for takedown, as Menyoo's "Hurt Protected NPCs" does. Handlers found in the 1.0.2.1 exe by their hash
    // (the same scan puts SET_ENTITY_INVINCIBLE at its known 0x3C14370); optional.
    SET_ENTITY_CAN_BE_DAMAGED = 0x46F179E0F2F92ADD, 0x3C13310;
    SET_ENTITY_PROOFS = 0x9076F4470511F663, 0x3C14AC0;
    GET_ENTITY_CAN_BE_DAMAGED = 0x0D0FFA028A20618C, 0x3C09B60;
    // A second car for the guards your car has no seat for (2026-12-16). GET_CLOSEST_VEHICLE as GhostMenu has it; the
    // others found in the 1.0.2.1 exe by their hash (16-byte aligned starts, as the known ones). Optional.
    GET_CLOSEST_VEHICLE = 0xC9BAE7E4AD0BA2FC, 0x4A824C0;
    GET_PED_IN_VEHICLE_SEAT = 0x8F49AC9944BF22DD, 0x4A85110;
    TASK_VEHICLE_ESCORT = 0xA0CFDBFFF0591B48, 0x44C9520;
    // The second car's driver goes after you with the game's drive task, as Kerosene's Auto Drive (works in game) calls
    // it: (ped, vehicle, where, speed m/s, 1, 0, driving style, stop range, -1). VISE's 1.0.2.1 table.
    TASK_VEHICLE_DRIVE_TO_COORD = 0x9A6288581D5D55D0, 0x44C9120;
    // Who hurt you (2026-12-16 hit watch; VISE 1.0.2.1 table). Optional.
    IS_ENTITY_LAST_DAMAGED_BY_ENTITY = 0x00536222C13D725E, 0x3C0E1E0;
    // The game's own list menu (the one a fridge opens) and its own "Press" prompts, instead of our overlay
    // (2026-12-21; VISE's list_menu_helpers.luau and game_ui.cpp, hashes and handlers from its natives.1.0.2.1.json,
    // MIT, letilav0). Optional.
    TASK_CLEAR_LIST_MENU_ITEMS = 0x868B9264EC2C9BAA, 0x44BD260;
    CREATE_LOCALIZED_TEXT = 0x2383CE86E9D52467, 0x37589B0;
    INSERT_LIST_MENU_ITEM = 0x3D12B03B73A11760, 0x44BFD00;
    SET_ENTITY_LIST_MENU_HIGHLIGHT = 0x2C6E0E183E98C78F, 0x44C2FB0;
    OPEN_LIST_MENU_AT_COORDS = 0x99E3B31A96BBCDB7, 0x44C1310;
    UPDATE_LIST_MENU_ITEM_STATE = 0x9D63480FCE794239, 0x44CBAE0;
    CLOSE_LIST_MENU = 0x147BAA06E0592E15, 0x44BD8F0;
    IS_CONTROL_PRESSED = 0x6A8DA5B50C5DE432, 0x4BCF600;
    UI_PROMPT_REGISTER_BEGIN = 0xA5AE6BE6FB06821B, 0x44FBAD0;
    UI_PROMPT_SET_TYPE = 0x6406DC4E0B5A3BAF, 0x450C050;
    UI_PROMPT_SET_CONTROL_ACTION = 0x6B5F7DA74ACAD48B, 0x450B7C0;
    UI_PROMPT_SET_STANDARD_MODE = 0x66888BE43399A986, 0x450BEC0;
    UI_PROMPT_END_REGISTRATION = 0x5DD527460855D969, 0x450AED0;
    UI_PROMPT_IS_JUST_PRESSED = 0xE2C0533AD878339E, 0x450AFE0;
    UI_PROMPT_DELETE = 0xB2EC30A6FF121772, 0x450AE80;
    // Car orders (2026-12-21): a car you aim at, the waypoint, the door opened for you. VISE's natives.1.0.2.1.json and
    // Kerosene's waypoint pair (tested in game there). Optional.
    IS_ENTITY_A_VEHICLE = 0xA03313B33C26950B, 0x3C0D8E0;
    IS_WAYPOINT_ACTIVE = 0x3954A11BDFD4E440, 0x44C0DE0;
    GET_WAYPOINT_COORDS = 0x3C0878C4D64CF2F8, 0x44BE440;
    SET_VEHICLE_DOOR_OPEN = 0x5B98DBEDAAF31C6D, 0x4A92E20;
    // A parked car the guard is sent to is unlocked first (it tried the locked door again and again).
    SET_VEHICLE_DOORS_LOCKED = 0xF8A2AA2669087595, 0x4A92FE0;
    // GET OFF rather than GET OUT for a guard on a bike (2026-12-21).
    IS_PED_ON_ANY_BIKE = 0x94C74948338D2A83, 0x4BD1220;
    // Which of the game's aim-menu rows you press (2026-12-16; hash and handler from VISE's 1.0.2.1 tables).
    IS_CONTROL_JUST_PRESSED = 0xE224B6D0A7FBE8EF, 0x4BCF540;
    GET_PLAYER_INDEX = 0x26A8372BB81C7A4F, 0x4501320;
    GET_PLAYER_TARGET_ENTITY = 0x6637598F5199C222, 0x45014D0;
    GET_ENTITY_PLAYER_IS_FREE_AIMING_AT = 0xF47CF152597E83EE, 0x44FF1E0;
    TASK_GO_TO_COORD_ANY_MEANS = 0x8705C177A43BB734, 0x44C5EF0;
    TASK_TURN_PED_TO_FACE_ENTITY = 0xEEACAC53A52DC2BF, 0x44C87F0;
    IS_PED_IN_ANY_VEHICLE = 0xE2DA35F466854298, 0x4BF5E90;
    GET_DEFAULT_UNARMED_WEAPON_HASH = 0x12D191DEF700EF66, 0x4A82C80;
    TASK_START_SCENARIO_IN_PLACE_HASH = 0xEDD6EAB0ADB4ABC9, 0x44C85F0;
    TASK_STAND_STILL = 0x126CE6A66E641EC1, 0x44C84E0;
    IS_PED_ARMED = 0xF5C1568E3496F097, 0x4A89230;
    GET_BEST_PED_WEAPON = 0x7477751D7B7C1671, 0x4A821A0;
    SET_CURRENT_PED_WEAPON = 0xAB6883F352096D4D, 0x4A8ECA0;
    SET_PED_AS_GROUP_LEADER = 0xAB9A0431D587E69F, 0x4BD7AF0;
    IS_PED_GROUP_MEMBER = 0xCB98EE6E644FE1C7, 0x4BD0840;
    TASK_FOLLOW_TO_OFFSET_OF_ENTITY = 0xCA847381CFB51BD1, 0x44C58A0;
    IS_PED_IN_COMBAT = 0x9959D871B7A60E03, 0x3CD46A0;
    HAS_ENTITY_BEEN_DAMAGED_BY_ENTITY = 0xEEBC537984918413, 0x3C0D1A0;
    HAS_ENTITY_BEEN_DAMAGED_BY_ANY_PED = 0xD2AD278166CB163B, 0x3C0D050;
    CLEAR_ENTITY_LAST_DAMAGE_ENTITY = 0xB23102F044E65382, 0x3C063A0;
    GET_PED_NEARBY_PEDS = 0x8173B594DC070A03, 0x4BCB640;
    IS_VEHICLE_SEAT_FREE = 0x355B131B1FAD3E4E, 0x4A8A720;
    // Guards walk to the door and get in (2026-12-16: they were put in their seats); VISE's 1.0.2.1 tables:
    // (ped, vehicle, timeout ms, seat, speed, flags), "silently aborts if timeoutMs == 0".
    TASK_ENTER_VEHICLE = 0xB92F63573DF1AF55, 0x4BFA020;
    TASK_LEAVE_ANY_VEHICLE = 0xC090DDB8AFB2AB20, 0x44C7440;
    GET_ENTITY_SPEED = 0x5ACC207E04945AEF, 0x3C0A900;
    GET_OFFSET_FROM_ENTITY_IN_WORLD_COORDS = 0x4F1ED7B7E7660CD7, 0x3C0BD10;
    REGISTER_TARGET = 0x05CB045DD0DA2651, 0x3CD5B20;
    SET_ENTITY_MAX_HEALTH = 0x7A68274AE9918309, 0x3C14790;
    IS_ENTITY_DEAD = 0x18AFB44582A4E077, 0x3C0DDB0;
    SET_PED_RELATIONSHIP_GROUP_DEFAULT_HASH = 0xAE786617524C0DF9, 0x4BDA570;
    CLEAR_PED_TASKS_IMMEDIATELY = 0x834CDF67555CB075, 0x44BD5C0;
    SET_PED_COMBAT_MOVEMENT = 0x65042FA8B2635EFF, 0x3CD7CC0;
    SET_PED_COMBAT_RANGE = 0x4DC1B684C39F98B8, 0x3CD7D40;
    SET_PED_TARGET_LOSS_RESPONSE = 0x67DC25B5F8FC46F8, 0x3CD8610;
    SET_COMBAT_FLOAT = 0xBE1267E300BE4B4E, 0x3CD6A00;
    REMOVE_PED_DEFENSIVE_AREA = 0xEF8BAF568B2B1FD7, 0x3CD5DF0;
    SET_PED_SHOOT_RATE = 0x66F8AD239EB25FDD, 0x3CD84D0;
    SET_ENTITY_HEADING = 0xBA3B9AE430D463F9, 0x3C13B80;
    // Bullets and one-hit kills (Kerosene 0.9.2's weapons.cpp: the gameplay camera's line, as the crosshair is).
    IS_PED_SHOOTING = 0x32F80E5ECB9E97D7, 0x4BD1930;
    GET_GAMEPLAY_CAM_COORD = 0xF467A691A6ACDFDF, 0x3CD1E40;
    SHAPE_TEST_LOS = 0x5CE1AA79C886F927, 0x4462E00;
    GET_SHAPE_TEST_RESULT = 0xAEF704E212175383, 0x445F390;
    PERSCHAR_HASH_OF_PED = 0xE14D40F7F7B2B95D, 0x4BCDE10;
    GET_ENTITY_COORDS = 0x6C660BB25792A0F9, 0x3C09D00;
    // Bodyguards+ (Kerosene addon) calls it SET_PED_LAW_BEHAVIOUR; unnamed in the 1.0.2.1 table.
    SET_PED_LAW_BEHAVIOUR = 0x0E8BD0B87E6522A1, 0x3E90CC0;
    // Runs after a TAKEDOWN target (GhostMenu's police use it the same way).
    TASK_GO_TO_ENTITY = 0x14F2E77D95F8EDBA, 0x44C6440;
    // The guards' own relationship group (2026-12-16; names and arguments from openrage's 1.0.2.1 native list: (name
    // hash, out group) and (level, group, group); level 0 companion, as horizonteam2026-dev/persistent-bodyguard-vn).
    ADD_RELATIONSHIP_GROUP = 0xD6A6DBC9C781CF9A, 0x4BC66A0;
    SET_RELATIONSHIP_BETWEEN_GROUPS = 0xC8A5C85240DA1476, 0x4BDB410;
    IS_ENTITY_A_PED = 0xD225B15A307E896E, 0x3C0D880;
    GET_ENTITY_HEADING = 0x91D0AAF83DCF226A, 0x3C09ED0;
    SET_ENTITY_COORDS_AND_HEADING = 0xA3DF0FC3F6E71CA9, 0x3C135B0;
    IS_ENTITY_IN_AIR = 0xB68DFF497791C813, 0x3C0DED0;
    SET_ENTITY_VISIBLE = 0x37B27ED0E86B4B03, 0x3C14F80;
    GET_ENTITY_HEALTH = 0x158C3F087DC97878, 0x3C09F50;
    SET_ENTITY_HEALTH = 0x742054EA53D89812, 0x3C13BE0;
    GET_CAMERA_ROTATION = 0xA7D6A859FDAD2D4A, 0x3CD1FC0;
    HAS_PED_WEAPON = 0x770BD74372134FD0, 0x4A881D0;
    IS_MODEL_VALID = 0xF848F103C6D37271, 0x445F9B0;
    REQUEST_MODEL = 0x9DB903CF05D701C5, 0x4461060;
    HAS_MODEL_LOADED = 0x622A2E49ED7C4747, 0x44695E0;
    RELEASE_MODEL = 0xD742B065B5269106, 0x4460770;
    GET_ENTITY_MODEL = 0x6DEF2C9A2589560C, 0x3C0A460;
    // From the scripthook-vi NativeDB (CC-BY-4.0, modpapi/scripthook-vi): the ped the player focuses
    // (int player, Guid* out, BOOL, BOOL) to whether there is one; corroborated.
    GET_PLAYER_INTERACTION_TARGET_ENTITY = 0x3CD0DB1EC11E0857, 0x4501370;
    IS_PED_A_PLAYER = 0x73934974EDACB3CB, 0x4BCFB50;
}


/// What names an entity to the scripts; zero: none.
#[repr(C, align(16))]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub(super) struct Guid {
    pub(super) low: u64,
    pub(super) high: u64,
}

impl Guid {
    pub(super) fn some(self) -> Option<Guid> {
        (self != Guid::default()).then_some(self)
    }
}

#[repr(C, align(16))]
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(super) struct Vec3 {
    pub(super) x: f32,
    pub(super) y: f32,
    pub(super) z: f32,
    pub(super) w: f32,
}

impl Vec3 {
    pub(super) fn new(x: f32, y: f32, z: f32) -> Vec3 {
        Vec3 { x, y, z, w: 0.0 }
    }

    pub(super) fn finite(self) -> bool {
        self.x.is_finite() && self.y.is_finite() && self.z.is_finite()
    }

    pub(super) fn far(self, o: Vec3) -> f32 {
        ((self.x - o.x).powi(2) + (self.y - o.y).powi(2) + (self.z - o.z).powi(2)).sqrt()
    }
}

const ARGUMENTS: usize = 32;

/// What a handler is called with.
#[repr(C, align(16))]
pub(super) struct Call {
    arguments: *mut u64,
    result: *mut u64,
    count: i32,
    reserved: u32,
    aligned: u64,
    slots: [u64; ARGUMENTS],
    out: [u64; 4],
}

/// An argument: the 8-byte slots it takes (the rest of a slot is zero).
pub(super) trait Argument {
    fn put(self, to: &mut Vec<u64>);
}

macro_rules! one_slot {
    ($($t:ty => |$v:ident| $as:expr;)*) => {
        $(impl Argument for $t {
            fn put(self, to: &mut Vec<u64>) {
                let $v = self;
                to.push($as);
            }
        })*
    };
}
one_slot! {
    bool => |v| u64::from(v);
    i32 => |v| u64::from(v as u32);
    u32 => |v| u64::from(v);
    u64 => |v| v;
    f32 => |v| u64::from(v.to_bits());
    *mut f32 => |v| v as u64;
    *mut u32 => |v| v as u64;
    *mut Vec3 => |v| v as u64;
    *mut Guid => |v| v as u64;
    *mut u64 => |v| v as u64;
}
impl Argument for Guid {
    fn put(self, to: &mut Vec<u64>) {
        to.extend([self.low, self.high]);
    }
}
impl Argument for Vec3 {
    fn put(self, to: &mut Vec<u64>) {
        let pair = |a: f32, b: f32| u64::from(a.to_bits()) | u64::from(b.to_bits()) << 32;
        to.extend([pair(self.x, self.y), pair(self.z, 0.0)]);
    }
}

/// A result: read from the slots a handler wrote.
pub(super) trait Answer {
    fn take(out: &[u64; 4]) -> Self;
}
impl Answer for () {
    fn take(_: &[u64; 4]) {}
}
impl Answer for bool {
    fn take(out: &[u64; 4]) -> bool {
        out[0] & 0xFF != 0
    }
}
impl Answer for i32 {
    fn take(out: &[u64; 4]) -> i32 {
        out[0] as u32 as i32
    }
}
impl Answer for u32 {
    fn take(out: &[u64; 4]) -> u32 {
        out[0] as u32
    }
}
impl Answer for u64 {
    fn take(out: &[u64; 4]) -> u64 {
        out[0]
    }
}
impl Answer for f32 {
    fn take(out: &[u64; 4]) -> f32 {
        f32::from_bits(out[0] as u32)
    }
}
impl Answer for Guid {
    fn take(out: &[u64; 4]) -> Guid {
        Guid { low: out[0], high: out[1] }
    }
}
impl Answer for Vec3 {
    fn take(out: &[u64; 4]) -> Vec3 {
        let half = |v: u64, high: bool| f32::from_bits(if high { (v >> 32) as u32 } else { v as u32 });
        Vec3::new(half(out[0], false), half(out[0], true), half(out[1], false))
    }
}

/// The hash a handler is for, out of its code (`code` from its first byte):
/// `cmp dword [rcx+10h], 0; js far`, and at `far` a `mov r64, hash`. `None`
/// where that is not what is there.
fn hash_of(code: &[u8]) -> Option<u64> {
    let at = code.get(..64)?.windows(4).position(|w| w == [0x83, 0x79, 0x10, 0x00])?;
    let far = (at + 4..at + 16).find_map(|i| match *code.get(i..i + 6)? {
        [0x78, by, ..] => Some(i as i64 + 2 + i64::from(by as i8)),
        [0x0F, 0x88, a, b, c, d] => Some(i as i64 + 6 + i64::from(i32::from_le_bytes([a, b, c, d]))),
        _ => None,
    })?;
    let far = code.get(usize::try_from(far).ok()?..)?;
    let mov = far.windows(10).take(16).find(|w| w[0] == 0x48 && (0xB8..=0xBF).contains(&w[1]))?;
    Some(u64::from_le_bytes(mov[2..].try_into().ok()?))
}

/// The image's base, and the natives whose handlers are what they should be.
struct Found {
    base: usize,
    handlers: Vec<Native>,
}
static FOUND: OnceLock<Found> = OnceLock::new();

/// Whether the code at `native`'s place in the image at `base` is its handler.
///
/// # Safety
/// `base` is the title's mapped image, of 1.0.2.1.
pub(super) unsafe fn there(base: usize, native: Native) -> bool {
    // SAFETY: the caller's image; every offset is far inside its `.text`.
    hash_of(unsafe { std::slice::from_raw_parts((base + native.1) as *const u8, 512) }) == Some(native.0)
}

/// Looks at every handler of [`ALL`] in the image at `base`; the names of those that are not what they should be.
///
/// # Safety
/// `base` is the title's mapped image, of 1.0.2.1.
pub(super) unsafe fn find(base: usize) -> Vec<&'static str> {
    // SAFETY: the caller's image.
    let (handlers, bad): (Vec<_>, Vec<_>) = ALL.iter().partition(|(_, n)| unsafe { there(base, *n) });
    let _ = FOUND.set(Found { base, handlers: handlers.into_iter().map(|&(_, n)| n).collect() });
    bad.into_iter().map(|&(name, _)| name).collect()
}

/// Where the image is (0: [`find`] was not called).
pub(super) fn base() -> usize {
    FOUND.get().map_or(0, |f| f.base)
}

pub(super) fn has(native: Native) -> bool {
    FOUND.get().is_some_and(|f| f.handlers.contains(&native))
}

fn packed(put: impl FnOnce(&mut Vec<u64>)) -> Call {
    let mut slots = Vec::with_capacity(ARGUMENTS);
    put(&mut slots);
    let mut call = Call {
        arguments: std::ptr::null_mut(),
        result: std::ptr::null_mut(),
        count: slots.len() as i32,
        reserved: 0,
        aligned: 0,
        slots: [0; ARGUMENTS],
        out: [0; 4],
    };
    call.slots[..slots.len()].copy_from_slice(&slots);
    call
}

/// Calls `native`; nothing (and zero) if its handler was not found.
///
/// # Safety
/// On the title's script thread, with the arguments the native takes.
pub(super) unsafe fn call<R: Answer>(native: Native, put: impl FnOnce(&mut Vec<u64>)) -> R {
    let mut call = packed(put);
    let me: *mut Call = &mut call;
    // SAFETY: our own `Call`, alive through the handler; the handler's address was checked ([`has`]).
    unsafe {
        (*me).arguments = (&raw mut (*me).slots).cast();
        (*me).result = (&raw mut (*me).out).cast();
        if has(native) {
            let handler: unsafe extern "C" fn(*mut Call) = std::mem::transmute(base() + native.1);
            handler(me);
        }
        R::take(&(*me).out)
    }
}

/// `native!(NAME, argument, ...)`: calls it with the arguments packed in order.
macro_rules! native {
    ($native:expr $(, $argument:expr)*) => {{
        // SAFETY: only the script thread's tick calls this, with the arguments gta6master established.
        unsafe { $crate::mods::natives::call($native, |_to| { $($crate::mods::natives::Argument::put($argument, _to);)* }) }
    }};
}
pub(super) use native;

#[cfg(test)]
mod tests {
    use std::mem::offset_of;

    use super::*;

    #[test]
    fn a_call_is_laid_out_as_the_handlers_read_it() {
        assert_eq!(offset_of!(Call, arguments), 0);
        assert_eq!(offset_of!(Call, result), 8);
        assert_eq!(offset_of!(Call, count), 0x10);
        assert_eq!(offset_of!(Call, slots), 0x20);
        assert_eq!(offset_of!(Call, out), 0x120);
        assert_eq!((size_of::<Guid>(), align_of::<Guid>(), size_of::<Vec3>()), (16, 16, 16));
    }

    #[test]
    fn arguments_take_the_slots_the_title_gives_them() {
        let call = packed(|to| {
            Guid { low: 1, high: 2 }.put(to);
            Vec3::new(1.0, 2.0, 3.0).put(to);
            true.put(to);
            (-1i32).put(to);
            0.5f32.put(to);
        });
        assert_eq!(call.count, 7);
        assert_eq!(call.slots[..2], [1, 2]);
        assert_eq!(call.slots[2], 0x4000_0000_3F80_0000);
        assert_eq!(call.slots[3], 0x4040_0000);
        assert_eq!(call.slots[4..7], [1, 0xFFFF_FFFF, 0x3F00_0000]);
        assert_eq!(Vec3::take(&[call.slots[2], call.slots[3], 0, 0]), Vec3::new(1.0, 2.0, 3.0));
        assert!(!bool::take(&[0xFF00, 0, 0, 0]), "a bool is one byte");
    }

    /// GET_ENTITY-like stub as the title has them.
    fn stub(hash: u64, long: bool) -> Vec<u8> {
        let mut c = vec![0x56, 0x57, 0x48, 0x83, 0xEC, 0x38, 0x83, 0x79, 0x10, 0x00, 0x48, 0x89, 0xCE];
        if long {
            c.extend([0x0F, 0x88, 0x40, 0, 0, 0]);
        } else {
            c.extend([0x78, 0x40]);
        }
        c.resize(c.len() + 0x40, 0x90);
        c.extend([0x48, 0x8B, 0x06, 0x48, 0xB9]);
        c.extend(hash.to_le_bytes());
        c.resize(512, 0xCC);
        c
    }

    #[test]
    fn a_handler_says_its_hash_and_other_code_does_not() {
        assert_eq!(hash_of(&stub(GET_PLAYER_PED.0, false)), Some(GET_PLAYER_PED.0));
        assert_eq!(hash_of(&stub(GET_PLAYER_PED.0, true)), Some(GET_PLAYER_PED.0));
        assert_eq!(hash_of(&[0x90; 512]), None);
        assert_eq!(hash_of(&[]), None);
        let mut cut = stub(7, false);
        cut.truncate(70);
        assert_eq!(hash_of(&cut), None);
    }

    #[test]
    fn without_the_title_a_native_is_not_called() {
        assert!(!has(GET_PLAYER_PED));
        let ped: Guid = native!(GET_PLAYER_PED, 0i32);
        assert_eq!(ped, Guid::default());
    }

    #[test]
    fn no_native_is_listed_twice() {
        for (i, (name, n)) in ALL.iter().enumerate() {
            assert!(ALL[i + 1..].iter().all(|(_, o)| o.0 != n.0 && o.1 != n.1), "{name}");
        }
    }
}
