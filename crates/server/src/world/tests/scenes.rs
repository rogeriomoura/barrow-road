//! The moments the quest atlas plays through: who the player talks to, and
//! what they have done and carry when they do.

use crate::proto::{ItemKind, QuestId, QuestStage, SideStage};
use crate::quests::{
    needs, ASKED_ANSEL, ASKED_NELL, ASKED_ROWAN, LEDGER_FOUND, LETTER_ANSWERED, MARK_READ,
    ORDERS_HELD, PAID_BACK, RATS_TO_CLEAR, RING_KEPT, RING_RETURNED, THANE_DOWN, TURNED_IN,
    WARDEN_GRADE, WARDEN_MARKED, WARDEN_TIER, WOKEN, WOLVES_TO_CULL,
};
use crate::world::npcs::{
    ID_ANSEL, ID_BRAM, ID_DORR, ID_HOB, ID_HOLT, ID_MAREN, ID_MARSHAL, ID_NED, ID_NELL, ID_NIM,
    ID_OSS, ID_PELLIN, ID_ROWAN, ID_SELA, ID_TAM, ID_WILLA, ID_WREN,
};

const PRACTISED: u32 = 40;
const SEAL_ARC: [QuestId; 5] = [
    QuestId::Seal,
    QuestId::Ledger,
    QuestId::Tally,
    QuestId::Ambush,
    QuestId::Carter,
];

/// What a scene is about, which is how the atlas files it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Topic {
    BarrowRoad,
    Quest(QuestId),
    Person,
}

#[derive(Clone)]
pub(crate) struct Scene {
    pub(crate) topic: Topic,
    pub(crate) npc: u64,
    pub(crate) when: &'static str,
    pub(crate) moment: &'static str,
    pub(crate) main: QuestStage,
    pub(crate) journal: Vec<(QuestId, SideStage, u8, u32)>,
    pub(crate) bag: Vec<(ItemKind, u32, u8, u8)>,
    pub(crate) bank: Vec<ItemKind>,
    pub(crate) level: u32,
    pub(crate) full: bool,
}

impl Scene {
    fn blank(topic: Topic, npc: u64, moment: &'static str, when: &'static str) -> Self {
        Self {
            topic,
            npc,
            when,
            moment,
            main: QuestStage::NotStarted,
            journal: Vec::new(),
            bag: Vec::new(),
            bank: Vec::new(),
            level: PRACTISED,
            full: false,
        }
    }

    pub(crate) fn person(npc: u64, when: &'static str) -> Self {
        Self::blank(Topic::Person, npc, "person", when)
    }

    pub(crate) fn road(
        npc: u64,
        main: QuestStage,
        moment: &'static str,
        when: &'static str,
    ) -> Self {
        Self {
            main,
            ..Self::blank(Topic::BarrowRoad, npc, moment, when)
        }
    }

    fn on(
        quest: QuestId,
        npc: u64,
        stage: SideStage,
        moment: &'static str,
        when: &'static str,
    ) -> Self {
        Self::blank(Topic::Quest(quest), npc, moment, when)
            .needing(quest)
            .at(quest, stage, 0, 0)
    }

    fn offer(quest: QuestId, npc: u64, when: &'static str) -> Self {
        Self::on(quest, npc, SideStage::NotStarted, "offer", when)
    }

    pub(crate) fn going(quest: QuestId, npc: u64, when: &'static str) -> Self {
        Self::on(quest, npc, SideStage::Accepted, "going", when)
    }

    fn ready(quest: QuestId, npc: u64, when: &'static str) -> Self {
        Self::on(quest, npc, SideStage::Accepted, "ready", when)
    }

    fn after(quest: QuestId, npc: u64, when: &'static str) -> Self {
        Self::on(quest, npc, SideStage::Done, "after", when)
    }

    /// Everything that has to be done before this quest is offered.
    fn needing(mut self, quest: QuestId) -> Self {
        let needs = needs(quest);
        if needs.barrow_road {
            self.main = QuestStage::Done;
        }
        for before in needs.quests {
            self = self.needing(*before).at(*before, SideStage::Done, 0, 0);
        }
        self
    }

    fn at(mut self, quest: QuestId, stage: SideStage, step: u8, count: u32) -> Self {
        self.journal.retain(|entry| entry.0 != quest);
        self.journal.push((quest, stage, step, count));
        self
    }

