//! One-click cross-gateway Multiplayer group creation orchestrator.

use std::collections::{BTreeSet, HashMap};
use std::time::Duration;

use homies_hermes::{DraftMemberInput, GatewayConnection, GatewayHttpClient, RoomMemberInput};
use tokio::time::sleep;
use uuid::Uuid;

use crate::dto_commands::GroupMemberSpec;
use crate::dto_views::GroupCreationProgress;
use crate::error::{CoreError, CoreResult};

const POLL_INTERVAL: Duration = Duration::from_millis(350);
const MAX_LINK_POLLS: usize = 30;
const MAX_START_POLLS: usize = 30;

/// Run 1-click group creation across one or multiple connected gateways.
pub async fn orchestrate_create_group<F>(
    name: &str,
    host_gateway_id: &str,
    members: &[GroupMemberSpec],
    mark_own_fleet: bool,
    gateways: &HashMap<String, (GatewayHttpClient, GatewayConnection, String)>,
    mut on_progress: F,
) -> CoreResult<String>
where
    F: FnMut(GroupCreationProgress),
{
    let clean_name = name.trim();
    if clean_name.is_empty() {
        return Err(CoreError::InvalidCommand(
            "Group name must not be empty".to_string(),
        ));
    }
    if members.len() < 2 || members.len() > 6 {
        return Err(CoreError::InvalidCommand(
            "Groups require between 2 and 6 bot members".to_string(),
        ));
    }

    let (host_http, host_ws, host_label) = gateways.get(host_gateway_id).ok_or_else(|| {
        CoreError::NotFound(format!("host gateway '{host_gateway_id}' is not connected"))
    })?;

    let remote_gateway_ids: Vec<String> = members
        .iter()
        .map(|m| m.gateway_id.clone())
        .filter(|gid| gid != host_gateway_id)
        .collect::<BTreeSet<_>>()
        .into_iter()
        .collect();

    // Fast path: all members reside on the single host gateway -> native groups.create RPC.
    if remote_gateway_ids.is_empty() {
        emit(
            &mut on_progress,
            "Creating local group",
            Some(format!("Creating '{clean_name}' on {host_label}")),
            None,
        );
        let room_id = format!("conduit-{}", Uuid::new_v4());
        let rpc_members: Vec<RoomMemberInput> = members
            .iter()
            .map(|m| RoomMemberInput {
                member_id: Some(m.profile.clone()),
                profile: Some(m.profile.clone()),
                handle: Some(m.handle.clone()),
                display_name: Some(m.display_name.clone()),
                target: None,
            })
            .collect();
        let created = host_ws
            .groups_create(&room_id, clean_name, &rpc_members, None)
            .await?;
        emit(
            &mut on_progress,
            "Ready",
            Some(format!("Created '{}'", created.name)),
            Some(created.room_id.clone()),
        );
        return Ok(created.room_id);
    }

    // Cross-gateway Multiplayer orchestration:
    // 1. Ensure Multiplayer setup is ready on all participating gateways.
    emit(
        &mut on_progress,
        "Checking gateway setup",
        Some("Verifying API server and Multiplayer readiness".to_string()),
        None,
    );
    ensure_setup_ready(host_http, None).await?;
    for rgw_id in &remote_gateway_ids {
        let (r_http, _, r_label) = gateways.get(rgw_id).ok_or_else(|| {
            CoreError::NotFound(format!("target gateway '{rgw_id}' is not connected"))
        })?;
        emit(
            &mut on_progress,
            "Checking gateway setup",
            Some(format!("Checking {r_label}")),
            None,
        );
        for m in members.iter().filter(|m| &m.gateway_id == rgw_id) {
            ensure_setup_ready(r_http, Some(&m.profile)).await?;
        }
    }

    // 2. Ensure verified Links exist between host and every remote gateway.
    let mut host_link_ids: HashMap<String, (String, String, bool)> = HashMap::new();
    for rgw_id in &remote_gateway_ids {
        let (r_http, _, r_label) = &gateways[rgw_id];
        emit(
            &mut on_progress,
            "Linking gateways",
            Some(format!("Ensuring link between {host_label} and {r_label}")),
            None,
        );
        let (host_lid, remote_lid, own_link) =
            ensure_linked_pair(host_http, host_label, r_http, r_label, mark_own_fleet).await?;
        host_link_ids.insert(rgw_id.clone(), (host_lid, remote_lid, own_link));
    }

    // 3. Create room draft on host, auto-bringing own-fleet bots where supported.
    emit(
        &mut on_progress,
        "Starting group room",
        Some(format!(
            "Inviting {} members into '{clean_name}'",
            members.len()
        )),
        None,
    );
    let host_agents: Vec<DraftMemberInput> = members
        .iter()
        .filter(|m| m.gateway_id == host_gateway_id)
        .map(|m| DraftMemberInput {
            profile: m.profile.clone(),
            handle: m.handle.clone(),
            display_name: m.display_name.clone(),
            choices: None,
        })
        .collect();
    let links: Vec<String> = host_link_ids.values().map(|(h, _, _)| h.clone()).collect();
    let mut bring_map: HashMap<String, Vec<String>> = HashMap::new();
    for rgw_id in &remote_gateway_ids {
        let (host_lid, _, own_link) = &host_link_ids[rgw_id];
        if *own_link {
            let profiles: Vec<String> = members
                .iter()
                .filter(|m| &m.gateway_id == rgw_id)
                .map(|m| m.profile.clone())
                .collect();
            bring_map.insert(host_lid.clone(), profiles);
        }
    }

    let host_profile = host_agents.first().map(|a| a.profile.as_str());
    let draft = host_http
        .create_room_draft(
            host_profile,
            clean_name,
            &host_agents,
            &links,
            if bring_map.is_empty() {
                None
            } else {
                Some(&bring_map)
            },
        )
        .await?;
    let room_id = draft.room_id.clone();

    // 4. For any remote gateway without own-link auto-bring, accept the room invite over HTTP.
    for rgw_id in &remote_gateway_ids {
        let (_, remote_lid, own_link) = &host_link_ids[rgw_id];
        if *own_link {
            continue;
        }
        let (r_http, _, r_label) = &gateways[rgw_id];
        emit(
            &mut on_progress,
            "Accepting room invite",
            Some(format!("Joining from {r_label}")),
            Some(room_id.clone()),
        );
        let remote_agents: Vec<DraftMemberInput> = members
            .iter()
            .filter(|m| &m.gateway_id == rgw_id)
            .map(|m| DraftMemberInput {
                profile: m.profile.clone(),
                handle: m.handle.clone(),
                display_name: m.display_name.clone(),
                choices: None,
            })
            .collect();
        accept_invite_when_visible(r_http, remote_lid, &room_id, &remote_agents).await?;
    }

    // 5. Wait for host room to reach started state (or nudge draft start).
    emit(
        &mut on_progress,
        "Finalizing room",
        Some("Waiting for host & peer routes to settle".to_string()),
        Some(room_id.clone()),
    );
    wait_for_room_started(host_http, &room_id).await?;

    emit(
        &mut on_progress,
        "Ready",
        Some(format!("Group '{clean_name}' is live")),
        Some(room_id.clone()),
    );
    Ok(room_id)
}

