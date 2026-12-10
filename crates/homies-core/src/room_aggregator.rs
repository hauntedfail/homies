//! Pure multi-gateway room deduplication and transport selection.

use std::collections::{BTreeSet, HashMap};

use homies_hermes::{
    ConduitLink, GroupsStateResult, ProfileInfo, Room, RoomApprovalItem, RoomCopy, RoomDraft,
    RoomInvite,
};

use crate::dto_views::{RoomTransportKind, UnifiedRoomMember, WaitingItemView};
use crate::room_waiting::{collect_members, collect_waiting_items};

#[derive(Debug, Clone, Default)]
pub struct GatewayRawSnapshot {
    pub gateway_id: String,
    pub display_name: String,
    pub authority_gateway_id: Option<String>,
    pub identity_words: Vec<String>,
    pub links: Vec<ConduitLink>,
    pub profiles: Vec<ProfileInfo>,
    pub hosted_rooms: Vec<Room>,
    pub room_states: HashMap<String, GroupsStateResult>,
    pub drafts: Vec<RoomDraft>,
    pub copies: Vec<RoomCopy>,
    pub copy_authorities: HashMap<String, String>,
    pub invites: Vec<RoomInvite>,
    pub room_approvals: Vec<RoomApprovalItem>,
}

#[derive(Debug, Clone)]
pub struct UnifiedRoomState {
    pub key: String,
    pub room_id: String,
    pub name: String,
    pub authority_gateway_id: Option<String>,
    pub transport: RoomTransportKind,
    pub primary_gateway_id: String,
    pub host_gateway_id: Option<String>,
    pub copy_gateway_id: Option<String>,
    pub copy_link_id: Option<String>,
    pub participating_gateway_ids: Vec<String>,
    pub gateway_labels: Vec<String>,
    pub subject_mismatch_notice: Option<String>,
    pub is_own_fleet: bool,
    pub members: Vec<UnifiedRoomMember>,
    pub working: bool,
    pub blocked: bool,
    pub latest_seq: i64,
    pub updated_at: i64,
    pub disbanded: bool,
}

#[derive(Debug, Clone)]
pub(crate) struct LinkResolution {
    pub peer_gateway_id: Option<String>,
    pub peer_label: String,
    pub own_link: bool,
}

#[derive(Default)]
struct RoomBucket<'a> {
    room_id: String,
    authority_gateway_id: Option<String>,
    hosted: Vec<(&'a GatewayRawSnapshot, &'a Room)>,
    drafts: Vec<(&'a GatewayRawSnapshot, &'a RoomDraft)>,
    copies: Vec<(&'a GatewayRawSnapshot, &'a RoomCopy)>,
    invites: Vec<(&'a GatewayRawSnapshot, &'a RoomInvite)>,
}

