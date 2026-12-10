//! Multi-gateway waiting-item & room-member collection helpers for `room_aggregator`.

use std::collections::HashMap;

use homies_hermes::{
    AgentEndpoint, Room, RoomCopy, RoomDraft, RoomDriverStatus, RoomInvite, WaitingItemRaw,
    WaitingResponse,
};
use serde_json::{json, Value};

use crate::dto_views::{UnifiedRoomMember, WaitingItemKind, WaitingItemView};
use crate::room_aggregator::{GatewayRawSnapshot, LinkResolution};

pub(crate) fn collect_members(
    host_pair: Option<(&GatewayRawSnapshot, &Room)>,
    draft_pair: Option<(&GatewayRawSnapshot, &RoomDraft)>,
    copy_pair: Option<(&GatewayRawSnapshot, &RoomCopy)>,
    driver_status: Option<&RoomDriverStatus>,
    link_map: &HashMap<(String, String), LinkResolution>,
    push_gw: &mut impl FnMut(&str, &str),
) -> Vec<UnifiedRoomMember> {
    let activity_map: HashMap<&str, &str> = driver_status
        .map(|ds| {
            ds.member_activity
                .iter()
                .map(|a| (a.member_id.as_str(), a.status.as_str()))
                .collect()
        })
        .unwrap_or_default();

    if let Some((host_gw, room)) = host_pair {
        return room
            .members
            .iter()
            .map(|m| {
                let mid = m.member_id.clone().unwrap_or_default();
                let handle = m.handle.clone().unwrap_or_else(|| mid.clone());
                let display_name = m.display_name.clone().unwrap_or_else(|| handle.clone());
                let target_kind = m
                    .target
                    .as_ref()
                    .and_then(|t| t.get("kind"))
                    .and_then(Value::as_str);
                let link_id = m
                    .target
                    .as_ref()
                    .and_then(|t| t.get("link"))
                    .and_then(Value::as_str);
                let is_host = target_kind != Some("peer");
                let (gw_id, gw_label, is_own) = if is_host {
                    (
                        Some(host_gw.gateway_id.clone()),
                        Some(host_gw.display_name.clone()),
                        true,
                    )
                } else if let Some(lid) = link_id {
                    if let Some(res) = link_map.get(&(host_gw.gateway_id.clone(), lid.to_string()))
                    {
                        if let Some(pid) = &res.peer_gateway_id {
                            push_gw(pid, &res.peer_label);
                        }
                        (
                            res.peer_gateway_id.clone(),
                            Some(res.peer_label.clone()),
                            res.own_link,
                        )
                    } else {
                        (None, Some(lid.to_string()), false)
                    }
                } else {
                    (None, None, false)
                };

                UnifiedRoomMember {
                    member_id: mid.clone(),
                    handle,
                    display_name,
                    profile: m.profile.clone(),
                    gateway_id: gw_id,
                    gateway_label: gw_label,
                    is_host_member: is_host,
                    is_own_gateway: is_own,
                    status: "in".to_string(),
                    activity_status: activity_map.get(mid.as_str()).map(|s| (*s).to_string()),
                    takes_part: None,
                    tools_tier: None,
                    daily_limit: None,
                }
            })
            .collect();
    }

    if let Some((copy_gw, copy)) = copy_pair {
        return copy
            .members
            .iter()
            .map(|val| parse_json_member(val, &copy_gw.gateway_id, &copy_gw.display_name, false))
            .collect();
    }

    if let Some((draft_gw, draft)) = draft_pair {
        return draft
            .members
            .iter()
            .map(|val| parse_json_member(val, &draft_gw.gateway_id, &draft_gw.display_name, true))
            .collect();
    }

    Vec::new()
}

