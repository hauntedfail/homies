//! Multiplayer group actions, waiting-card resolution, and subagent inspection.

use std::collections::HashMap;

use homies_hermes::{DraftMemberInput, GatewayConnection, GatewayHttpClient};
use serde_json::{json, Value};
use uuid::Uuid;

use crate::dto_commands::{CoreEvent, GroupMemberSpec};
use crate::dto_views::{GroupCreationProgress, RoomTransportKind, WaitingItemKind};
use crate::engine::HomiesEngine;
use crate::engine_config::norm_opt;
use crate::error::{CoreError, CoreResult};
use crate::group_orchestrator::orchestrate_create_group;
use crate::room_aggregator::UnifiedRoomState;
use crate::waiting_answers::{answer_error, answer_message, answer_status};

impl HomiesEngine {
    pub(crate) async fn create_group(
        &self,
        name: &str,
        host_gateway_id: &str,
        members: &[GroupMemberSpec],
        mark_own_fleet: bool,
    ) -> CoreResult<()> {
        let gw_map: HashMap<String, (GatewayHttpClient, GatewayConnection, String)> = {
            let conns = self.connections.lock().await;
            conns
                .iter()
                .map(|(k, v)| {
                    (
                        k.clone(),
                        (v.http.clone(), v.ws.clone(), v.display_name.clone()),
                    )
                })
                .collect()
        };

        let result = orchestrate_create_group(
            name,
            host_gateway_id,
            members,
            mark_own_fleet,
            &gw_map,
            |progress| {
                if let Ok(mut st) = self.state.try_write() {
                    st.group_creation = progress.clone();
                }
                self.emit(CoreEvent::GroupCreationUpdated { progress });
            },
        )
        .await;

        match result {
            Ok(room_id) => {
                let _ = self.sync_one_gateway(host_gateway_id).await;
                for m in members {
                    if m.gateway_id != host_gateway_id {
                        let _ = self.sync_one_gateway(&m.gateway_id).await;
                    }
                }
                let conv_id = format!("room:{room_id}");
                self.state.write().await.open_conversation_id = Some(conv_id.clone());
                let _ = self.sync_room_messages(&conv_id).await;
                Ok(())
            }
            Err(err) => {
                let fail_progress = GroupCreationProgress {
                    in_progress: false,
                    step: "Failed".to_string(),
                    detail: None,
                    error: Some(err.to_string()),
                    created_room_id: None,
                };
                self.state.write().await.group_creation = fail_progress.clone();
                self.emit(CoreEvent::GroupCreationUpdated {
                    progress: fail_progress,
                });
                Err(err)
            }
        }
    }

    pub(crate) async fn rename_group(&self, room_id: &str, name: &str) -> CoreResult<()> {
        let room = self.find_room(room_id).await?;
        let ws = self.clone_ws(&room.primary_gateway_id).await?;
        let eid = format!("rn-{}", Uuid::new_v4());
        let _ = ws.groups_rename(room_id, &eid, name, None).await?;
        self.sync_one_gateway(&room.primary_gateway_id).await
    }

    pub(crate) async fn disband_group(&self, room_id: &str) -> CoreResult<()> {
        let room = self.find_room(room_id).await?;
        let ws = self.clone_ws(&room.primary_gateway_id).await?;
        let _ = ws.groups_disband(room_id, None, None).await?;
        self.sync_one_gateway(&room.primary_gateway_id).await
    }

    pub(crate) async fn leave_group(
        &self,
        gateway_id: &str,
        link_id: &str,
        room_id: &str,
    ) -> CoreResult<()> {
        let http = self.clone_http(gateway_id).await?;
        let _ = http.leave_room(link_id, room_id, None).await?;
        let _ = http.delete_room_copy(room_id).await;
        self.sync_one_gateway(gateway_id).await
    }

