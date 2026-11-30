//! Rescuing a citizen who is stranded in another land region.
//!
//! A walk with water or mountain at either end may cross any water or mountain on the map
//! (`pathfind::request`) and nothing checks which land region it ends in, so a citizen can end up
//! on land cut off from his home. From there every walk back is refused over the region test, and
//! he stands still until he starves or freezes.
//!
//! Deviation: the original has no rescue. A citizen is stranded when he stands on land of a region
//! other than the one his anchor (home, else the home he lost, else a storage building) is in, and
//! since he entered his region a walk to that anchor's region was refused. He then walks to the
//! anchor with water and mountain allowed on the way, as the original already lets any walk with
//! a water end do. A citizen whose home lies in his own region is never rescued. Not applied in a
//! `--vanilla` run.

use crate::pathfind::{WALKABLE, WATER};

/// The pass flags of the rescue walk: land, and the water and mountain types a walk may cross.
pub const WADE: u32 = WALKABLE | WATER;

/// Is a citizen in region `here`, whose anchor lies in region `anchor` and whose latest refused
/// walk went from one region to another (`refused`), stranded? Regions are 0 on ground that has
/// none.
pub fn is_stranded(retail: bool, here: u16, anchor: u16, refused: Option<(u16, u16)>) -> bool {
    !retail && here != 0 && anchor != 0 && here != anchor && refused == Some((here, anchor))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_citizen_is_stranded_after_a_refused_walk_toward_his_anchor() {
        assert!(is_stranded(false, 2, 1, Some((2, 1))));
    }

    #[test]
    fn nothing_is_a_rescue_in_a_vanilla_run_or_without_a_refusal() {
        assert!(!is_stranded(true, 2, 1, Some((2, 1))), "vanilla");
        assert!(!is_stranded(false, 2, 1, None), "never refused");
    }

    #[test]
    fn a_refusal_toward_another_region_does_not_count() {
        // refused going to region 3, but the anchor is in region 1
        assert!(!is_stranded(false, 2, 1, Some((2, 3))));
        // refused from region 4, he now stands in region 2
        assert!(!is_stranded(false, 2, 1, Some((4, 1))));
    }

    #[test]
    fn a_citizen_living_in_his_own_region_is_never_rescued() {
        assert!(!is_stranded(false, 2, 2, Some((2, 2))));
    }

    #[test]
    fn ground_without_a_region_is_never_stranded() {
        assert!(!is_stranded(false, 0, 1, Some((0, 1))));
        assert!(!is_stranded(false, 2, 0, Some((2, 0))));
    }

    #[test]
    fn the_rescue_walk_may_cross_water_and_mountain() {
        assert_eq!(WADE, 0xe1f | 0x1e0);
    }
}