    fn done(self, quests: &[QuestId]) -> Self {
        quests.iter().fold(self, |scene, quest| {
            scene.needing(*quest).at(*quest, SideStage::Done, 0, 0)
        })
    }

    /// Sets how far along the quest this scene is about has come.
    pub(crate) fn step(mut self, step: u8, count: u32) -> Self {
        let topic = self.topic;
        for entry in &mut self.journal {
            if topic == Topic::Quest(entry.0) {
                (entry.2, entry.3) = (step, count);
            }
        }
        self
    }

    pub(crate) fn with(mut self, kind: ItemKind, count: u32) -> Self {
        self.bag.push((kind, count, 0, 0));
        self
    }

    fn piece(mut self, kind: ItemKind, tier: u8, grade: u8) -> Self {
        self.bag.push((kind, 1, tier, grade));
        self
    }

    fn banked(mut self, kind: ItemKind) -> Self {
        self.bank.push(kind);
        self
    }

    fn unready(self) -> Self {
        Self {
            level: 1,
            moment: "locked",
            ..self
        }
    }

    fn full_pack(self) -> Self {
        Self { full: true, ..self }
    }
}

const FRESH: &str = "The first time you meet";
const EMPTY: &str = "You come back empty-handed";
const BROUGHT: &str = "You bring what was asked for";
const NO_ROOM: &str = "You have no room in your pack";
const LATER: &str = "Afterwards";
const TOO_GREEN: &str = "You are not skilled enough yet";

pub(crate) fn scenes() -> Vec<Scene> {
    let mut all = barrow_road();
    all.extend(town());
    all.extend(trades());
    all.extend(forge());
    all.extend(quiet_stone());
    all.extend(water());
    all.extend(bandits_seal());
    all.extend(people());
    all
}

fn barrow_road() -> Vec<Scene> {
    let marshal = |main, moment, when| Scene::road(ID_MARSHAL, main, moment, when);
    vec![
        marshal(QuestStage::NotStarted, "offer", FRESH),
        marshal(
            QuestStage::Accepted,
            "going",
            "You have not found the bandit yet",
        ),
        marshal(
            QuestStage::SealFound,
            "ready",
            "You carry the bandit's seal",
        )
        .with(ItemKind::Seal, 1),
        marshal(QuestStage::TurnedIn, "offer", "The seal is handed in"),
        marshal(
            QuestStage::KeepAccepted,
            "going",
            "You have not killed the captain yet",
        ),
        marshal(QuestStage::CaptainDown, "ready", "The captain is dead"),
        marshal(
            QuestStage::Done,
            "after",
            "The road and the Bandit's Seal are both settled",
        )
        .done(&SEAL_ARC),
    ]
}

fn town() -> Vec<Scene> {
    use QuestId::{Herbs, Hides, Lantern, Letter, Locket, Rope, Stones, Waystone, Wolves};
    vec![
        Scene::offer(Hides, ID_HOB, FRESH),
        Scene::going(Hides, ID_HOB, EMPTY),
        Scene::ready(Hides, ID_HOB, BROUGHT).with(ItemKind::Hide, 3),
        Scene::after(Hides, ID_HOB, LATER),
        Scene::offer(Lantern, ID_BRAM, FRESH),
        Scene::going(Lantern, ID_BRAM, EMPTY),
        Scene::going(Lantern, ID_NED, "You ask Ned for the lantern"),
        Scene::ready(Lantern, ID_BRAM, BROUGHT).with(ItemKind::Lantern, 1),
        Scene::after(Lantern, ID_BRAM, "Afterwards, with nothing else to carry").done(&[Letter]),
        Scene::offer(Herbs, ID_WILLA, FRESH),
        Scene::going(Herbs, ID_WILLA, EMPTY),
        Scene::ready(Herbs, ID_WILLA, BROUGHT).with(ItemKind::Herb, 2),
        Scene::after(Herbs, ID_WILLA, LATER),
        Scene::offer(Locket, ID_OSS, FRESH),
        Scene::going(Locket, ID_OSS, EMPTY),
        Scene::ready(Locket, ID_OSS, "You carry the locket").with(ItemKind::Locket, 1),
        Scene::offer(Waystone, ID_PELLIN, FRESH),
        Scene::going(Waystone, ID_PELLIN, "You have not stood on the stone"),
        Scene::ready(Waystone, ID_PELLIN, "You have stood on the stone").step(WOKEN, 0),
        Scene::after(Waystone, ID_PELLIN, LATER),
        Scene::offer(Stones, ID_OSS, "You ask Oss, whatever else you are doing"),
        Scene::going(Stones, ID_OSS, "You have not landed the spark yet"),
        Scene::ready(Stones, ID_OSS, "The spark ran through the water").step(1, 0),
        Scene::after(Stones, ID_OSS, LATER),
        Scene::offer(Rope, ID_NELL, FRESH),
        Scene::going(Rope, ID_NELL, EMPTY),
        Scene::ready(Rope, ID_NELL, BROUGHT)
            .with(ItemKind::Hide, 2)
            .with(ItemKind::Log, 1),
        Scene::after(Rope, ID_NELL, LATER),
        Scene::offer(Wolves, ID_ROWAN, FRESH),
        Scene::going(Wolves, ID_ROWAN, "You have killed two wolves").step(0, 2),
        Scene::ready(Wolves, ID_ROWAN, "You have killed five wolves").step(0, WOLVES_TO_CULL),
        Scene::after(Wolves, ID_ROWAN, LATER),
    ]
}

