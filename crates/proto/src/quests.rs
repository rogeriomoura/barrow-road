use crate::proto::{combat_level, QuestId, QuestProgress, QuestStage, SideStage, Skill};

impl QuestId {
    pub const ALL: [QuestId; 33] = [
        QuestId::Hides,
        QuestId::Lantern,
        QuestId::Herbs,
        QuestId::Locket,
        QuestId::Waystone,
        QuestId::Timber,
        QuestId::Quarry,
        QuestId::Catch,
        QuestId::Watch,
        QuestId::Edge,
        QuestId::Supper,
        QuestId::Redblade,
        QuestId::Bellows,
        QuestId::DeepCut,
        QuestId::WatchMail,
        QuestId::WardenBlade,
        QuestId::Stones,
        QuestId::Rope,
        QuestId::Wolves,
        QuestId::Bones,
        QuestId::Ward,
        QuestId::Wake,
        QuestId::Thane,
        QuestId::Millrace,
        QuestId::Eels,
        QuestId::Smokerack,
        QuestId::Harvest,
        QuestId::Seal,
        QuestId::Ledger,
        QuestId::Tally,
        QuestId::Ambush,
        QuestId::Carter,
        QuestId::Letter,
    ];

    pub fn index(self) -> usize {
        self as usize
    }
}

pub const BELLOWS_HIDES: u32 = 3;
pub const BELLOWS_LOGS: u32 = 4;
pub const DEEP_CUT_COAL: u32 = 6;
pub const WATCH_MAIL_TIER: u8 = 1;
pub const WARDEN_TIER: u8 = 2;
pub const WARDEN_GRADE: u8 = 2;
pub const WARDEN_MARKED: u8 = 1;
pub const ROPE_HIDES: u32 = 2;
pub const ROPE_LOGS: u32 = 1;
pub const WOLVES_TO_CULL: u32 = 5;
pub const BONES_TO_REST: u32 = 5;
pub const WARD_HERBS: u32 = 3;
pub const WARD_BONES: u32 = 2;
/// The step a visit quest reaches once its tile has been stood on.
pub const WOKEN: u8 = 1;
pub const THANE_COMBAT: u32 = 15;
pub const THANE_DOWN: u8 = 1;
/// How `Thane` ended, kept as its step once it is done.
pub const RING_RETURNED: u8 = 1;
pub const RING_KEPT: u8 = 2;
pub const RATS_TO_CLEAR: u32 = 3;
pub const SLUICE_LOGS: u32 = 4;
pub const EELS_FOR_NIM: u32 = 4;
pub const RACK_LOGS: u32 = 5;
pub const RACK_HIDES: u32 = 1;
pub const HARVEST_EELS: u32 = 3;
pub const HARVEST_FISH: u32 = 2;
pub const MARK_READ: u8 = 1;
pub const LEDGER_FOUND: u8 = 1;
/// Who `Tally` asks about the cart days, and the bit each sets in its count.
pub const ASKED_ROWAN: u32 = 1;
pub const ASKED_NELL: u32 = 2;
pub const ASKED_ANSEL: u32 = 4;
pub const TALLY_ASKS: [(&str, u32); 3] = [
    ("Rowan", ASKED_ROWAN),
    ("Nell", ASKED_NELL),
    ("Ansel", ASKED_ANSEL),
];
pub const AMBUSH_COMBAT: u32 = 10;
pub const VASK_DOWN: u8 = 1;
pub const ORDERS_HELD: u8 = 2;
/// What was done about Ansel: the step of `Carter` from the choice onward.
pub const TURNED_IN: u8 = 1;
pub const PAID_BACK: u8 = 2;
pub const LETTER_ANSWERED: u8 = 1;

/// The people a `Tally` count says are still to be asked.
pub fn still_to_ask(count: u32) -> impl Iterator<Item = &'static str> {
    TALLY_ASKS
        .into_iter()
        .filter(move |(_, bit)| count & bit == 0)
        .map(|(name, _)| name)
}