/// Aggregate raw room data across all gateways into deduplicated unified rooms + waiting items.
pub fn aggregate_rooms(
    snapshots: &[GatewayRawSnapshot],
) -> (Vec<UnifiedRoomState>, Vec<WaitingItemView>) {
    let words_to_gw: HashMap<String, (&str, &str)> = snapshots
        .iter()
        .filter(|s| !s.identity_words.is_empty())
        .map(|s| {
            (
                s.identity_words.join(" ").to_ascii_lowercase(),
                (s.gateway_id.as_str(), s.display_name.as_str()),
            )
        })
        .collect();

    let mut link_map: HashMap<(String, String), LinkResolution> = HashMap::new();
    for snap in snapshots {
        for link in &snap.links {
            let key_words = link.words.join(" ").to_ascii_lowercase();
            let resolved = words_to_gw.get(&key_words);
            link_map.insert(
                (snap.gateway_id.clone(), link.id.clone()),
                LinkResolution {
                    peer_gateway_id: resolved.map(|(id, _)| (*id).to_string()),
                    peer_label: resolved
                        .map(|(_, label)| (*label).to_string())
                        .unwrap_or_else(|| link.name.clone()),
                    own_link: link.own_link,
                },
            );
        }
    }

    let mut buckets: HashMap<String, RoomBucket<'_>> = HashMap::new();
    for snap in snapshots {
        for room in &snap.hosted_rooms {
            if room.disbanded_at.is_some() {
                continue;
            }
            let key =
                canonical_bucket_key(&room.room_id, Some(&room.authority_gateway_id), snapshots);
            let entry = buckets.entry(key).or_default();
            entry.room_id = room.room_id.clone();
            if !room.authority_gateway_id.is_empty() {
                entry.authority_gateway_id = Some(room.authority_gateway_id.clone());
            }
            entry.hosted.push((snap, room));
        }
        for draft in &snap.drafts {
            if draft.ended_at.is_some() || draft.status == "cancelled" || draft.status == "ended" {
                continue;
            }
            let auth = draft
                .home_install_id
                .as_deref()
                .or(snap.authority_gateway_id.as_deref());
            let key = canonical_bucket_key(&draft.room_id, auth, snapshots);
            let entry = buckets.entry(key).or_default();
            entry.room_id = draft.room_id.clone();
            if entry.authority_gateway_id.is_none() {
                entry.authority_gateway_id = auth.map(str::to_string);
            }
            entry.drafts.push((snap, draft));
        }
        for copy in &snap.copies {
            if copy.ended_at.is_some() || copy.state.ended || copy.status == "ended" {
                continue;
            }
            let auth = snap.copy_authorities.get(&copy.room_id).map(String::as_str);
            let key = canonical_bucket_key(&copy.room_id, auth, snapshots);
            let entry = buckets.entry(key).or_default();
            entry.room_id = copy.room_id.clone();
            if entry.authority_gateway_id.is_none() {
                entry.authority_gateway_id = auth.map(str::to_string);
            }
            entry.copies.push((snap, copy));
        }
        for inv in &snap.invites {
            if inv.removed || inv.status == "declined" || inv.status == "cancelled" {
                continue;
            }
            let key = canonical_bucket_key(&inv.room_id, None, snapshots);
            let entry = buckets.entry(key).or_default();
            entry.room_id = inv.room_id.clone();
            entry.invites.push((snap, inv));
        }
    }

    let mut rooms = Vec::with_capacity(buckets.len());
    let mut waiting = Vec::new();
    for (bucket_key, bucket) in buckets {
        rooms.push(build_unified_room(
            &bucket_key,
            &bucket,
            &link_map,
            &mut waiting,
        ));
    }

    rooms.sort_by(|a, b| {
        b.updated_at
            .cmp(&a.updated_at)
            .then_with(|| a.room_id.cmp(&b.room_id))
    });
    (rooms, waiting)
}

fn canonical_bucket_key(
    room_id: &str,
    auth_id: Option<&str>,
    snapshots: &[GatewayRawSnapshot],
) -> String {
    if let Some(auth) = auth_id.filter(|s| !s.is_empty()) {
        return format!("{auth}::{room_id}");
    }
    for s in snapshots {
        if let Some(r) = s.hosted_rooms.iter().find(|r| r.room_id == room_id) {
            if !r.authority_gateway_id.is_empty() {
                return format!("{}::{room_id}", r.authority_gateway_id);
            }
        }
        if let Some(auth) = s.copy_authorities.get(room_id) {
            return format!("{auth}::{room_id}");
        }
        if let Some(d) = s.drafts.iter().find(|d| d.room_id == room_id) {
            if let Some(h) = d.home_install_id.as_deref().filter(|v| !v.is_empty()) {
                return format!("{h}::{room_id}");
            }
        }
    }
    room_id.to_string()
}