fn trades() -> Vec<Scene> {
    use QuestId::{Catch, Edge, Quarry, Redblade, Supper, Timber, Watch};
    let tool_in_hand = "You already own the tool";
    vec![
        Scene::offer(Timber, ID_HOLT, FRESH),
        Scene::offer(Timber, ID_HOLT, tool_in_hand).with(ItemKind::Axe, 1),
        Scene::offer(Timber, ID_HOLT, NO_ROOM).full_pack(),
        Scene::going(Timber, ID_HOLT, EMPTY),
        Scene::ready(Timber, ID_HOLT, BROUGHT).with(ItemKind::Log, 6),
        Scene::offer(Watch, ID_HOLT, "The fence is mended"),
        Scene::offer(Watch, ID_HOLT, NO_ROOM).full_pack(),
        Scene::going(Watch, ID_HOLT, EMPTY),
        Scene::ready(Watch, ID_HOLT, "You carry a bow").piece(ItemKind::Bow, 0, 1),
        Scene::after(Watch, ID_HOLT, LATER),
        Scene::offer(Quarry, ID_SELA, FRESH),
        Scene::offer(Quarry, ID_SELA, tool_in_hand).with(ItemKind::Pickaxe, 1),
        Scene::offer(Quarry, ID_SELA, NO_ROOM).full_pack(),
        Scene::going(Quarry, ID_SELA, EMPTY),
        Scene::ready(Quarry, ID_SELA, BROUGHT).with(ItemKind::Ore, 4),
        Scene::offer(Edge, ID_SELA, "The footing is seated"),
        Scene::offer(Edge, ID_SELA, NO_ROOM).full_pack(),
        Scene::going(Edge, ID_SELA, EMPTY),
        Scene::ready(Edge, ID_SELA, "You carry a blade").piece(ItemKind::Blade, 0, 1),
        Scene::offer(Redblade, ID_SELA, "The gate has a bronze blade"),
        Scene::going(Redblade, ID_SELA, "You carry only bronze").piece(ItemKind::Blade, 0, 1),
        Scene::ready(Redblade, ID_SELA, "You carry an iron blade").piece(ItemKind::Blade, 1, 1),
        Scene::offer(Catch, ID_NIM, FRESH),
        Scene::offer(Catch, ID_NIM, tool_in_hand).with(ItemKind::Rod, 1),
        Scene::offer(Catch, ID_NIM, NO_ROOM).full_pack(),
        Scene::going(Catch, ID_NIM, EMPTY),
        Scene::ready(Catch, ID_NIM, BROUGHT).with(ItemKind::Fish, 3),
        Scene::offer(Supper, ID_NIM, "The wheel is greased"),
        Scene::offer(Supper, ID_NIM, NO_ROOM).full_pack(),
        Scene::going(Supper, ID_NIM, EMPTY),
        Scene::ready(Supper, ID_NIM, BROUGHT).with(ItemKind::CookedFish, 3),
        Scene::after(Supper, ID_NIM, LATER),
    ]
}