pub fn title(quest: QuestId) -> &'static str {
    match quest {
        QuestId::Hides => "Hides for the Mill",
        QuestId::Lantern => "A Lantern for Bram",
        QuestId::Herbs => "Willa's Herbs",
        QuestId::Locket => "The Hermit's Locket",
        QuestId::Waystone => "The Quiet Waystone",
        QuestId::Timber => "Timber",
        QuestId::Quarry => "The Quarry Footing",
        QuestId::Catch => "Grease for the Wheel",
        QuestId::Watch => "A Bow for the Watch",
        QuestId::Edge => "An Edge for the Gate",
        QuestId::Supper => "Supper",
        QuestId::Redblade => "Iron for the Gate",
        QuestId::Bellows => "Bellows",
        QuestId::DeepCut => "The Deep Cut",
        QuestId::WatchMail => "Mail for the Watch",
        QuestId::WardenBlade => "The Warden's Blade",
        QuestId::Stones => "Weather in the Hand",
        QuestId::Rope => "A Rope for the Well",
        QuestId::Wolves => "Five Fewer Wolves",
        QuestId::Bones => "Bones to Rest",
        QuestId::Ward => "Bone and Herb",
        QuestId::Wake => "The Stone Wakes",
        QuestId::Thane => "The Hollow Thane",
        QuestId::Millrace => "The Thin Race",
        QuestId::Eels => "Eels in the East Pond",
        QuestId::Smokerack => "Dorr's Smoke Rack",
        QuestId::Harvest => "The Harvest Supper",
        QuestId::Seal => "The Bandit's Seal",
        QuestId::Ledger => "The Captain's Book",
        QuestId::Tally => "Cart Days",
        QuestId::Ambush => "The South Track",
        QuestId::Carter => "The Carter",
        QuestId::Letter => "A Letter to Tam",
    }
}

pub struct Needs {
    pub quests: &'static [QuestId],
    pub skills: &'static [(Skill, u32)],
    pub barrow_road: bool,
    pub combat: u32,
}

pub fn needs(id: QuestId) -> Needs {
    let (quests, skills, barrow_road): (&'static [QuestId], &'static [(Skill, u32)], bool) =
        match id {
            QuestId::Watch => (&[QuestId::Timber], &[], false),
            QuestId::Edge => (&[QuestId::Quarry], &[], false),
            QuestId::Redblade => (&[QuestId::Edge], &[], false),
            QuestId::Supper => (&[QuestId::Catch], &[], false),
            QuestId::Bellows => (&[QuestId::Redblade], &[], false),
            QuestId::DeepCut => (&[QuestId::Bellows], &[(Skill::Mining, 30)], false),
            QuestId::WatchMail => (&[QuestId::DeepCut], &[], true),
            QuestId::WardenBlade => (&[QuestId::WatchMail], &[(Skill::Blacksmithing, 36)], false),
            QuestId::Bones => (&[QuestId::Locket], &[], false),
            QuestId::Ward => (&[QuestId::Bones, QuestId::Herbs], &[], false),
            QuestId::Wake => (
                &[QuestId::Ward, QuestId::Waystone, QuestId::Quarry],
                &[],
                false,
            ),
            QuestId::Thane => (&[QuestId::Wake], &[], false),
            QuestId::Millrace => (&[QuestId::Hides, QuestId::Catch], &[], false),
            QuestId::Eels => (
                &[QuestId::Supper, QuestId::Millrace],
                &[(Skill::Fishing, 15)],
                false,
            ),
            QuestId::Smokerack => (&[QuestId::Eels], &[(Skill::Woodworking, 10)], false),
            QuestId::Harvest => (&[QuestId::Smokerack], &[(Skill::Cooking, 15)], false),
            QuestId::Seal => (&[], &[], true),
            QuestId::Ledger => (&[QuestId::Seal, QuestId::Lantern], &[], false),
            QuestId::Tally => (&[QuestId::Ledger], &[], false),
            QuestId::Ambush => (&[QuestId::Tally], &[], false),
            QuestId::Carter => (&[QuestId::Ambush], &[], false),
            QuestId::Letter => (&[QuestId::Lantern], &[], false),
            QuestId::Hides
            | QuestId::Lantern
            | QuestId::Herbs
            | QuestId::Locket
            | QuestId::Waystone
            | QuestId::Timber
            | QuestId::Quarry
            | QuestId::Catch
            | QuestId::Stones
            | QuestId::Rope
            | QuestId::Wolves => (&[], &[], false),
        };
    Needs {
        quests,
        skills,
        barrow_road,
        combat: match id {
            QuestId::Thane => THANE_COMBAT,
            QuestId::Ambush => AMBUSH_COMBAT,
            _ => 0,
        },
    }
}

