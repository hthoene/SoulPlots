use std::sync::Arc;

use souledit_core::clipboard::{Clipboard, Filter, HeldClipboard, PastedEntities};
use souledit_core::common::section::{BlockSet, SectionContent};
use souledit_core::common::state::{DataVersion, StateId};
use souledit_core::common::tables::Tables;
use souledit_core::op::EntityOperation as _;
use souledit_core::upgrade::{RecordKind, Refused, Upgrade, UpgradeRoom, Upgraders};
use soulkit::message::Message;
use soulkit::testing::{Rng, folder};

use super::*;
use crate::blank::{clip, tables, tables_of};

/// All blocks with their data, and where the beings are.
fn content(clip: &Arc<Clipboard>, tables: &Tables) -> (Vec<(StateId, bool)>, Vec<[f64; 3]>) {
    let held = HeldClipboard::new(Arc::clone(clip));
    let tile = held.tile(&tables.states, Filter::default());
    let [x, y, z] = tile.size().map(|size| usize::try_from(size).unwrap());
    let mut all = Vec::new();
    for height in 0..y {
        let mut new = SectionContent::keep(0);
        let step: [i32; 16] = std::array::from_fn(|at| i32::try_from(at).unwrap());
        let set: BlockSet = soulkit::pos::BlockIndex::all()
            .take(256)
            .filter(|block| block.get() % 16 < x && block.get() / 16 < z)
            .collect();
        let from = [step, [i32::try_from(height).unwrap(); 16], step];
        tile.fill(&from, &set, &mut new).unwrap();
        all.extend(set.iter().map(|block| {
            let has_data = new
                .block_entities
                .iter()
                .any(|entity| entity.block == block);
            (new.blocks.get(block), has_data)
        }));
    }
    let mut beings = PastedEntities {
        at: clip.origin(),
        bounds: clip.bounds(),
        held,
        most: 9,
        seed: 1,
    };
    let corner = clip.bounds().min();
    let by = [corner.x, corner.y, corner.z].map(f64::from);
    let beings = beings.added().unwrap();
    let place = |pos: [f64; 3]| std::array::from_fn(|axis| pos[axis] - by[axis]);
    (
        all,
        beings.into_iter().map(|being| place(being.pos)).collect(),
    )
}

/// Takes everything over but beings.
#[derive(Debug)]
struct NoBeings(Tables);

impl Upgrade for NoBeings {
    fn state(&self, _: DataVersion, text: &str) -> Option<StateId> {
        self.0.states.parse(text).ok()
    }

    fn biome(&self, _: DataVersion, name: &str) -> Option<String> {
        Some(name.to_owned())
    }

    fn record(&self, kind: RecordKind, _: DataVersion, nbt: &[u8]) -> Option<Vec<u8>> {
        (kind == RecordKind::BlockEntity).then(|| nbt.to_vec())
    }

    fn chunk(&self, _: DataVersion, _: &str, _: &[u8]) -> Result<Vec<u8>, Refused> {
        Err(Refused::Denied)
    }

    fn helpers(&self) -> usize {
        0
    }

    fn help(&self, _: Box<dyn FnMut() -> bool + Send>) {}

    fn rest(&self) {}
}

fn upgraders() -> Upgraders {
    let room = Arc::new(UpgradeRoom::default());
    room.limit(1 << 20);
    Upgraders {
        by: Arc::new(NoBeings(tables())),
        workers: 1,
        room,
    }
}

#[test]
fn a_file_of_an_older_version_is_upgraded() {
    let (old, now) = (tables_of(DataVersion(3000)), tables());
    let written = clip([5, 3, 9], &mut Rng::new(126), Some([1.5, 1.0, 1.5]));
    let path = folder("schematic-old").join("a.schem");
    save(&path, &written, &old, 0).unwrap();
    let read = load(&path, &now, 1 << 20, &upgraders()).unwrap();
    let losses = Losses {
        unknown: 0,
        not_upgraded: 1,
    };
    assert_eq!(read.losses, losses);
    let (blocks, beings) = content(&read.clip, &now);
    assert_eq!(blocks, content(&written, &now).0);
    assert_eq!(beings.len(), 0);
}

#[test]
fn a_file_brings_back_what_was_written() {
    let tables = tables();
    let folder = folder("schematic");
    let mut random = Rng::new(125);
    let written = clip([5, 3, 9], &mut random, Some([1.5, 1.0, 1.5]));
    let path = Name::parse("a/b").unwrap().written().below(&folder);
    save(&path, &written, &tables, 0).unwrap();
    save(&path, &written, &tables, 0).unwrap();
    let read = load(&path, &tables, 1 << 20, &upgraders()).unwrap();
    assert_eq!(read.losses, Losses::default());
    let content = |clip| content(clip, &tables);
    assert_eq!(content(&read.clip), content(&written));
    assert_eq!(content(&read.clip).1.len(), 1);
    let files = path.parent().unwrap().read_dir().unwrap().count();
    assert_eq!(files, 1, "nothing stays beside it");
    let error = load(&path, &tables, 100, &upgraders()).unwrap_err();
    assert_eq!(explain(&error), Message::new("file.large"));
}

#[test]
fn files_are_found_by_their_names() {
    let folder = folder("schematic-names");
    assert_eq!(Name::all(&folder.join("none")).unwrap(), []);
    for name in [
        "b.schem",
        "a.nbt",
        "c/d.schem",
        "notes.txt",
        ".hidden.schem",
    ] {
        let path = folder.join(name);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, "").unwrap();
    }
    let roads = road_file("Plot World", "sideroad").below(&folder);
    std::fs::create_dir_all(roads.parent().unwrap()).unwrap();
    std::fs::write(roads, "").unwrap();
    let all = Name::all(&folder).unwrap();
    let all: Vec<_> = all.iter().map(Name::text).collect();
    assert_eq!(all, ["a.nbt", "b.schem", "c/d.schem"]);
    let find = |name: &str| Some(Name::parse(name).unwrap().find(&folder)?.text().to_owned());
    assert_eq!(find("a").unwrap(), "a.nbt");
    assert_eq!(find("c/d.SCHEM"), None);
    assert_eq!(find("c/d").unwrap(), "c/d.schem");
    assert_eq!(find("notes.txt"), None);
}

#[test]
fn no_name_leads_out_of_the_folder() {
    for fine in [
        "house",
        "my house",
        "a/b/c.schem",
        "world-1;-2-Anna",
        "com10",
    ] {
        assert_eq!(Name::parse(fine).unwrap().text(), fine);
    }
    for bad in [
        "",
        "/etc",
        "a//b",
        "a/",
        "..",
        "../a",
        "a/../b",
        "a/.",
        "C:\\x",
        "a\\b",
        "a:b",
        "a\0",
        "a.",
        " a",
        "con",
        "a/NUL.schem",
        "lpt¹",
        "a*",
        "1/2/3/4/5/6/7/8/9",
    ] {
        assert!(Name::parse(bad).is_err(), "{bad:?}");
        let made = Name::of(bad);
        assert!(
            !made.text().contains('/') && Name::parse(made.text()).is_ok(),
            "{bad:?}"
        );
    }
    assert!(Name::parse(&"a".repeat(201)).is_err());
    assert!(Name::parse(Name::of(&"ä".repeat(201)).text()).is_ok());
}
