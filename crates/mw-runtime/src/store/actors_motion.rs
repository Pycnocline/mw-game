//! 实体被动游走的纯整数运动推进与确定性哈希辅助。
//!
//! 只推进水平位置。竖直方向归重力结算（`mw_behavior::fall` 或敌怪的受力步）独占，
//! 这里保留竖直速度，不清零也不积分。

use super::actors::ActorRecord;
use mw_coord::Coord;

const TURN_MIN_MS: u64 = 1_000;
const TURN_SPAN_MS: u64 = 2_000;
const DIRS: [(i32, i32, i32); 8] = [
    (1_000, 0, 0),
    (707, 707, 45_000),
    (0, 1_000, 90_000),
    (-707, 707, 135_000),
    (-1_000, 0, 180_000),
    (-707, -707, 225_000),
    (0, -1_000, 270_000),
    (707, -707, 315_000),
];

pub(super) fn advance_actor(
    rec: &mut ActorRecord,
    rem: &mut [i32; 3],
    now_ms: u64,
    end_ms: u64,
    seed: u64,
    speed_mm_s: i32,
) {
    let mut cursor = now_ms;
    while cursor < end_ms {
        if cursor >= rec.next_turn_ms && rec.next_turn_ms < u64::MAX {
            let h = mix64(seed, rec.id, cursor);
            let (dx, dz, yaw) = DIRS[(h as usize) % DIRS.len()];
            let speed = i64::from(speed_mm_s.max(0));
            let vx = (speed * i64::from(dx) / 1_000) as i32;
            let vz = (speed * i64::from(dz) / 1_000) as i32;
            rec.pose.vel_mm_s = [vx, rec.pose.vel_mm_s[1], vz];
            rec.pose.yaw_mdeg = yaw;
            rec.next_turn_ms = cursor.saturating_add(TURN_MIN_MS + (h >> 16) % TURN_SPAN_MS);
        }
        let seg_end = end_ms.min(rec.next_turn_ms);
        let seg_ms = i128::from(seg_end - cursor);
        let [px, _, pz] = &mut rec.pose.pos_mm;
        let [rx, _, rz] = &mut *rem;
        let [vx, _, vz] = rec.pose.vel_mm_s;
        for (pos, vel, carry) in [(px, vx, rx), (pz, vz, rz)] {
            let total = i128::from(vel) * seg_ms + i128::from(*carry);
            *carry = total.rem_euclid(1_000) as i32;
            *pos = (i128::from(*pos) + total.div_euclid(1_000))
                .clamp(i128::from(Coord::MIN), i128::from(Coord::MAX)) as Coord;
        }
        cursor = seg_end;
    }
}

fn mix64(seed: u64, id: u64, time_ms: u64) -> u64 {
    let mut x =
        seed ^ id.wrapping_mul(0x9e37_79b9_7f4a_7c15) ^ time_ms.wrapping_mul(0xbf58_476d_1ce4_e5b9);
    x = (x ^ (x >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
    x = (x ^ (x >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
    x ^ (x >> 31)
}