pub fn reward_xp(id: QuestId) -> &'static [(Skill, u32)] {
    match id {
        QuestId::Hides => &[
            (Skill::Strength, 120),
            (Skill::Hitpoints, 60),
            (Skill::Crafting, 100),
        ],
        QuestId::Lantern => &[(Skill::Hitpoints, 60)],
        QuestId::Herbs => &[(Skill::Attack, 80), (Skill::Hitpoints, 40)],
        QuestId::Locket => &[(Skill::Attack, 150), (Skill::Defence, 150)],
        QuestId::Waystone => &[(Skill::Defence, 100), (Skill::Hitpoints, 100)],
        QuestId::Timber => &[(Skill::Woodcutting, 150)],
        QuestId::Watch => &[(Skill::Woodworking, 200), (Skill::Ranged, 100)],
        QuestId::Quarry => &[(Skill::Mining, 150)],
        QuestId::Edge => &[(Skill::Blacksmithing, 200)],
        QuestId::Redblade => &[(Skill::Blacksmithing, 300), (Skill::Mining, 100)],
        QuestId::Catch => &[(Skill::Fishing, 150)],
        QuestId::Supper => &[(Skill::Cooking, 200)],
        QuestId::Bellows => &[(Skill::Blacksmithing, 150)],
        QuestId::DeepCut => &[(Skill::Mining, 200)],
        QuestId::WatchMail => &[(Skill::Defence, 200)],
        QuestId::WardenBlade => &[(Skill::Attack, 300), (Skill::Blacksmithing, 300)],
        QuestId::Stones => &[(Skill::Casting, 250), (Skill::Hitpoints, 60)],
        QuestId::Rope => &[(Skill::Woodworking, 50)],
        QuestId::Wolves => &[(Skill::Attack, 100)],
        QuestId::Bones => &[(Skill::Hitpoints, 100)],
        QuestId::Ward => &[(Skill::Crafting, 100)],
        QuestId::Wake => &[(Skill::Defence, 150), (Skill::Hitpoints, 100)],
        QuestId::Thane => &[
            (Skill::Attack, 250),
            (Skill::Strength, 250),
            (Skill::Defence, 250),
        ],
        QuestId::Millrace => &[(Skill::Woodworking, 100)],
        QuestId::Eels => &[(Skill::Fishing, 150)],
        QuestId::Smokerack => &[(Skill::Woodworking, 100), (Skill::Cooking, 100)],
        QuestId::Harvest => &[(Skill::Cooking, 300)],
        QuestId::Seal => &[(Skill::Hitpoints, 60)],
        QuestId::Ledger => &[(Skill::Defence, 100)],
        QuestId::Tally => &[(Skill::Hitpoints, 100)],
        QuestId::Ambush => &[(Skill::Strength, 200)],
        QuestId::Letter => &[(Skill::Hitpoints, 100)],
        QuestId::Carter => &[
            (Skill::Attack, 200),
            (Skill::Defence, 200),
            (Skill::Hitpoints, 100),
        ],
    }
}

pub fn main_reward_xp(stage: QuestStage) -> &'static [(Skill, u32)] {
    match stage {
        QuestStage::TurnedIn => &[(Skill::Attack, 200), (Skill::Strength, 200)],
        QuestStage::Done => &[
            (Skill::Attack, 400),
            (Skill::Strength, 400),
            (Skill::Defence, 400),
            (Skill::Hitpoints, 300),
        ],
        _ => &[],
    }
}

pub fn stage_in(journal: &[QuestProgress], id: QuestId) -> SideStage {
    progress_in(journal, id)
        .map(|progress| progress.stage)
        .unwrap_or(SideStage::NotStarted)
}