fn forge() -> Vec<Scene> {
    use QuestId::{Bellows, DeepCut, WardenBlade, WatchMail};
    let marked = |npc, when| {
        Scene::ready(WardenBlade, npc, when)
            .done(&SEAL_ARC)
            .step(WARDEN_MARKED, u32::from(WARDEN_GRADE))
    };
    vec![
        Scene::offer(Bellows, ID_SELA, "The gate has an iron blade"),
        Scene::going(Bellows, ID_SELA, EMPTY),
        Scene::ready(Bellows, ID_SELA, BROUGHT)
            .with(ItemKind::Hide, 3)
            .with(ItemKind::Log, 4),
        Scene::after(Bellows, ID_SELA, LATER),
        Scene::offer(DeepCut, ID_TAM, TOO_GREEN).unready(),
        Scene::offer(DeepCut, ID_TAM, "The bellows is built"),
        Scene::offer(DeepCut, ID_TAM, "You already own the tool").with(ItemKind::Pickaxe, 1),
        Scene::offer(DeepCut, ID_TAM, NO_ROOM).full_pack(),
        Scene::going(DeepCut, ID_TAM, "You have handed in two lumps").step(0, 2),
        Scene::ready(DeepCut, ID_TAM, "You bring some of the coal").with(ItemKind::Coal, 2),
        Scene::ready(DeepCut, ID_TAM, "You bring all of the coal").with(ItemKind::Coal, 6),
        Scene::after(DeepCut, ID_TAM, LATER),
        Scene::after(DeepCut, ID_SELA, "Afterwards, at the forge"),
        Scene::offer(
            WatchMail,
            ID_MARSHAL,
            "The coal is in, and the seal arc is settled",
        )
        .done(&SEAL_ARC),
        Scene::offer(WatchMail, ID_MARSHAL, "The seal arc is waiting too"),
        Scene::going(WatchMail, ID_MARSHAL, EMPTY).done(&SEAL_ARC),
        Scene::ready(WatchMail, ID_MARSHAL, "You carry iron mail")
            .done(&SEAL_ARC)
            .piece(ItemKind::Mail, 1, 1),
        Scene::after(WatchMail, ID_MARSHAL, LATER).done(&SEAL_ARC),
        Scene::offer(WardenBlade, ID_SELA, TOO_GREEN).unready(),
        Scene::offer(WardenBlade, ID_SELA, "The watch has its mail"),
        Scene::going(WardenBlade, ID_SELA, EMPTY),
        Scene::ready(WardenBlade, ID_SELA, "You carry a sound steel blade").piece(
            ItemKind::Blade,
            WARDEN_TIER,
            WARDEN_GRADE,
        ),
        marked(ID_SELA, "Sela has marked the blade"),
        marked(ID_MARSHAL, "You collect the marked blade"),
        marked(ID_MARSHAL, NO_ROOM).full_pack(),
        Scene::after(WardenBlade, ID_SELA, "Afterwards, at the forge"),
        Scene::after(WardenBlade, ID_MARSHAL, "Afterwards, in town").done(&SEAL_ARC),
    ]
}

fn quiet_stone() -> Vec<Scene> {
    use QuestId::{Bones, Stones, Thane, Wake, Ward, Waystone};
    let oss = |scene: Scene| scene.done(&[Stones]);
    vec![
        oss(Scene::offer(Bones, ID_OSS, "The locket is home")),
        oss(Scene::going(Bones, ID_OSS, EMPTY)),
        oss(Scene::ready(Bones, ID_OSS, BROUGHT)).with(ItemKind::Bone, 5),
        oss(Scene::after(Bones, ID_OSS, LATER)),
        Scene::offer(Ward, ID_WILLA, "Oss has laid the bones"),
        Scene::going(Ward, ID_WILLA, EMPTY),
        Scene::ready(Ward, ID_WILLA, BROUGHT)
            .with(ItemKind::Herb, 3)
            .with(ItemKind::Bone, 2),
        Scene::ready(Ward, ID_WILLA, NO_ROOM)
            .with(ItemKind::Herb, 4)
            .with(ItemKind::Bone, 3)
            .full_pack(),
        Scene::after(Ward, ID_WILLA, LATER),
        oss(Scene::after(Ward, ID_OSS, "Afterwards, with Oss")),
        Scene::after(Ward, ID_PELLIN, "The paste is ready but the footing is not")
            .done(&[Waystone]),
        Scene::offer(Wake, ID_PELLIN, "The footing holds and the paste is ready"),
        Scene::going(Wake, ID_PELLIN, "You do not have the paste with you"),
        Scene::going(Wake, ID_PELLIN, "You carry the paste").with(ItemKind::WardPaste, 1),
        Scene::ready(Wake, ID_PELLIN, "The stone has warmed").step(WOKEN, 0),
        Scene::after(Wake, ID_PELLIN, LATER),
        Scene::after(Wake, ID_WILLA, "Afterwards, with Willa"),
        oss(Scene::offer(Thane, ID_OSS, "You are not strong enough yet").unready()),
        oss(Scene::offer(Thane, ID_OSS, "The stone is awake")),
        oss(Scene::going(Thane, ID_OSS, "The Thane still walks")),
        oss(Scene::ready(Thane, ID_OSS, "You carry the ring").step(THANE_DOWN, 0))
            .with(ItemKind::ThaneRing, 1),
        oss(Scene::going(Thane, ID_OSS, "You put the ring in the bank").step(THANE_DOWN, 0))
            .banked(ItemKind::ThaneRing),
        oss(Scene::after(Thane, ID_OSS, "You laid the ring back").step(RING_RETURNED, 0)),
        oss(Scene::after(Thane, ID_OSS, "You kept the ring").step(RING_KEPT, 0)),
        Scene::after(Thane, ID_NED, "You kept the ring, and Ned will buy it")
            .step(RING_KEPT, 0)
            .with(ItemKind::ThaneRing, 1),
    ]
}