async fn ensure_setup_ready(http: &GatewayHttpClient, profile: Option<&str>) -> CoreResult<()> {
    let state = http.get_rooms_setup(profile).await?;
    if state.ready {
        return Ok(());
    }
    let after = http.post_rooms_setup(profile, false).await?;
    if !after.ready && !after.blockers.is_empty() {
        return Err(CoreError::InvalidCommand(format!(
            "Gateway Multiplayer setup blocked: {}",
            after.blockers.join("; ")
        )));
    }
    Ok(())
}

/// Find an existing linked pair between A and B or establish one via HTTP invites.
pub async fn ensure_linked_pair(
    http_a: &GatewayHttpClient,
    label_a: &str,
    http_b: &GatewayHttpClient,
    label_b: &str,
    mark_own: bool,
) -> CoreResult<(String, String, bool)> {
    let ident_a = http_a.get_rooms_identity().await?;
    let ident_b = http_b.get_rooms_identity().await?;
    let words_a = ident_a.words.unwrap_or_default();
    let words_b = ident_b.words.unwrap_or_default();

    let links_a = http_a.get_rooms_links().await?;
    let links_b = http_b.get_rooms_links().await?;

    let existing_a = links_a
        .links
        .iter()
        .find(|l| l.status == "linked" && !words_b.is_empty() && l.words == words_b);
    let existing_b = links_b
        .links
        .iter()
        .find(|l| l.status == "linked" && !words_a.is_empty() && l.words == words_a);

    let (link_id_a, link_id_b, mut own_link) = match (existing_a, existing_b) {
        (Some(la), Some(lb)) => (la.id.clone(), lb.id.clone(), la.own_link && lb.own_link),
        _ => {
            let inv = http_a.create_link_invite(label_a).await?;
            let accepted = http_b.accept_link_invite(&inv.url, label_b).await?;
            let lid_b = accepted.id.clone();

            let mut lid_a = String::new();
            let mut both_linked = false;
            for _ in 0..MAX_LINK_POLLS {
                let la = http_a.get_rooms_links().await?;
                let lb = http_b.get_rooms_links().await?;
                let found_a = la
                    .links
                    .iter()
                    .find(|l| l.status == "linked" && !words_b.is_empty() && l.words == words_b)
                    .or_else(|| la.links.iter().find(|l| l.status == "linked"));
                let found_b = lb
                    .links
                    .iter()
                    .find(|l| l.id == lid_b && l.status == "linked");
                if let (Some(a), Some(_)) = (found_a, found_b) {
                    lid_a = a.id.clone();
                    both_linked = true;
                    break;
                }
                sleep(POLL_INTERVAL).await;
            }
            if !both_linked {
                return Err(CoreError::InvalidCommand(format!(
                    "Timed out waiting for link between {label_a} and {label_b}"
                )));
            }
            (lid_a, lid_b, false)
        }
    };

    if mark_own && !own_link {
        let _ = http_a.set_link_own(&link_id_a, true).await?;
        let _ = http_b.set_link_own(&link_id_b, true).await?;
        for _ in 0..15 {
            let la = http_a.get_rooms_links().await?;
            if la.links.iter().any(|l| l.id == link_id_a && l.own_link) {
                own_link = true;
                break;
            }
            sleep(POLL_INTERVAL).await;
        }
    }

    Ok((link_id_a, link_id_b, own_link))
}