    pub(crate) async fn accept_group_invite(
        &self,
        gateway_id: &str,
        link_id: &str,
        room_id: &str,
        profiles: &[GroupMemberSpec],
    ) -> CoreResult<()> {
        let http = self.clone_http(gateway_id).await?;
        let agents: Vec<DraftMemberInput> = profiles
            .iter()
            .map(|p| DraftMemberInput {
                profile: p.profile.clone(),
                handle: p.handle.clone(),
                display_name: p.display_name.clone(),
                choices: None,
            })
            .collect();
        let just_me = agents.is_empty();
        let _ = http
            .answer_room_invite(link_id, room_id, &agents, just_me)
            .await?;
        self.sync_one_gateway(gateway_id).await
    }

    pub(crate) async fn decline_group_invite(
        &self,
        gateway_id: &str,
        link_id: &str,
        room_id: &str,
    ) -> CoreResult<()> {
        let http = self.clone_http(gateway_id).await?;
        let _ = http
            .answer_room_invite(link_id, room_id, &[], false)
            .await?;
        self.sync_one_gateway(gateway_id).await
    }

    pub(crate) async fn update_room_member_choices(
        &self,
        gateway_id: &str,
        room_id: &str,
        profile: Option<&str>,
        choices: Value,
    ) -> CoreResult<()> {
        let http = self.clone_http(gateway_id).await?;
        let _ = http.put_room_choices(room_id, profile, choices).await?;
        self.sync_one_gateway(gateway_id).await
    }

    pub(crate) async fn remove_group_member(&self, room_id: &str, member: &str) -> CoreResult<()> {
        let room = self.find_room(room_id).await?;
        let gw_id = room.host_gateway_id.unwrap_or(room.primary_gateway_id);
        let http = self.clone_http(&gw_id).await?;
        let _ = http.remove_draft_member(room_id, member).await?;
        self.sync_one_gateway(&gw_id).await
    }