fn build_unified_room(
    bucket_key: &str,
    bucket: &RoomBucket<'_>,
    link_map: &HashMap<(String, String), LinkResolution>,
    waiting: &mut Vec<WaitingItemView>,
) -> UnifiedRoomState {
    let host_pair = bucket.hosted.first().copied();
    let draft_pair = bucket.drafts.first().copied();
    let copy_pair = bucket.copies.first().copied();
    let invite_pair = bucket.invites.first().copied();

    let (transport, primary_gateway_id) = if let Some((gw, _)) = host_pair {
        (RoomTransportKind::HostRpc, gw.gateway_id.clone())
    } else if let Some((gw, _)) = copy_pair {
        (RoomTransportKind::MemberCopy, gw.gateway_id.clone())
    } else if let Some((gw, _)) = draft_pair {
        (RoomTransportKind::DraftOnly, gw.gateway_id.clone())
    } else if let Some((gw, _)) = invite_pair {
        (RoomTransportKind::InvitePending, gw.gateway_id.clone())
    } else {
        (RoomTransportKind::DraftOnly, String::new())
    };

    let host_gateway_id = host_pair
        .map(|(gw, _)| gw.gateway_id.clone())
        .or_else(|| draft_pair.map(|(gw, _)| gw.gateway_id.clone()));
    let copy_gateway_id = copy_pair.map(|(gw, _)| gw.gateway_id.clone());
    let copy_link_id = copy_pair.map(|(_, c)| c.link.clone());

    let subject_mismatch_notice = if host_pair.is_none() {
        match (draft_pair, copy_pair) {
            (Some((dgw, d)), Some((cgw, _))) if d.status == "started" => Some(format!(
                "Hosted on {} under a different login subject; Homies is syncing live via {} bridge.",
                dgw.display_name, cgw.display_name
            )),
            (Some((dgw, d)), None) if d.status == "started" => Some(format!(
                "Started on {} under another session/owner (not in groups.list). Connect a peer gateway in this group to bridge it live, or create a new group.",
                dgw.display_name
            )),
            _ => None,
        }
    } else {
        None
    };

    let name = host_pair
        .map(|(_, r)| r.name.clone())
        .or_else(|| copy_pair.map(|(_, c)| c.name.clone()))
        .or_else(|| draft_pair.map(|(_, d)| d.name.clone()))
        .or_else(|| invite_pair.map(|(_, i)| i.name.clone()))
        .unwrap_or_else(|| bucket.room_id.clone());

    let mut participating_gws = BTreeSet::new();
    let mut labels = Vec::new();
    let mut seen_labels = BTreeSet::new();
    let mut push_gw = |gw_id: &str, label: &str| {
        participating_gws.insert(gw_id.to_string());
        if seen_labels.insert(label.to_string()) {
            labels.push(label.to_string());
        }
    };

    for (gw, _) in &bucket.hosted {
        push_gw(&gw.gateway_id, &gw.display_name);
    }
    for (gw, _) in &bucket.drafts {
        push_gw(&gw.gateway_id, &gw.display_name);
    }
    for (gw, _) in &bucket.copies {
        push_gw(&gw.gateway_id, &gw.display_name);
    }
    for (gw, _) in &bucket.invites {
        push_gw(&gw.gateway_id, &gw.display_name);
    }

    let driver_status = host_pair.and_then(|(gw, r)| {
        gw.room_states
            .get(&r.room_id)
            .and_then(|st| st.driver_status.as_ref())
    });

    let members = collect_members(
        host_pair,
        draft_pair,
        copy_pair,
        driver_status,
        link_map,
        &mut push_gw,
    );

    let is_own_fleet = if let Some((gw, d)) = draft_pair {
        !d.links.is_empty()
            && d.links.iter().all(|lid| {
                link_map
                    .get(&(gw.gateway_id.clone(), lid.clone()))
                    .is_some_and(|r| r.own_link)
            })
    } else if let Some((gw, c)) = copy_pair {
        link_map
            .get(&(gw.gateway_id.clone(), c.link.clone()))
            .is_some_and(|r| r.own_link)
    } else {
        true
    };

    let working =
        driver_status.is_some_and(|d| d.working) || copy_pair.is_some_and(|(_, c)| c.state.working);
    let blocked = driver_status.is_some_and(|d| d.blocked);
    let latest_seq = host_pair
        .and_then(|(_, r)| r.latest_seq)
        .or_else(|| copy_pair.map(|(_, c)| c.latest_seq.max(c.last_seq)))
        .unwrap_or(0);
    let updated_at = host_pair
        .map(|(_, r)| r.updated_at as i64)
        .or_else(|| copy_pair.map(|(_, c)| c.updated_at as i64))
        .or_else(|| draft_pair.map(|(_, d)| d.started_at.unwrap_or(d.created_at) as i64))
        .unwrap_or(0);

    let conv_id = format!("room:{}", bucket.room_id);
    collect_waiting_items(
        &bucket.room_id,
        &name,
        &conv_id,
        host_pair,
        driver_status,
        &bucket.copies,
        &bucket.invites,
        waiting,
    );

    UnifiedRoomState {
        key: bucket_key.to_string(),
        room_id: bucket.room_id.clone(),
        name,
        authority_gateway_id: bucket.authority_gateway_id.clone(),
        transport,
        primary_gateway_id,
        host_gateway_id,
        copy_gateway_id,
        copy_link_id,
        participating_gateway_ids: participating_gws.into_iter().collect(),
        gateway_labels: labels,
        subject_mismatch_notice,
        is_own_fleet,
        members,
        working,
        blocked,
        latest_seq,
        updated_at,
        disbanded: false,
    }
}