fn water() -> Vec<Scene> {
    use QuestId::{Eels, Harvest, Millrace, Smokerack};
    vec![
        Scene::offer(Millrace, ID_HOB, "The wheel is mended and greased"),
        Scene::going(Millrace, ID_HOB, "You have killed one rat").step(0, 1),
        Scene::going(Millrace, ID_HOB, "The rats are dead").step(0, RATS_TO_CLEAR),
        Scene::going(
            Millrace,
            ID_HOB,
            "The rats are dead and you carry four logs",
        )
        .step(0, RATS_TO_CLEAR)
        .with(ItemKind::Log, 4),
        Scene::ready(Millrace, ID_HOB, "The gate is braced").step(WOKEN, RATS_TO_CLEAR),
        Scene::after(Millrace, ID_HOB, LATER),
        Scene::offer(Eels, ID_NIM, TOO_GREEN).unready(),
        Scene::offer(Eels, ID_NIM, "The race is full"),
        Scene::offer(Eels, ID_NIM, "You already own the tool").with(ItemKind::Rod, 1),
        Scene::offer(Eels, ID_NIM, "Your rod is in the bank").banked(ItemKind::Rod),
        Scene::offer(Eels, ID_NIM, NO_ROOM).full_pack(),
        Scene::going(Eels, ID_NIM, "You have a rod but no eels").with(ItemKind::Rod, 1),
        Scene::going(Eels, ID_NIM, "You have no rod"),
        Scene::ready(Eels, ID_NIM, BROUGHT).with(ItemKind::Eel, 4),
        Scene::after(Eels, ID_NIM, LATER),
        Scene::offer(Smokerack, ID_DORR, TOO_GREEN).unready(),
        Scene::offer(Smokerack, ID_DORR, "Nim has the eels"),
        Scene::going(Smokerack, ID_DORR, EMPTY),
        Scene::ready(Smokerack, ID_DORR, BROUGHT)
            .with(ItemKind::Log, 5)
            .with(ItemKind::Hide, 1),
        Scene::after(Smokerack, ID_DORR, LATER),
        Scene::offer(Harvest, ID_HOB, TOO_GREEN).unready(),
        Scene::offer(Harvest, ID_HOB, "The rack is built"),
        Scene::going(Harvest, ID_HOB, EMPTY),
        Scene::ready(Harvest, ID_HOB, BROUGHT)
            .with(ItemKind::SmokedEel, 3)
            .with(ItemKind::CookedFish, 2),
        Scene::after(Harvest, ID_HOB, LATER),
    ]
}