    pub(crate) async fn respond_waiting(
        &self,
        item_id: &str,
        choice: &str,
        answer_text: Option<&str>,
    ) -> CoreResult<()> {
        if self
            .waiting_answers
            .lock()
            .expect("waiting answers lock")
            .was_done(item_id)
        {
            // A late snapshot can re-list a card that was already answered.
            // Drop it again instead of leaving a button that quietly no-ops.
            let mut st = self.state.write().await;
            let before = st.waiting_items.len();
            st.waiting_items.retain(|w| w.id != item_id);
            let removed = st.waiting_items.len() != before;
            drop(st);
            if removed {
                self.emit_state().await;
            }
            return Ok(());
        }
        let item = {
            let st = self.state.read().await;
            st.waiting_items
                .iter()
                .find(|w| w.id == item_id)
                .cloned()
                .ok_or_else(|| CoreError::NotFound(format!("waiting item '{item_id}' not found")))?
        };

        {
            let mut answers = self.waiting_answers.lock().expect("waiting answers lock");
            if !answers.begin(item_id) {
                return Ok(());
            }
        }

        let outcome: CoreResult<()> = async {
            match item.kind {
                WaitingItemKind::RoomApproval => {
                    let source = item
                        .metadata
                        .get("source")
                        .and_then(Value::as_str)
                        .unwrap_or_default();
                    if source == "room_copy_approval" {
                        let http = self.clone_http(&item.gateway_id).await?;
                        let run_id = item.metadata["run_id"].as_str().unwrap_or_default();
                        let req_id = item.metadata["request_id"].as_str().unwrap_or_default();
                        let _ = http.answer_room_approval(run_id, req_id, choice).await?;
                    } else {
                        let ws = self.clone_ws(&item.gateway_id).await?;
                        let rid = item.room_id.as_deref().unwrap_or_default();
                        let mid = item.metadata["member_id"]
                            .as_str()
                            .unwrap_or(&item.agent_label);
                        let tid = item.metadata["task_id"].as_str().unwrap_or_default();
                        let gen = item.metadata["execution_generation"].as_i64().unwrap_or(0);
                        let req_id = item.metadata["request_id"].as_str().unwrap_or_default();
                        let _ = ws
                            .groups_approve(rid, mid, tid, gen, choice, req_id, None)
                            .await?;
                    }
                }
                WaitingItemKind::RoomRetry => {
                    let ws = self.clone_ws(&item.gateway_id).await?;
                    let rid = item.room_id.as_deref().unwrap_or_default();
                    let mid = item.metadata["member_id"]
                        .as_str()
                        .unwrap_or(&item.agent_label);
                    let tid = item.metadata["task_id"].as_str().unwrap_or_default();
                    let gen = item.metadata["execution_generation"].as_i64().unwrap_or(0);
                    let _ = ws.groups_retry(rid, mid, tid, gen, None).await?;
                }
                WaitingItemKind::RoomDiscard => {
                    let ws = self.clone_ws(&item.gateway_id).await?;
                    let rid = item.room_id.as_deref().unwrap_or_default();
                    let mid = item.metadata["member_id"]
                        .as_str()
                        .unwrap_or(&item.agent_label);
                    let tid = item.metadata["task_id"].as_str().unwrap_or_default();
                    let gen = item.metadata["execution_generation"].as_i64().unwrap_or(0);
                    let _ = ws.groups_discard(rid, mid, tid, gen, None).await?;
                }
                WaitingItemKind::RoomInvite => {
                    let link = item.metadata["link"].as_str().unwrap_or_default();
                    let rid = item.room_id.as_deref().unwrap_or_default();
                    if choice == "decline" {
                        return self.decline_group_invite(&item.gateway_id, link, rid).await;
                    }
                    return self
                        .accept_group_invite(&item.gateway_id, link, rid, &[])
                        .await;
                }
                WaitingItemKind::Approval => {
                    let http = self.clone_http(&item.gateway_id).await?;
                    let sid = item.session_id.as_deref().unwrap_or_default();
                    if sid.is_empty() {
                        return Err(CoreError::InvalidCommand(
                            "This approval has no chat id yet; refresh to pick it up."
                                .to_string(),
                        ));
                    }
                    // A desktop client answers its own chat. The calls route is
                    // not limited to a pushed notification, so an approval that
                    // was only listed works here too.
                    let by_chat = http
                        .answer_call_waiting(sid, Some(choice), None, answer_text)
                        .await?;
                    match answer_status(&by_chat) {
                        "answered" => {}
                        "too_late" => return Err(answer_error("too_late", None)),
                        "not_waiting" => {
                            // Not followed by a call (alert calls off): the
                            // notification route still takes it, but only for
                            // the command that notification showed.
                            let sha = item.metadata.get("command_sha").and_then(Value::as_str);
                            let Some(sha) = sha else {
                                return Err(CoreError::InvalidCommand(
                                    "This approval can't be answered from Homies while alert calls are off in the Conduit plugin. Approve it in Hermes, or turn alert calls on."
                                        .to_string(),
                                ));
                            };
                            let pushed = http
                                .answer_waiting_approval(sid, choice, Some(sha))
                                .await?;
                            match answer_status(&pushed) {
                                "answered" => {}
                                status => {
                                    return Err(answer_error(status, answer_message(&pushed)))
                                }
                            }
                        }
                        status => return Err(answer_error(status, answer_message(&by_chat))),
                    }
                }
                WaitingItemKind::Clarify => {
                    let http = self.clone_http(&item.gateway_id).await?;
                    let req_id = item
                        .metadata
                        .get("request_id")
                        .and_then(Value::as_str)
                        .unwrap_or_default();
                    let qid = item
                        .metadata
                        .get("question_id")
                        .and_then(Value::as_str)
                        .unwrap_or("q1");
                    let ans = answer_text.unwrap_or(choice);
                    let value = if req_id.is_empty() {
                        let sid = item.session_id.as_deref().unwrap_or_default();
                        if sid.is_empty() {
                            return Err(CoreError::InvalidCommand(
                                "This question has no chat id yet; refresh to pick it up."
                                    .to_string(),
                            ));
                        }
                        http.answer_call_waiting(sid, None, Some(ans), None)
                            .await?
                    } else {
                        http.answer_waiting_clarify(req_id, qid, ans).await?
                    };
                    match answer_status(&value) {
                        "answered" => {}
                        status => return Err(answer_error(status, answer_message(&value))),
                    }
                }
                WaitingItemKind::Sudo | WaitingItemKind::Secret => {
                    let ws = self.clone_ws(&item.gateway_id).await?;
                    let ans = answer_text.unwrap_or(choice);
                    let _ = ws
                        .respond_server_request(&item.id, json!({ "value": ans }))
                        .await;
                }
            }
            Ok(())
        }
        .await;
        self.waiting_answers
            .lock()
            .expect("waiting answers lock")
            .finish(item_id, outcome.is_ok());
        outcome?;
        // Take the answered card off at once: the next snapshot would, and the
        // click must read as answered before then.
        {
            let mut st = self.state.write().await;
            st.waiting_items.retain(|w| w.id != item_id);
        }
        self.emit_state().await;
        let _ = self.sync_one_gateway(&item.gateway_id).await;
        Ok(())
    }