fn parse_json_member(
    val: &Value,
    fallback_gw_id: &str,
    fallback_gw_label: &str,
    is_host_default: bool,
) -> UnifiedRoomMember {
    let mid = val
        .get("member_id")
        .or_else(|| val.get("id"))
        .and_then(Value::as_str)
        .unwrap_or_default()
        .to_string();
    let handle = val
        .get("handle")
        .and_then(Value::as_str)
        .unwrap_or(&mid)
        .to_string();
    let display_name = val
        .get("display_name")
        .or_else(|| val.get("name"))
        .and_then(Value::as_str)
        .unwrap_or(&handle)
        .to_string();
    let profile = val
        .get("profile")
        .and_then(Value::as_str)
        .map(str::to_string);
    let status = val
        .get("status")
        .and_then(Value::as_str)
        .unwrap_or("in")
        .to_string();
    let link = val.get("link").and_then(Value::as_str);
    UnifiedRoomMember {
        member_id: mid,
        handle,
        display_name,
        profile,
        gateway_id: if link.is_none() && is_host_default {
            Some(fallback_gw_id.to_string())
        } else {
            None
        },
        gateway_label: link
            .map(str::to_string)
            .or_else(|| Some(fallback_gw_label.to_string())),
        is_host_member: link.is_none() && is_host_default,
        is_own_gateway: false,
        status,
        activity_status: None,
        takes_part: None,
        tools_tier: None,
        daily_limit: None,
    }
}

#[allow(clippy::too_many_arguments)]
pub(crate) fn collect_waiting_items(
    room_id: &str,
    room_name: &str,
    conv_id: &str,
    host_pair: Option<(&GatewayRawSnapshot, &Room)>,
    driver_status: Option<&RoomDriverStatus>,
    copies: &[(&GatewayRawSnapshot, &RoomCopy)],
    invites: &[(&GatewayRawSnapshot, &RoomInvite)],
    out: &mut Vec<WaitingItemView>,
) {
    if let (Some((host_gw, _)), Some(ds)) = (host_pair, driver_status) {
        for act in &ds.pending_actions {
            let kind_str = act.get("kind").and_then(Value::as_str).unwrap_or_default();
            let member_id = act
                .get("member_id")
                .and_then(Value::as_str)
                .unwrap_or_default()
                .to_string();
            let task_id = act
                .get("task_id")
                .and_then(Value::as_str)
                .unwrap_or_default()
                .to_string();
            let req_id = act
                .get("request_id")
                .and_then(Value::as_str)
                .unwrap_or(&task_id)
                .to_string();
            match kind_str {
                "approval" => {
                    out.push(WaitingItemView {
                        id: format!("room-host-appr:{}:{room_id}:{req_id}", host_gw.gateway_id),
                        kind: WaitingItemKind::RoomApproval,
                        gateway_id: host_gw.gateway_id.clone(),
                        gateway_label: host_gw.display_name.clone(),
                        conversation_id: Some(conv_id.to_string()),
                        room_id: Some(room_id.to_string()),
                        session_id: act
                            .get("session_id")
                            .and_then(Value::as_str)
                            .map(str::to_string),
                        agent_label: member_id,
                        title: format!("Approval in {room_name}"),
                        detail: act
                            .get("description")
                            .and_then(Value::as_str)
                            .unwrap_or("Approve tool execution")
                            .to_string(),
                        command: act
                            .get("command")
                            .and_then(Value::as_str)
                            .map(str::to_string),
                        options: vec!["once".to_string(), "deny".to_string()],
                        metadata: act.clone(),
                    });
                }
                "retry" | "discard" => {
                    let kind = if kind_str == "retry" {
                        WaitingItemKind::RoomRetry
                    } else {
                        WaitingItemKind::RoomDiscard
                    };
                    out.push(WaitingItemView {
                        id: format!("room-{kind_str}:{}:{room_id}:{task_id}", host_gw.gateway_id),
                        kind,
                        gateway_id: host_gw.gateway_id.clone(),
                        gateway_label: host_gw.display_name.clone(),
                        conversation_id: Some(conv_id.to_string()),
                        room_id: Some(room_id.to_string()),
                        session_id: None,
                        agent_label: member_id,
                        title: format!(
                            "{} needed in {room_name}",
                            if kind_str == "retry" {
                                "Retry"
                            } else {
                                "Discard"
                            }
                        ),
                        detail: format!("Task {task_id} paused"),
                        command: None,
                        options: vec![kind_str.to_string()],
                        metadata: act.clone(),
                    });
                }
                _ => {}
            }
        }
    }

    for (copy_gw, _) in copies {
        for appr in &copy_gw.room_approvals {
            if appr.room_id != room_id {
                continue;
            }
            out.push(WaitingItemView {
                id: format!(
                    "room-copy-appr:{}:{room_id}:{}",
                    copy_gw.gateway_id, appr.request_id
                ),
                kind: WaitingItemKind::RoomApproval,
                gateway_id: copy_gw.gateway_id.clone(),
                gateway_label: copy_gw.display_name.clone(),
                conversation_id: Some(conv_id.to_string()),
                room_id: Some(room_id.to_string()),
                session_id: appr.session_key.clone(),
                agent_label: appr.agent.clone(),
                title: format!("Member approval in {room_name}"),
                detail: appr.description.clone(),
                command: if appr.command.is_empty() {
                    None
                } else {
                    Some(appr.command.clone())
                },
                options: if appr.choices.is_empty() {
                    vec!["once".to_string(), "deny".to_string()]
                } else {
                    appr.choices.clone()
                },
                metadata: json!({
                    "run_id": appr.run_id,
                    "request_id": appr.request_id,
                    "source": "room_copy_approval",
                }),
            });
        }
    }

    for (inv_gw, inv) in invites {
        if inv.status != "waiting" || inv.removed {
            continue;
        }
        out.push(WaitingItemView {
            id: format!("room-invite:{}:{}:{room_id}", inv_gw.gateway_id, inv.link),
            kind: WaitingItemKind::RoomInvite,
            gateway_id: inv_gw.gateway_id.clone(),
            gateway_label: inv_gw.display_name.clone(),
            conversation_id: Some(conv_id.to_string()),
            room_id: Some(room_id.to_string()),
            session_id: None,
            agent_label: inv.from.clone(),
            title: format!("Group invite: {}", inv.name),
            detail: format!("From {} on {}", inv.from, inv_gw.display_name),
            command: None,
            options: vec!["join".to_string(), "decline".to_string()],
            metadata: json!({
                "link": inv.link,
                "room_id": inv.room_id,
                "just_me_offered": inv.just_me_offered,
            }),
        });
    }
}