pub fn progress_in(journal: &[QuestProgress], id: QuestId) -> Option<&QuestProgress> {
    journal.iter().find(|progress| progress.id == id)
}

pub fn prereqs_done(journal: &[QuestProgress], main: QuestStage, id: QuestId) -> bool {
    let needs = needs(id);
    (!needs.barrow_road || main == QuestStage::Done)
        && needs
            .quests
            .iter()
            .all(|quest| stage_in(journal, *quest) == SideStage::Done)
}

pub fn missing_skill(id: QuestId, level: impl Fn(Skill) -> u32) -> Option<(Skill, u32)> {
    needs(id)
        .skills
        .iter()
        .copied()
        .find(|(skill, need)| level(*skill) < *need)
}

pub fn combat_ready(id: QuestId, level: impl Fn(Skill) -> u32) -> bool {
    combat_level(
        level(Skill::Attack),
        level(Skill::Strength),
        level(Skill::Defence),
        level(Skill::Hitpoints),
        level(Skill::Ranged),
    ) >= needs(id).combat
}

pub fn can_start(
    journal: &[QuestProgress],
    main: QuestStage,
    id: QuestId,
    level: impl Fn(Skill) -> u32,
) -> bool {
    stage_in(journal, id) == SideStage::NotStarted
        && prereqs_done(journal, main, id)
        && missing_skill(id, &level).is_none()
        && combat_ready(id, &level)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_quest_pays_xp_and_the_main_quest_pays_at_both_turn_ins() {
        for id in QuestId::ALL {
            assert!(!reward_xp(id).is_empty(), "{id:?} pays no xp");
        }
        assert!(!main_reward_xp(QuestStage::TurnedIn).is_empty());
        assert!(!main_reward_xp(QuestStage::Done).is_empty());
        assert!(main_reward_xp(QuestStage::Accepted).is_empty());
    }

    #[test]
    fn all_lists_every_quest_in_declaration_order() {
        for (index, id) in QuestId::ALL.into_iter().enumerate() {
            assert_eq!(id.index(), index);
        }
    }

    #[test]
    fn the_forge_arc_waits_on_the_quest_before_it_and_on_skills() {
        let mut journal = vec![QuestProgress::new(QuestId::Bellows, SideStage::Done)];
        let low = |_: Skill| 1;
        let high = |_: Skill| 99;
        assert!(!can_start(
            &journal,
            QuestStage::Done,
            QuestId::DeepCut,
            low
        ));
        assert!(can_start(
            &journal,
            QuestStage::Done,
            QuestId::DeepCut,
            high
        ));
        assert!(!can_start(
            &journal,
            QuestStage::Done,
            QuestId::WatchMail,
            high
        ));
        journal.push(QuestProgress::new(QuestId::DeepCut, SideStage::Done));
        assert!(!can_start(
            &journal,
            QuestStage::CaptainDown,
            QuestId::WatchMail,
            high
        ));
        assert!(can_start(
            &journal,
            QuestStage::Done,
            QuestId::WatchMail,
            high
        ));
        assert_eq!(
            missing_skill(QuestId::WardenBlade, low),
            Some((Skill::Blacksmithing, 36))
        );
    }

    #[test]
    fn step_and_count_stay_out_of_old_shaped_json() {
        let plain = QuestProgress::new(QuestId::Hides, SideStage::Done);
        assert_eq!(
            serde_json::to_string(&plain).unwrap(),
            r#"{"id":"hides","stage":"done"}"#
        );
        let old: QuestProgress = serde_json::from_str(r#"{"id":"edge","stage":"done"}"#).unwrap();
        assert_eq!(old, QuestProgress::new(QuestId::Edge, SideStage::Done));
        let marked = QuestProgress {
            step: 1,
            count: 3,
            ..QuestProgress::new(QuestId::WardenBlade, SideStage::Accepted)
        };
        let text = serde_json::to_string(&marked).unwrap();
        assert_eq!(
            serde_json::from_str::<QuestProgress>(&text).unwrap(),
            marked
        );
    }
}