    pub(crate) async fn list_subagents(&self, gateway_id: &str) -> CoreResult<()> {
        let ws = self.clone_ws(gateway_id).await?;
        let subs = ws.subagent_list().await?;
        let mut st = self.state.write().await;
        if let Some(gw) = st.gateways.get_mut(gateway_id) {
            gw.subagents = subs;
        }
        Ok(())
    }

    pub(crate) async fn send_group_message(
        &self,
        conversation_id: &str,
        clean: &str,
        thread_id: Option<&str>,
    ) -> CoreResult<()> {
        let room = {
            let st = self.state.read().await;
            let rid = conversation_id
                .strip_prefix("room:")
                .unwrap_or(conversation_id);
            st.rooms
                .iter()
                .find(|r| r.room_id == rid)
                .cloned()
                .ok_or_else(|| CoreError::NotFound(format!("group '{rid}' not found")))?
        };
        let event_id = format!("u-{}", Uuid::new_v4());
        let tid = norm_opt(thread_id).unwrap_or_else(|| format!("thr-{}", Uuid::new_v4()));

        match room.transport {
            RoomTransportKind::HostRpc => {
                let ws = self.clone_ws(&room.primary_gateway_id).await?;
                let _ = ws
                    .groups_send(&room.room_id, Some(&event_id), clean, &tid, None)
                    .await?;
            }
            RoomTransportKind::MemberCopy => {
                let http = self.clone_http(&room.primary_gateway_id).await?;
                let _ = http
                    .post_room_copy_message(&room.room_id, &event_id, clean)
                    .await?;
            }
            _ => {
                let msg = room
                    .subject_mismatch_notice
                    .unwrap_or_else(|| "Group is still starting; cannot send yet".to_string());
                return Err(CoreError::InvalidCommand(msg));
            }
        }
        self.set_conversation_draft(conversation_id, "").await?;
        let _ = self.sync_room_messages(conversation_id).await;
        Ok(())
    }

    pub(crate) async fn tail_subagent(
        &self,
        gateway_id: &str,
        subagent_id: &str,
    ) -> CoreResult<()> {
        let ws = self.clone_ws(gateway_id).await?;
        let tail = ws.subagent_tail(subagent_id).await?;
        self.emit(CoreEvent::SubagentTailReceived {
            gateway_id: gateway_id.to_string(),
            subagent_id: subagent_id.to_string(),
            tail,
        });
        Ok(())
    }

    async fn find_room(&self, room_id: &str) -> CoreResult<UnifiedRoomState> {
        let st = self.state.read().await;
        st.rooms
            .iter()
            .find(|r| r.room_id == room_id)
            .cloned()
            .ok_or_else(|| CoreError::NotFound(format!("group '{room_id}' not found")))
    }
}