pub(crate) fn collect_direct_waiting(
    ep: &AgentEndpoint,
    wr: &WaitingResponse,
    out: &mut Vec<WaitingItemView>,
) {
    for appr in &wr.approvals {
        push_waiting_raw(ep, WaitingItemKind::Approval, "Approval needed", appr, out);
    }
    for clar in &wr.clarify {
        push_waiting_raw(
            ep,
            WaitingItemKind::Clarify,
            "Clarification needed",
            clar,
            out,
        );
    }
    for q in &wr.questions {
        push_waiting_raw(ep, WaitingItemKind::Clarify, "Question", q, out);
    }
}

fn push_waiting_raw(
    ep: &AgentEndpoint,
    kind: WaitingItemKind,
    fallback_title: &str,
    raw: &WaitingItemRaw,
    out: &mut Vec<WaitingItemView>,
) {
    let sid = raw.session_id.clone();
    let conv_id = sid.as_deref().map(|s| format!("dm:{}:{s}", ep.id));
    let req_id = raw
        .request_id
        .clone()
        .or_else(|| raw.id.clone())
        .unwrap_or_else(|| "req".to_string());
    let detail = raw
        .prompt
        .clone()
        .or_else(|| raw.question.clone())
        .or_else(|| raw.command.clone())
        .unwrap_or_default();
    let options = raw
        .options
        .iter()
        .filter_map(|v| {
            v.as_str()
                .map(str::to_string)
                .or_else(|| v.get("label").and_then(|l| l.as_str()).map(str::to_string))
        })
        .collect::<Vec<_>>();

    out.push(WaitingItemView {
        id: format!("direct:{}:{req_id}", ep.id),
        kind,
        gateway_id: ep.id.clone(),
        gateway_label: ep.display_name.clone(),
        conversation_id: conv_id,
        room_id: None,
        session_id: sid,
        agent_label: ep.display_name.clone(),
        title: raw
            .title
            .clone()
            .unwrap_or_else(|| fallback_title.to_string()),
        detail,
        command: raw.command.clone(),
        options: if options.is_empty() && kind == WaitingItemKind::Approval {
            vec!["once".to_string(), "deny".to_string()]
        } else {
            options
        },
        metadata: serde_json::to_value(raw).unwrap_or_default(),
    });
}