async fn accept_invite_when_visible(
    http: &GatewayHttpClient,
    link_id: &str,
    room_id: &str,
    agents: &[DraftMemberInput],
) -> CoreResult<()> {
    for _ in 0..MAX_LINK_POLLS {
        let invites = http.get_rooms_invites().await?;
        if let Some(inv) = invites.iter().find(|i| i.room_id == room_id) {
            let effective_link = if inv.link.is_empty() {
                link_id
            } else {
                inv.link.as_str()
            };
            let _ = http
                .answer_room_invite(effective_link, room_id, agents, false)
                .await?;
            return Ok(());
        }
        sleep(POLL_INTERVAL).await;
    }
    Err(CoreError::InvalidCommand(format!(
        "Timed out waiting for invite for room '{room_id}'"
    )))
}

async fn wait_for_room_started(http: &GatewayHttpClient, room_id: &str) -> CoreResult<()> {
    for attempt in 0..MAX_START_POLLS {
        let drafts = http.get_rooms_drafts().await?;
        if let Some(d) = drafts.iter().find(|d| d.room_id == room_id) {
            if d.status == "started" {
                return Ok(());
            }
            if attempt == 6 {
                let _ = http.start_room_draft(room_id).await;
            }
        }
        sleep(POLL_INTERVAL).await;
    }
    Ok(())
}

fn emit(
    cb: &mut impl FnMut(GroupCreationProgress),
    step: &str,
    detail: Option<String>,
    created_room_id: Option<String>,
) {
    cb(GroupCreationProgress {
        in_progress: step != "Ready",
        step: step.to_string(),
        detail,
        error: None,
        created_room_id,
    });
}