fn bandits_seal() -> Vec<Scene> {
    use QuestId::{Ambush, Carter, Ledger, Letter, Seal, Tally, Thane, WardenBlade};
    let everyone = ASKED_ROWAN | ASKED_NELL | ASKED_ANSEL;
    let carter = |npc, when, step| Scene::ready(Carter, npc, when).step(step, 0);
    let warden = |when, step| {
        Scene::ready(Carter, ID_MARSHAL, when)
            .done(&[WardenBlade])
            .step(step, 0)
    };
    vec![
        Scene::offer(
            Seal,
            ID_MARSHAL,
            "The captain is dead and you kept the seal",
        )
        .with(ItemKind::Seal, 1),
        Scene::offer(Seal, ID_MARSHAL, "Your seal is in the bank").banked(ItemKind::Seal),
        Scene::offer(Seal, ID_MARSHAL, "You have lost the seal"),
        Scene::offer(Seal, ID_MARSHAL, NO_ROOM).full_pack(),
        Scene::going(Seal, ID_MARSHAL, "You have not asked Ned yet").with(ItemKind::Seal, 1),
        Scene::going(Seal, ID_MARSHAL, "You put the seal in the bank").banked(ItemKind::Seal),
        Scene::going(Seal, ID_MARSHAL, "You have no seal to show"),
        Scene::ready(Seal, ID_NED, "You show Ned the mark").with(ItemKind::Seal, 1),
        Scene::ready(Seal, ID_MARSHAL, "Ned has read the mark")
            .step(MARK_READ, 0)
            .with(ItemKind::Seal, 1),
        Scene::after(Seal, ID_MARSHAL, LATER),
        Scene::offer(Ledger, ID_BRAM, "The mark is read and the camp is lit").done(&[Letter]),
        Scene::going(Ledger, ID_BRAM, "You have not found the book"),
        Scene::ready(Ledger, ID_BRAM, "You carry the ledger")
            .step(LEDGER_FOUND, 0)
            .with(ItemKind::Ledger, 1),
        Scene::going(Ledger, ID_BRAM, "You put the ledger in the bank")
            .step(LEDGER_FOUND, 0)
            .banked(ItemKind::Ledger),
        Scene::offer(Tally, ID_MARSHAL, "Bram has read the ledger"),
        Scene::going(Tally, ID_ROWAN, "You ask Rowan"),
        Scene::going(Tally, ID_NELL, "You ask Nell"),
        Scene::going(Tally, ID_ANSEL, "You ask Ansel last").step(0, ASKED_ROWAN | ASKED_NELL),
        Scene::going(Tally, ID_MARSHAL, "Someone is still to be asked").step(0, ASKED_ROWAN),
        Scene::ready(Tally, ID_MARSHAL, "You have asked all three").step(0, everyone),
        Scene::offer(Ambush, ID_MARSHAL, "You are not strong enough yet").unready(),
        Scene::offer(Ambush, ID_MARSHAL, "Ansel is named"),
        Scene::going(Ambush, ID_MARSHAL, "You have not waited on the track"),
        Scene::ready(Ambush, ID_MARSHAL, "You carry Vask's orders")
            .step(ORDERS_HELD, 0)
            .with(ItemKind::Orders, 1),
        Scene::going(Ambush, ID_MARSHAL, "You put the orders in the bank")
            .step(ORDERS_HELD, 0)
            .banked(ItemKind::Orders),
        Scene::offer(Carter, ID_MARSHAL, "The orders are in Ansel's hand"),
        Scene::going(Carter, ID_MARSHAL, "You have not faced Ansel"),
        Scene::going(Carter, ID_ANSEL, "You face Ansel"),
        Scene::going(
            Carter,
            ID_ANSEL,
            "You face Ansel after the Thane's last words",
        )
        .done(&[Thane]),
        carter(ID_MARSHAL, "You turned Ansel in", TURNED_IN),
        carter(ID_MARSHAL, "You let Ansel pay it back", PAID_BACK),
        warden("You turned Ansel in, and you are the warden", TURNED_IN),
        warden(
            "You let Ansel pay it back, and you are the warden",
            PAID_BACK,
        ),
        warden("You are the warden, with no room for the coat", TURNED_IN).full_pack(),
        Scene::after(Carter, ID_ANSEL, "Afterwards, if Ansel is paying it back").step(PAID_BACK, 0),
        Scene::offer(Letter, ID_BRAM, "The camp is lit"),
        Scene::offer(Letter, ID_BRAM, NO_ROOM).full_pack(),
        Scene::going(Letter, ID_BRAM, "You still have the letter").with(ItemKind::Letter, 1),
        Scene::going(Letter, ID_BRAM, "You put the letter in the bank").banked(ItemKind::Letter),
        Scene::going(Letter, ID_TAM, "You hand Tam the letter").with(ItemKind::Letter, 1),
        Scene::ready(Letter, ID_BRAM, "You carry Tam's reply")
            .step(LETTER_ANSWERED, 0)
            .with(ItemKind::Letter, 1),
    ]
}

fn people() -> Vec<Scene> {
    [ID_NED, ID_MAREN, ID_ANSEL, ID_WREN, ID_TAM, ID_DORR]
        .into_iter()
        .map(|npc| Scene::person(npc, "Any time"))
        .collect()
}
