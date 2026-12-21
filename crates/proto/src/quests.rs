use crate::proto::{QuestId, QuestProgress, QuestStage, SideStage, Skill};

impl QuestId {
    pub const ALL: [QuestId; 16] = [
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
    }
}

pub struct Needs {
    pub quests: &'static [QuestId],
    pub skills: &'static [(Skill, u32)],
    pub barrow_road: bool,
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
            QuestId::Hides
            | QuestId::Lantern
            | QuestId::Herbs
            | QuestId::Locket
            | QuestId::Waystone
            | QuestId::Timber
            | QuestId::Quarry
            | QuestId::Catch => (&[], &[], false),
        };
    Needs {
        quests,
        skills,
        barrow_road,
    }
}

pub fn reward_xp(id: QuestId) -> &'static [(Skill, u32)] {
    match id {
        QuestId::Bellows => &[(Skill::Blacksmithing, 150)],
        QuestId::DeepCut => &[(Skill::Mining, 200)],
        QuestId::WatchMail => &[(Skill::Defence, 200)],
        QuestId::WardenBlade => &[(Skill::Attack, 300), (Skill::Blacksmithing, 300)],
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

pub fn can_start(
    journal: &[QuestProgress],
    main: QuestStage,
    id: QuestId,
    level: impl Fn(Skill) -> u32,
) -> bool {
    stage_in(journal, id) == SideStage::NotStarted
        && prereqs_done(journal, main, id)
        && missing_skill(id, level).is_none()
}

#[cfg(test)]
mod tests {
    use super::*;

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
